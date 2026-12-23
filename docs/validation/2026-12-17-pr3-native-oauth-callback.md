# Native OAuth callback custody

This packet extends the existing PostgreSQL Auth callback owner and the factory's
existing provider registry. It retains callback input, prepared client/request,
acknowledged transport and the actual issuer response as encrypted originals.
It publishes exact token generations, client binding, account/requirement changes
and an authenticated result capsule in one transaction. Reading a committed
result does not repeat the issuer request or require the current provider client.

Unknown HTTP outcomes remain unresolved. Cancellation can retain an attributable
late response; an installation in `Removing` cannot publish new token outputs.
The host still performs its normal authorization and preflight checks. Public
request deserialization does not accept privileged runtime classes.

## Validation status

The reviewed source is based on `d0de246ee4a2bd24ce7bba12b0a5c916a23175ea`.
The frozen source manifest SHA-256 is
`14f6662551955f64616f10a5ad30238b01511eb4d45062d673cc11dee06b4146`.

- Native strict Clippy for Secrets and Composition, all targets and features:
  passed (`r1819`); formatting and panic checks reuse successful identical-source
  checks from `r1814`.
- Architecture: 33 fresh cases passed against the corrected source (`r1821`).
- SecretStore: eight real PostgreSQL integration cases passed (`r1795`), including
  opposing-order/duplicate-input concurrency for the complete canonical lock set.
  The affected Secrets source is unchanged in the current snapshot.
- Linux callback behavior: all 12 new real-PostgreSQL/loopback-HTTP cases passed
  in `r1815`, with zero failures or ignored cases. Own fixture/postmaster process
  end and subsequent temporary-resource cleanup are confirmed. Strict Secrets
  and Composition Clippy, all targets and features, passed without warning or
  error diagnostics. Independent acceptance (`r1822`) verified the source,
  actual case results, programme/debug archives and process-end records.

The preceding Linux execution (`r1805`) ran 57 cases: 48 passed and nine failed.
All 45 existing callback/reference cases passed. Of the 12 new cases, three
passed and nine failed. The failures exposed a private preparation decoder that
rejected the captured `System` runtime and a DCR fixture that had not completed
the actual registration publication. The correction accepts `System` only inside
the authenticated private preparation decoder, and completes and verifies the
fixture's persisted `Ready` state before obtaining PKCE. It does not relax the
public decoder, host preflight or token publication guards.

The current Linux batch executed all 12 new cases again. The 45 existing passing
cases are separately scoped reused evidence, not 45 additional executions. Both
programmes retain the complete 1,680-name Composition library inventory.

Current Linux programme SHA-256:
`1740e143e6de86fdb47194c185dc6784083084b9a40c3cb44739c870e9159ba1`.
Current Linux strict-log SHA-256:
`f39d3dbec0872b730d1fd50911bb9152dfb857fbccb036b324e4d8ae531d8121`.
Native strict-log SHA-256:
`115d58fb858b71292c1edfb40fc8488b8d9dcd4a29b5267711b83b350d11ef58`.
The compiled normal library and test programme were both rebuilt for the
correction. The actual executable, split-debug originals and preceding failed
programme archives remain checksum-verified; superseded disposable codegen data
was retired only after the actual build ended and its required artifacts were
retained. The required disk floor was unchanged.

Canonical-target receipts are
`validation/pr3-native-callback-linux-r1815/accepted.json`,
`validation/pr3-native-callback-native-r1819/accepted.json`,
`validation/pr3-native-callback-secret-native-r1795/accepted.json`, and
`validation/pr3-native-callback-architecture-r1821/accepted.json`.
Build results, actual final notification receipt, local notification acceptance
and Screen endings were checked separately for both the batch and its
independent acceptance run. Neither session remains running.

## Remaining boundaries

This packet does not complete native Refresh custody, callback-original uninstall
settlement, `AuthOriginalsSettled`, or the public uninstall hook. The authorized
uninstall scope remains all extension-owned accounts in the authenticated tenant;
Shared, UserReusable and System accounts remain preserved. The tests use dedicated
temporary PostgreSQL and actual host/loopback HTTP, with no live Google or Notion
access. It creates no component approvals or new Recipe/Tool capability.

The [complete preceding CI matrix](2026-12-17-pr3-complete-ci-d0de.md) records the
published base's remaining audit, E2E and ARM runner-capacity failures separately.
