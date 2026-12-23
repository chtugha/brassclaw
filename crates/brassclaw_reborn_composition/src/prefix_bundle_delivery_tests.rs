#![cfg(test)]

//! Actual ticket-authorized sweep; legacy row fixtures establish no approval.
use super::*;
use crate::pg_prefix_scope_ticket::PrefixScopeTicket;
use brassclaw_host_api::{AgentId, InvocationId, ProjectId, TenantId, ThreadId, UserId};
use std::time::Duration;

fn ticket() -> PrefixScopeTicket {
    PrefixScopeTicket {
        tenant_id: format!("sweep-{}", Uuid::new_v4()),
        user_id: "operator".into(),
        agent_id: "agent".into(),
        project_id: "project".into(),
        conversation_id: format!("conversation-{}", Uuid::new_v4()),
        request_id: Uuid::new_v4(),
    }
}

fn runtime_scope(ticket: &PrefixScopeTicket) -> ResourceScope {
    ResourceScope {
        tenant_id: TenantId::new(ticket.tenant_id.clone()).unwrap(),
        user_id: UserId::new(ticket.user_id.clone()).unwrap(),
        agent_id: Some(AgentId::new(ticket.agent_id.clone()).unwrap()),
        project_id: Some(ProjectId::new(ticket.project_id.clone()).unwrap()),
        thread_id: Some(ThreadId::new(ticket.conversation_id.clone()).unwrap()),
        invocation_id: InvocationId::new(),
    }
}

async fn catalogue(
    pool: &PgPool,
    scope: &PrefixScopeTicket,
    id: Uuid,
    name: &str,
    tags: &[&str],
    status: &str,
    source: &str,
) -> Uuid {
    let tags: Vec<_> = tags.iter().map(|tag| (*tag).to_owned()).collect();
    pool.get().await.unwrap().execute("INSERT INTO reborn_extension_catalogues
        (id,tenant_id,user_id,agent_id,project_id,name,description,version,overview_doc,task_groups,child_component_ids,consumer_tags,validation_status,source,prompt_uid)
        VALUES ($1,$2,$3,$4,$5,$6,'Delivery fixture','1.0',$6 || ': metadata','[]'::jsonb,'{}'::uuid[],$7,$8,$9,7)",
        &[&id,&scope.tenant_id,&scope.user_id,&scope.agent_id,&scope.project_id,&name,&tags,&status,&source]).await.unwrap();
    id
}

