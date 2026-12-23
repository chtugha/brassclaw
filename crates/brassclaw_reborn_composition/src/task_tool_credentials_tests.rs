//! Real claimed PostgreSQL task host plus actual Auth/SecretStore metadata.
//! This validates binding/fencing, not an activated native credential workflow.
use super::*;
use brassclaw_auth::{AuthProductError, CredentialAccount, CredentialAccountId};
use std::sync::atomic::{AtomicBool, Ordering};

struct GatedAccounts {
    inner: Arc<dyn CredentialAccountRecordSource>,
    armed: AtomicBool,
    started: tokio::sync::Notify,
    release: tokio::sync::Notify,
}
#[async_trait]
impl CredentialAccountRecordSource for GatedAccounts {
    async fn account_record(
        &self,
        scope: &AuthProductScope,
        account: CredentialAccountId,
    ) -> Result<Option<CredentialAccount>, AuthProductError> {
        if self.armed.load(Ordering::Acquire) {
            self.started.notify_one();
            self.release.notified().await;
        }
        self.inner.account_record(scope, account).await
    }
    async fn requirement_selection(
        &self,
        scope: &AuthProductScope,
        requirement: &RuntimeCredentialAccountRequirement,
    ) -> Result<Option<brassclaw_auth::CredentialRequirementSelection>, AuthProductError> {
        self.inner.requirement_selection(scope, requirement).await
    }
    async fn accounts_for_owner(
        &self,
        scope: &AuthProductScope,
    ) -> Result<Vec<CredentialAccount>, AuthProductError> {
        self.inner.accounts_for_owner(scope).await
    }
}

async fn resolve(
    resolver: &dyn RuntimeCredentialAccountResolver,
    scope: &ResourceScope,
    requirement: &RuntimeCredentialAccountRequirement,
) -> Result<RuntimeCredentialAccessSecret, CredentialStageError> {
    resolver
        .resolve_access_secret(request(scope, requirement))
        .await
}