#[tokio::test]
async fn prefix_sweep_is_complete_private_safe_ordered_and_ticket_bound() {
    let rig = crate::runtime::test_pg::pg_rig().await;
    let scope = ticket();
    let trusted = runtime_scope(&scope);
    let raw = Uuid::new_v4().to_string();
    let backend = PgSweepValidatedComponentsBackend::new(rig.pool.clone());
    backend.tickets.issue(&raw, &scope).await.unwrap();
    let mut ids: Vec<_> = (0..1002).map(|_| Uuid::new_v4()).collect();
    ids.sort();
    ids.reverse();
    let names: Vec<_> = ids
        .iter()
        .map(|id| format!("entry-{}", id.simple()))
        .collect();
    let count = rig.pool.get().await.unwrap().execute("INSERT INTO reborn_extension_catalogues
        (id,tenant_id,user_id,agent_id,project_id,name,description,version,overview_doc,task_groups,child_component_ids,consumer_tags,validation_status,source,prompt_uid)
        SELECT id,$2,$3,$4,$5,name,'Delivery fixture','1.0',name || ': metadata','[]'::jsonb,'{}'::uuid[],ARRAY['02:orchestrator'],'validated','authored',7
        FROM unnest($1::uuid[],$6::text[]) AS original(id,name)",
        &[&ids,&scope.tenant_id,&scope.user_id,&scope.agent_id,&scope.project_id,&names]).await.unwrap();
    assert_eq!(count, ids.len() as u64);
    let mut expected: Vec<_> = ids
        .iter()
        .zip(&names)
        .map(|(id, name)| (23u16, 7i64, *id, name.clone(), format!("{name}: metadata")))
        .collect();
    for (name, tags, uid) in [
        (
            "validation-marker",
            vec!["02:orchestrator", "05:validation"],
            7i64,
        ),
        ("negative-uid", vec!["02:orchestrator"], -1),
        ("zero-uid", vec!["02:orchestrator"], 0),
    ] {
        let id = catalogue(
            &rig.pool,
            &scope,
            Uuid::new_v4(),
            name,
            &tags,
            "validated",
            "authored",
        )
        .await;
        rig.pool
            .get()
            .await
            .unwrap()
            .execute(
                "UPDATE reborn_extension_catalogues SET prompt_uid=$1 WHERE id=$2",
                &[&uid, &id],
            )
            .await
            .unwrap();
        expected.push((23, uid, id, name.into(), format!("{name}: metadata")));
    }
    let skill = Uuid::new_v4();
    let literal = "Unicode ü: source-like data; host.forbidden() is not executed";
    rig.pool.get().await.unwrap().execute("INSERT INTO reborn_skills
        (id,tenant_id,user_id,agent_id,project_id,name,description,body,class_code,consumer_tags,validation_status,prompt_uid)
        VALUES ($1,$2,$3,$4,$5,'usage','Delivery fixture',$6,2,ARRAY['02:orchestrator'],'validated',7)",
        &[&skill,&scope.tenant_id,&scope.user_id,&scope.agent_id,&scope.project_id,&literal]).await.unwrap();
    expected.push((2, 7, skill, "usage".into(), literal.into()));
    let mut other = scope.clone();
    other.user_id = "another-user".into();
    other.agent_id = "another-agent".into();
    other.project_id = "another-project".into();
    let system = catalogue(
        &rig.pool,
        &other,
        Uuid::new_v4(),
        "system-public",
        &[],
        "validated",
        "system",
    )
    .await;
    expected.push((
        23,
        7,
        system,
        "system-public".into(),
        "system-public: metadata".into(),
    ));
    let mut foreign = other.clone();
    foreign.tenant_id = "another-tenant".into();
    for (row_scope, name, tags, status, source) in [
        (
            &scope,
            "hidden-private",
            vec!["02:orchestrator", "05:validator"],
            "validated",
            "authored",
        ),
        (
            &scope,
            "hidden-pending",
            vec!["02:orchestrator"],
            "pending",
            "authored",
        ),
        (
            &other,
            "hidden-system-private",
            vec!["05:validator"],
            "validated",
            "system",
        ),
        (
            &other,
            "hidden-other-scope",
            vec!["02:orchestrator"],
            "validated",
            "authored",
        ),
        (
            &foreign,
            "hidden-other-tenant",
            vec!["02:orchestrator"],
            "validated",
            "system",
        ),
    ] {
        catalogue(
            &rig.pool,
            row_scope,
            Uuid::new_v4(),
            name,
            &tags,
            status,
            source,
        )
        .await;
    }
    expected.sort_by_key(|row| (row.0, row.1, row.2));
    let result = backend.sweep_and_format(&raw, &trusted).await.unwrap();
    assert_eq!(result.component_count, expected.len());
    let original: String = expected
        .iter()
        .map(|(code, uid, _, name, content)| {
            format!(
                "\n\n## {code}:{uid}  {}  \"{name}\"\n\n{content}",
                class_label(*code)
            )
        })
        .collect();
    assert!(result.bundle.starts_with(&original));
    assert!(result.bundle.contains("Architecture & Design Reference"));
    assert!(!result.bundle.contains("hidden-"));

    let mut wrong = trusted.clone();
    wrong.tenant_id = TenantId::new("other-tenant").unwrap();
    let mut wrong_user = trusted.clone();
    wrong_user.user_id = UserId::new("other-user").unwrap();
    let mut wrong_agent = trusted.clone();
    wrong_agent.agent_id = None;
    let mut wrong_project = trusted.clone();
    wrong_project.project_id = None;
    let mut wrong_thread = trusted.clone();
    wrong_thread.thread_id = None;
    for invalid in [wrong, wrong_user, wrong_agent, wrong_project, wrong_thread] {
        assert!(
            matches!(backend.sweep_and_format(&raw,&invalid).await,Err(PrefixBundleCapabilityError::Backend(message)) if message=="scope ticket does not match the trusted turn scope")
        );
    }
    for invalid in ["unknown", "expired", "consumed"] {
        let token = Uuid::new_v4().to_string();
        if invalid != "unknown" {
            backend.tickets.issue(&token, &scope).await.unwrap();
            let sql = if invalid == "expired" {
                "UPDATE reborn_prefix_scope_tickets SET expires_at=now()-interval '1 second' WHERE ticket_hash=$1"
            } else {
                "UPDATE reborn_prefix_scope_tickets SET consumed_at=now() WHERE ticket_hash=$1"
            };
            rig.pool
                .get()
                .await
                .unwrap()
                .execute(sql, &[&ticket_digest(&token)])
                .await
                .unwrap();
        }
        assert!(
            matches!(backend.sweep_and_format(&token,&trusted).await,Err(PrefixBundleCapabilityError::Backend(message)) if message=="scope ticket is invalid, expired, or consumed")
        );
    }
    catalogue(
        &rig.pool,
        &scope,
        Uuid::nil(),
        "corrupt-identity",
        &[],
        "validated",
        "authored",
    )
    .await;
    assert!(
        matches!(backend.sweep_and_format(&raw,&trusted).await,Err(PrefixBundleCapabilityError::Backend(message)) if message=="prefix component identity is invalid")
    );
}