fn request<'a>(
    scope: &'a ResourceScope,
    requirement: &'a RuntimeCredentialAccountRequirement,
) -> RuntimeCredentialAccountRequest<'a> {
    let declaration = requirement.requirement();
    let RuntimeCredentialRequirementSource::ProductAuthAccount { provider, .. } =
        &declaration.source
    else {
        panic!("account declaration");
    };
    RuntimeCredentialAccountRequest {
        requirement: Some(requirement),
        scope,
        provider,
        provider_scopes: &declaration.provider_scopes,
        requester_extension: requirement.requester_extension(),
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn bound_account_view_fences_original_claim_scope_late_read_and_weak_lifetime() {
    let rig = crate::runtime::test_pg::pg_rig().await;
    let admitted = crate::bootstrap_validation::reserve_child_review_parent(
        rig.pool.clone(),
        "tool-credential-view",
        "no Tool or model dispatch",
    )
    .await
    .unwrap();
    let host = admitted.host.clone();
    assert!(host.claimed_run().is_some());
    let context = host.run_context().expect("actual native chat fixture");
    let scope = ResourceScope {
        tenant_id: context.scope.tenant_id.clone(),
        user_id: context.actor.as_ref().unwrap().user_id.clone(),
        agent_id: context.scope.agent_id.clone(),
        project_id: context.scope.project_id.clone(),
        thread_id: Some(context.thread_id.clone()),
        invocation_id: InvocationId::new(),
    };
    let mut fixture = crate::product_auth_runtime_credentials::captured::tests::Fixture::new();
    fixture.scope = AuthProductScope::new(scope.clone(), AuthSurface::Api);
    let account = fixture.account("original-account", true).await;
    fixture.select(&account).await;
    let accounts = Arc::new(GatedAccounts {
        inner: fixture.accounts.clone(),
        armed: AtomicBool::new(false),
        started: tokio::sync::Notify::new(),
        release: tokio::sync::Notify::new(),
    });
    let usage = CapturedAccountUsage::capture(
        accounts.clone(),
        fixture.secrets.as_ref(),
        fixture.scope.clone(),
        fixture.requirement.clone(),
    )
    .await
    .unwrap();
    let reference = fixture.requirement.reference().unwrap();
    let captured = CapturedToolCredentials::Captured(Arc::new(ToolCredentialFamily {
        owner: Some(Arc::new(ToolCredentialSourceOwner::new(
            accounts.clone(),
            fixture.secrets.clone(),
        ))),
        scope: Some(fixture.scope.clone()),
        usages: BTreeMap::from([(reference, usage)]),
        successors: Mutex::new(BTreeMap::new()),
        native_auth: None,
        installations: BTreeMap::new(),
        raw_usages: BTreeMap::new(),
    }));
    for field in 0..5 {
        let mut foreign = scope.clone();
        match field {
            0 => foreign.tenant_id = brassclaw_host_api::TenantId::new("foreign").unwrap(),
            1 => foreign.user_id = brassclaw_host_api::UserId::new("foreign").unwrap(),
            2 => foreign.agent_id = None,
            3 => foreign.project_id = Some(brassclaw_host_api::ProjectId::new("foreign").unwrap()),
            _ => foreign.thread_id = None,
        }
        assert!(
            captured.bind_invocation(&host, &foreign).is_err(),
            "foreign scope field {field}"
        );
    }
    let services = captured.bind_invocation(&host, &scope).unwrap();
    let resolver = services.accounts;
    let original = resolve(resolver.as_ref(), &scope, &fixture.requirement)
        .await
        .unwrap();
    assert_eq!(original.handle, account.access_secret.unwrap());
    assert!(
        services
            .guard
            .check_source_use(&request(&scope, &fixture.requirement), &original)
            .is_ok()
    );
    let mut replacement = original.clone();
    replacement.record_reference = "a different encrypted generation".into();
    assert!(
        services
            .guard
            .check_source_use(&request(&scope, &fixture.requirement), &replacement)
            .is_err()
    );
    let mut other_invocation = scope.clone();
    other_invocation.invocation_id = InvocationId::new();
    assert!(
        resolve(resolver.as_ref(), &other_invocation, &fixture.requirement)
            .await
            .is_err()
    );
    assert!(
        fixture
            .secrets
            .leases_for_scope(&scope)
            .await
            .unwrap()
            .is_empty()
    );

    accounts.armed.store(true, Ordering::Release);
    let pending_resolver = resolver.clone();
    let pending_scope = scope.clone();
    let requirement = fixture.requirement.clone();
    let pending = tokio::spawn(async move {
        resolve(pending_resolver.as_ref(), &pending_scope, &requirement).await
    });
    tokio::time::timeout(
        std::time::Duration::from_secs(5),
        accounts.started.notified(),
    )
    .await
    .unwrap();
    host.fence_dispatch();
    assert!(
        services
            .guard
            .check_source_use(&request(&scope, &fixture.requirement), &original)
            .is_err()
    );
    assert!(
        tokio::time::timeout(std::time::Duration::from_secs(5), pending)
            .await
            .expect("fencing must not wait for the read backend")
            .unwrap()
            .is_err(),
        "a late source read cannot reopen the old attempt"
    );
    accounts.release.notify_one();
    assert!(captured.bind_invocation(&host, &scope).is_err());
    assert!(
        resolve(resolver.as_ref(), &scope, &fixture.requirement)
            .await
            .is_err()
    );
    let weak = Arc::downgrade(&host);
    drop(host);
    drop(admitted);
    assert!(
        weak.upgrade().is_none(),
        "credential views cannot retain a completed task host"
    );
    assert!(
        resolve(resolver.as_ref(), &scope, &fixture.requirement)
            .await
            .is_err()
    );
    assert!(
        fixture
            .secrets
            .leases_for_scope(&scope)
            .await
            .unwrap()
            .is_empty()
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn bound_raw_view_retains_original_generation_absence_scope_and_host_fence() {
    use brassclaw_host_api::{NetworkTargetPattern, RuntimeCredentialTarget, SecretHandle};
    let rig = crate::runtime::test_pg::pg_rig().await;
    let admitted = crate::bootstrap_validation::reserve_child_review_parent(
        rig.pool.clone(),
        "raw-source-view",
        "no native Tool dispatch",
    )
    .await
    .unwrap();
    let host = admitted.host.clone();
    let context = host.run_context().expect("actual native chat fixture");
    let scope = ResourceScope {
        tenant_id: context.scope.tenant_id.clone(),
        user_id: context.actor.as_ref().unwrap().user_id.clone(),
        agent_id: context.scope.agent_id.clone(),
        project_id: context.scope.project_id.clone(),
        thread_id: Some(context.thread_id.clone()),
        invocation_id: InvocationId::new(),
    };
    let secrets = Arc::new(
        brassclaw_secrets::PgSecretStore::new(
            rig.pool.as_ref().clone(),
            "raw-source-view-test-encryption-key".into(),
            "raw-source-view",
        )
        .unwrap(),
    );
    let accounts = Arc::new(brassclaw_auth::InMemoryAuthProductServices::new());
    let capability = CapabilityId::new("test.raw-source-view").unwrap();
    let handle = SecretHandle::new("raw-original").unwrap();
    let missing = SecretHandle::new("raw-original-missing").unwrap();
    secrets
        .put(
            scope.clone(),
            handle.clone(),
            "original raw test material".into(),
        )
        .await
        .unwrap();
    let declaration = |handle| RuntimeCredentialRequirement {
        handle,
        source: RuntimeCredentialRequirementSource::SecretHandle,
        provider_scopes: vec![],
        audience: NetworkTargetPattern {
            scheme: None,
            host_pattern: "raw.example".into(),
            port: None,
        },
        target: RuntimeCredentialTarget::Header {
            name: "Authorization".into(),
            prefix: Some("Bearer ".into()),
        },
        required: true,
    };
    let original =
        CapturedRawUsage::capture(secrets.as_ref(), &scope, vec![declaration(handle.clone())])
            .await
            .unwrap();
    let absent =
        CapturedRawUsage::capture(secrets.as_ref(), &scope, vec![declaration(missing.clone())])
            .await
            .unwrap();
    let captured = CapturedToolCredentials::Captured(Arc::new(ToolCredentialFamily {
        owner: Some(Arc::new(ToolCredentialSourceOwner::new(
            accounts,
            secrets.clone(),
        ))),
        scope: Some(AuthProductScope::new(scope.clone(), AuthSurface::Api)),
        usages: BTreeMap::new(),
        successors: Mutex::new(BTreeMap::new()),
        native_auth: None,
        installations: BTreeMap::new(),
        raw_usages: BTreeMap::from([(
            capability.as_str().to_owned(),
            BTreeMap::from([
                (handle.as_str().to_owned(), original),
                (missing.as_str().to_owned(), absent),
            ]),
        )]),
    }));
    let bound = captured.bind_invocation(&host, &scope).unwrap();
    let request = RuntimeRawSecretRequest {
        scope: &scope,
        capability_id: &capability,
        handle: &handle,
    };
    let original = bound.raw.resolve_source(request).await.unwrap();
    assert!(bound.raw.check_source_use(&request, &original).is_ok());
    secrets
        .put(scope.clone(), handle.clone(), "later raw material".into())
        .await
        .unwrap();
    secrets
        .put(
            scope.clone(),
            missing.clone(),
            "newly configured raw material".into(),
        )
        .await
        .unwrap();
    assert_eq!(bound.raw.resolve_source(request).await.unwrap(), original);
    assert!(
        secrets
            .lease_once_if_record_reference(
                &original.scope,
                &original.handle,
                &original.record_reference
            )
            .await
            .unwrap()
            .is_none()
    );
    assert_eq!(
        bound
            .raw
            .resolve_source(RuntimeRawSecretRequest {
                handle: &missing,
                ..request
            })
            .await
            .unwrap_err(),
        CredentialStageError::AuthRequired
    );
    let mut different = original.clone();
    different.record_reference = secrets
        .record_reference(&scope, &handle)
        .await
        .unwrap()
        .unwrap();
    assert!(bound.raw.check_source_use(&request, &different).is_err());
    let mut foreign = scope.clone();
    foreign.invocation_id = InvocationId::new();
    assert!(
        bound
            .raw
            .resolve_source(RuntimeRawSecretRequest {
                scope: &foreign,
                ..request
            })
            .await
            .is_err()
    );
    let other = CapabilityId::new("test.other-raw-source").unwrap();
    assert!(
        bound
            .raw
            .resolve_source(RuntimeRawSecretRequest {
                capability_id: &other,
                ..request
            })
            .await
            .is_err()
    );
    assert!(secrets.leases_for_scope(&scope).await.unwrap().is_empty());
    host.fence_dispatch();
    assert!(bound.raw.check_source_use(&request, &original).is_err());
    assert!(bound.raw.resolve_source(request).await.is_err());
    let weak = Arc::downgrade(&host);
    drop(host);
    drop(admitted);
    assert!(weak.upgrade().is_none());
    assert!(bound.raw.resolve_source(request).await.is_err());
}

#[cfg(feature = "root-llm-provider")]
#[derive(Debug)]
struct RefuseAuthWaitReviewModel;

#[cfg(feature = "root-llm-provider")]
#[async_trait]
impl brassclaw_loop_support::HostManagedModelGateway for RefuseAuthWaitReviewModel {
    async fn stream_model(
        &self,
        _request: brassclaw_loop_support::HostManagedModelRequest,
    ) -> Result<
        brassclaw_loop_support::HostManagedModelResponse,
        brassclaw_loop_support::HostManagedModelError,
    > {
        panic!("this native Auth wait review must perform no model exchange")
    }
}

/// Actual claimed runner, native OAuth originals and final continuation routing.
/// No Recipe/Tool dispatch or natural VM continuation is claimed by this case.
#[cfg(feature = "root-llm-provider")]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn native_oauth_wait_adopts_completed_original_without_replacing_existing_views() {
    native_oauth_wait_review(false).await;
}

#[cfg(feature = "root-llm-provider")]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn native_configured_parent_and_child_refuse_a_removing_installation() {
    native_oauth_wait_review(true).await;
}

#[cfg(all(test, feature = "root-llm-provider"))]
async fn native_oauth_wait_review(check_removing: bool) {
    use brassclaw_auth::{
        AuthFlowId, AuthFlowManager, OAuthCallbackAdmission, OAuthCallbackInput,
        OAuthCallbackOriginal, OAuthCallbackPrepared, OAuthProviderExchange,
        OAuthTokenDestinations, ProviderCallbackOutcome,
    };
    use brassclaw_host_api::runtime_policy::*;
    use brassclaw_product_workflow::{
        LifecyclePackageKind, LifecyclePackageRef, WebUiAuthenticatedCaller,
    };
    use brassclaw_turns::{
        TurnSpawnTreeStateStore, TurnStateDriverBox, TurnStatus,
        runner::{HeartbeatRequest, TurnRunTransitionPort},
    };
    use std::time::Duration;

    let rig = crate::runtime::test_pg::pg_rig().await;
    let admitted = Arc::new(
        crate::bootstrap_validation::reserve_child_review_parent(
            rig.pool.clone(),
            "native-auth-view",
            "native Auth metadata wait review",
        )
        .await
        .unwrap(),
    );
    let attempt = admitted.attempt;
    let (stop, mut stopping) = tokio::sync::watch::channel(false);
    let lease = admitted.clone();
    let heartbeat = tokio_util::task::AbortOnDropHandle::new(tokio::spawn(async move {
        loop {
            tokio::select! {
                changed = stopping.changed() => if changed.is_err() || *stopping.borrow() { return; },
                () = tokio::time::sleep(Duration::from_secs(1)) => {
                    lease.state.heartbeat(HeartbeatRequest {run_id:attempt.run_id,
                        runner_id:attempt.runner_id,lease_token:attempt.lease_token}).await.unwrap();
                }
            }
        }
    }));
    let home = tempfile::tempdir().unwrap();
    let policy = EffectiveRuntimePolicy {
        deployment: DeploymentMode::LocalSingleUser,
        requested_profile: RuntimeProfile::LocalDev,
        resolved_profile: RuntimeProfile::LocalDev,
        filesystem_backend: FilesystemBackendKind::HostWorkspace,
        process_backend: ProcessBackendKind::LocalHost,
        network_mode: NetworkMode::DirectLogged,
        secret_mode: SecretMode::ScrubbedEnv,
        approval_policy: ApprovalPolicy::AskDestructive,
        audit_mode: AuditMode::LocalMinimal,
    };
    let runtime = Arc::new(
        Box::pin(crate::build_reborn_runtime(
            crate::RebornRuntimeInput::from_services(
                rig.build_input(crate::bootstrap_validation::INSTALLATION_ACTOR, home.path())
                    .with_tenant_id(crate::bootstrap_validation::NAMESPACE)
                    .with_runtime_policy(policy)
                    .with_google_oauth_backend(
                        crate::OAuthClientConfig::new(
                            "native-auth-view-client",
                            "https://app.example/api/reborn/product-auth/oauth/google/callback",
                            None,
                        )
                        .unwrap(),
                    ),
            )
            .with_identity(crate::runtime_input::RebornRuntimeIdentity {
                tenant_id: crate::bootstrap_validation::NAMESPACE.into(),
                agent_id: "native-auth-view".into(),
                ..crate::runtime_input::RebornRuntimeIdentity::default()
            })
            .with_model_gateway_override(Arc::new(RefuseAuthWaitReviewModel))
            .with_runner_settings(crate::runtime_input::TurnRunnerSettings {
                heartbeat_interval: Duration::from_secs(1),
                poll_interval: Duration::from_millis(10),
            }),
        ))
        .await
        .unwrap(),
    );
    let host = admitted.host.clone();
    let context = host.run_context().unwrap();
    let scope = ResourceScope {
        tenant_id: context.scope.tenant_id.clone(),
        user_id: context.actor.as_ref().unwrap().user_id.clone(),
        agent_id: context.scope.agent_id.clone(),
        project_id: context.scope.project_id.clone(),
        thread_id: Some(context.thread_id.clone()),
        invocation_id: InvocationId::new(),
    };
    let auth_scope = AuthProductScope::new(scope.clone(), AuthSurface::Api);
    let bundle = crate::webui::build_webui_services(runtime.clone(), None)
        .await
        .unwrap();
    bundle
        .api
        .install_extension(
            WebUiAuthenticatedCaller::new(
                scope.tenant_id.clone(),
                scope.user_id.clone(),
                scope.agent_id.clone(),
                scope.project_id.clone(),
            ),
            LifecyclePackageRef::new(LifecyclePackageKind::Extension, "google-calendar").unwrap(),
        )
        .await
        .unwrap();
    let catalogue =
        crate::available_extensions::AvailableExtensionCatalog::from_first_party_assets().unwrap();
    let extension = catalogue
        .search("")
        .find(|e| e.package.id.as_str() == "google-calendar")
        .unwrap();
    let requirement = extension.summary().unwrap().credential_requirements[0]
        .runtime_requirement
        .clone()
        .unwrap();
    let auth = runtime.services().product_auth.as_ref().unwrap().clone();
    let sources = runtime
        .services()
        .tool_credential_sources
        .as_ref()
        .unwrap()
        .clone();
    let owner = crate::native_tool_auth::NativeToolAuthOwner::new(
        &auth,
        &sources,
        Arc::new(TurnStateDriverBox::new(admitted.state.clone())),
        Duration::from_millis(10),
    )
    .unwrap();
    let installation = owner.capture_installation(&requirement).await;
    assert!(matches!(
        installation,
        crate::native_tool_auth::CapturedInstallation::Pinned(_)
    ));
    let usage = CapturedAccountUsage::capture(
        sources.accounts.clone(),
        sources.secrets.as_ref(),
        auth_scope.clone(),
        requirement.clone(),
    )
    .await
    .unwrap();
    let reference = requirement.reference().unwrap();
    let captured = CapturedToolCredentials::Captured(Arc::new(ToolCredentialFamily {
        owner: Some(sources.clone()),
        scope: Some(auth_scope.clone()),
        usages: BTreeMap::from([(reference.clone(), usage)]),
        successors: Mutex::new(BTreeMap::new()),
        native_auth: Some(Arc::downgrade(&owner)),
        installations: BTreeMap::from([(reference, installation)]),
        raw_usages: BTreeMap::new(),
    }));
    let before = captured.bind_invocation(&host, &scope).unwrap();
    let child_before = captured.fork_for_child().unwrap();
    assert!(matches!(
        resolve(before.accounts.as_ref(), &scope, &requirement).await,
        Err(CredentialStageError::AuthRequired)
    ));
    let RuntimeCredentialRequirementSource::ProductAuthAccount { provider, .. } =
        &requirement.requirement().source
    else {
        panic!("canonical account usage");
    };
    let requirements = vec![brassclaw_host_api::RuntimeCredentialAuthRequirement {
        provider: provider.clone(),
        requester_extension: requirement.requester_extension().clone(),
        provider_scopes: requirement.requirement().provider_scopes.clone(),
        requirement: Some(requirement.clone()),
    }];
    {
        let waiting = owner.authenticate(&host, &scope, &captured, &requirements);
        tokio::pin!(waiting);
        let blocked = tokio::time::timeout(Duration::from_secs(30),async {
        loop {
            let record=admitted.state.get_run_record(&context.scope,attempt.run_id).await.unwrap().unwrap();
            if record.status==TurnStatus::BlockedAuth {break record;}
            tokio::select! {
                result=&mut waiting=>panic!("Auth wait returned before its durable gate: {result:?}"),
                ()=tokio::time::sleep(Duration::from_millis(5))=>{},
            }
        }
    }).await.unwrap();
        assert_eq!(blocked.claim_count, 1);
        assert_eq!(blocked.runner_id, Some(attempt.runner_id));
        assert_eq!(blocked.lease_token, Some(attempt.lease_token));
        assert!(blocked.checkpoint_id.is_none());
        assert_eq!(blocked.credential_requirements, requirements);
        assert!(
            sources
                .secrets
                .leases_for_scope(&scope)
                .await
                .unwrap()
                .is_empty()
        );
        let native = auth.native_codex_owner().unwrap();
        let flow_id = AuthFlowId::from_uuid(scope.invocation_id.as_uuid());
        let original = native
            .read_oauth_setup(&auth_scope, flow_id)
            .await
            .unwrap()
            .unwrap()
            .original;
        let d = &original.definition;
        assert_eq!(
            d.requirement_setup.as_ref().unwrap().requirement(),
            &requirement
        );
        assert!(d.requirement_setup.as_ref().unwrap().previous().is_none());
        let prepared = OAuthCallbackPrepared {
            original: OAuthCallbackOriginal {
                scope: auth_scope.clone(),
                flow_id,
                provider: d.provider.clone(),
                account_label: d.account_label.clone(),
                requested_scopes: d.requested_scopes.clone(),
                opaque_state_hash: d.opaque_state_hash.clone(),
                pkce_verifier_hash: d.pkce_verifier_hash.clone(),
                authorization_code_hash: brassclaw_auth::AuthorizationCodeHash::new("e".repeat(64))
                    .unwrap(),
            },
            destinations: OAuthTokenDestinations {
                access_secret: brassclaw_host_api::SecretHandle::new(format!(
                    "auth-wait-access-{flow_id}"
                ))
                .unwrap(),
                refresh_secret: brassclaw_host_api::SecretHandle::new(format!(
                    "auth-wait-refresh-{flow_id}"
                ))
                .unwrap(),
            },
        };
        let OAuthCallbackAdmission::Dispatch(dispatched) = native
            .claim_oauth_callback(&auth_scope, prepared)
            .await
            .unwrap()
        else {
            panic!("one actual callback original");
        };
        let callback = dispatched.action.original.clone();
        let access = dispatched.action.destinations.access_secret.clone();
        sources
            .secrets
            .put(
                auth_scope.resource.clone(),
                access.clone(),
                "controlled issuer boundary output".into(),
            )
            .await
            .unwrap();
        native
            .complete_oauth_callback(
                &auth_scope,
                OAuthCallbackInput {
                    dispatched: Some(dispatched.action),
                    flow_id,
                    opaque_state_hash: callback.opaque_state_hash.clone(),
                    outcome: ProviderCallbackOutcome::Authorized {
                        exchange: Box::new(OAuthProviderExchange {
                            provider: callback.provider.clone(),
                            account_label: callback.account_label.clone(),
                            authorization_code_hash: callback.authorization_code_hash.clone(),
                            pkce_verifier_hash: callback.pkce_verifier_hash.clone(),
                            access_secret: access.clone(),
                            access_expires_at: Some(
                                crate::clock::observe()
                                    .unwrap()
                                    .checked_add(time::SignedDuration::hours(1))
                                    .unwrap(),
                            ),
                            refresh_secret: None,
                            scopes: callback.requested_scopes.clone(),
                            account_id: None,
                        }),
                    },
                },
            )
            .await
            .unwrap();
        assert!(
            auth.resume_oauth_callback_original(&callback.reference())
                .await
                .unwrap()
                .is_some()
        );
        tokio::time::timeout(Duration::from_secs(10), &mut waiting)
            .await
            .unwrap()
            .unwrap();
        let current = captured.bind_invocation(&host, &scope).unwrap();
        let source = resolve(current.accounts.as_ref(), &scope, &requirement)
            .await
            .unwrap();
        assert_eq!(source.handle, access);
        assert_eq!(
            source.record_reference,
            sources
                .secrets
                .record_reference(&source.scope, &source.handle)
                .await
                .unwrap()
                .unwrap()
        );
        assert!(matches!(
            resolve(before.accounts.as_ref(), &scope, &requirement).await,
            Err(CredentialStageError::AuthRequired)
        ));
        let older_child = child_before.bind_invocation(&host, &scope).unwrap();
        assert!(matches!(
            resolve(older_child.accounts.as_ref(), &scope, &requirement).await,
            Err(CredentialStageError::AuthRequired)
        ));
        let child_after = captured.fork_for_child().unwrap();
        let newer_child = child_after.bind_invocation(&host, &scope).unwrap();
        assert_eq!(
            resolve(newer_child.accounts.as_ref(), &scope, &requirement)
                .await
                .unwrap(),
            source
        );
        let resumed = admitted
            .state
            .get_run_record(&context.scope, attempt.run_id)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(resumed.status, TurnStatus::Running);
        assert_eq!(resumed.claim_count, 1);
        assert_eq!(resumed.runner_id, blocked.runner_id);
        assert_eq!(resumed.lease_token, blocked.lease_token);
        assert!(resumed.gate_ref.is_none() && resumed.checkpoint_id.is_none());
        assert!(!resumed.native_auth_wait.unwrap().is_waiting());
        assert!(
            sources
                .secrets
                .leases_for_scope(&scope)
                .await
                .unwrap()
                .is_empty()
        );

        if check_removing {
            // Removing must fence already configured parent/child views before
            // account-page cleanup. The actual account and encrypted source are
            // still unchanged; this refusal comes from the pinned incarnation.
            let (selected_setup, selected_installation) = captured
                .original_auth_setup(&auth_scope, &requirement)
                .unwrap();
            let selected_account = selected_setup.previous().unwrap().account();
            let unchanged_account = sources
                .accounts
                .account_record(&selected_account.scope, selected_account.id)
                .await
                .unwrap()
                .unwrap();
            assert_eq!(
                unchanged_account.status,
                brassclaw_auth::CredentialAccountStatus::Configured
            );
            let installations = brassclaw_extensions::PgExtensionInstallationStore::new(
                rig.pool.clone(),
                scope.tenant_id.as_str(),
            );
            let removing = brassclaw_extensions::ExtensionInstallationStore::claim_removal(
                &installations,
                brassclaw_extensions::ExtensionRemovalRequest {
                    scope: scope.clone(),
                    installation_id: selected_installation.installation_id().clone(),
                    generation: selected_installation.generation().unwrap(),
                },
            )
            .await
            .unwrap();
            assert_eq!(
                removing.phase(),
                brassclaw_extensions::ExtensionRemovalPhase::Removing
            );
            assert!(matches!(
                resolve(current.accounts.as_ref(), &scope, &requirement).await,
                Err(CredentialStageError::Backend)
            ));
            assert!(matches!(
                resolve(newer_child.accounts.as_ref(), &scope, &requirement).await,
                Err(CredentialStageError::Backend)
            ));
            assert_eq!(
                sources
                    .accounts
                    .account_record(&selected_account.scope, selected_account.id)
                    .await
                    .unwrap()
                    .unwrap(),
                unchanged_account
            );
            assert_eq!(
                sources
                    .secrets
                    .record_reference(&source.scope, &source.handle)
                    .await
                    .unwrap()
                    .unwrap(),
                source.record_reference
            );
            assert!(
                sources
                    .secrets
                    .leases_for_scope(&scope)
                    .await
                    .unwrap()
                    .is_empty()
            );
        }
    }
    stop.send(true).unwrap();
    heartbeat.await.unwrap();
    // An old in-memory host can still be open after the actual run completed.
    // Its missing captured child view must not prepare another OAuth original
    // before block_native_auth notices the terminal run.
    let completed = admitted
        .state
        .complete_run(brassclaw_turns::runner::CompleteRunRequest {
            run_id: attempt.run_id,
            runner_id: attempt.runner_id,
            lease_token: attempt.lease_token,
        })
        .await
        .unwrap();
    assert_eq!(completed.status, TurnStatus::Completed);
    assert!(host.check_dispatch_open().is_ok());
    if !check_removing {
        let stale_scope = ResourceScope {
            invocation_id: InvocationId::new(),
            ..scope.clone()
        };
        assert!(
            owner
                .authenticate(&host, &stale_scope, &child_before, &requirements)
                .await
                .is_err()
        );
        assert!(host.check_dispatch_open().is_err());
        let stale_auth_scope = AuthProductScope::new(stale_scope.clone(), AuthSurface::Api);
        assert!(
            auth.native_codex_owner()
                .unwrap()
                .read_oauth_setup(
                    &stale_auth_scope,
                    AuthFlowId::from_uuid(stale_scope.invocation_id.as_uuid()),
                )
                .await
                .unwrap()
                .is_none()
        );
        assert!(
            auth.flow_manager()
                .get_flow(
                    &stale_auth_scope,
                    AuthFlowId::from_uuid(stale_scope.invocation_id.as_uuid()),
                )
                .await
                .unwrap()
                .is_none()
        );
    }
    drop(owner);
    drop(bundle);
    drop(auth);
    Arc::try_unwrap(runtime)
        .ok()
        .unwrap()
        .shutdown()
        .await
        .unwrap();
}