#[tokio::test]
async fn prefix_sweep_retains_one_snapshot_across_real_interleaved_updates() {
    let rig = crate::runtime::test_pg::pg_rig().await;
    let scope = ticket();
    let trusted = runtime_scope(&scope);
    let raw = Uuid::new_v4().to_string();
    let backend = PgSweepValidatedComponentsBackend::new(rig.pool.clone());
    backend.tickets.issue(&raw, &scope).await.unwrap();
    let id = catalogue(
        &rig.pool,
        &scope,
        Uuid::new_v4(),
        "snapshot-original",
        &[],
        "validated",
        "authored",
    )
    .await;
    let mut locker = rig.pool.get().await.unwrap();
    let lock = locker.transaction().await.unwrap();
    let pid: i32 = lock
        .query_one("SELECT pg_backend_pid()", &[])
        .await
        .unwrap()
        .get(0);
    lock.batch_execute("LOCK TABLE reborn_tools IN ACCESS EXCLUSIVE MODE")
        .await
        .unwrap();
    let sweep = tokio_util::task::AbortOnDropHandle::new(tokio::spawn(async move {
        backend.sweep_and_format(&raw, &trusted).await
    }));
    // The first table has established the snapshot before the second table's
    // real PostgreSQL relation lock blocks it. No fake backend or sleep race.
    tokio::time::timeout(Duration::from_secs(10),async {
        loop {
            let blocked: bool = rig.pool.get().await.unwrap().query_one("SELECT EXISTS(SELECT 1 FROM pg_stat_activity WHERE $1=ANY(pg_blocking_pids(pid)) AND state='active')",&[&pid]).await.unwrap().get(0);
            if blocked {break;}
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    }).await.expect("actual sweep reaches the second-table lock");
    rig.pool.get().await.unwrap().execute("UPDATE reborn_extension_catalogues SET overview_doc='new committed content' WHERE id=$1",&[&id]).await.unwrap();
    lock.commit().await.unwrap();
    let result = tokio::time::timeout(Duration::from_secs(10), sweep)
        .await
        .expect("sweep completes after releasing its lock")
        .unwrap()
        .unwrap();
    assert_eq!(result.component_count, 1);
    assert!(result.bundle.starts_with(
        "\n\n## 23:7  Catalogue  \"snapshot-original\"\n\nsnapshot-original: metadata"
    ));
    assert!(!result.bundle.contains("new committed content"));
    let persisted: String = rig
        .pool
        .get()
        .await
        .unwrap()
        .query_one(
            "SELECT overview_doc FROM reborn_extension_catalogues WHERE id=$1",
            &[&id],
        )
        .await
        .unwrap()
        .get(0);
    assert_eq!(persisted, "new committed content");
}
