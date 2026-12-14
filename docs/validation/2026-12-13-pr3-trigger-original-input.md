# PR 3: trusted trigger admission retains the original transcript address

The actual Linux trigger poller repeatedly retried admission without producing a
Run. R993 traced this through the real Conversation owner: the accepted delivery
ID is `message:<uuid>`, while the already materialized transcript is addressed by
`thread-message:<ulid>` and native Turn admission requires `msg:<ulid>`. The
original direct-thread actor fallback also needed its existing owner made
explicit at this native transcript boundary.

The Conversation store now resolves the transcript address from its persisted
accepted original. The opaque delivery ID continues to own idempotency and the
stored submission response. A changed retry cannot substitute a content address,
actor or receive time. A submitted duplicate returns its retained response before
another address lookup or submission. Trusted ActorFallback ownership becomes the
original actor's explicit owner; explicit owners and ownerless scopes retain their
existing meaning. Native transcript admission still verifies actual message ID
and scope within the Run's commit transaction. An address is not authority.

The in-memory repository implementation refreshes its retained state under the
existing mutation lock and refuses missing or ambiguous originals. The existing
filesystem wrapper delegates to that owner. Other backends keep their previous
opaque-reference contract by default; native admission does not silently accept
an unresolved opaque address. No new workflow loop, model fallback or direct Tool
execution path is introduced.

## Scoped evidence

- **R1004:** all 8 Conversation unit tests and strict all-targets Clippy pass.
  The new refusal/retry case uses a different incoming transcript address and
  timestamp after a rejected submission. Both submissions retain the original
  canonical address, timestamp and actor owner; a completed replay creates no
  extra submission. Unknown-original lookup refuses.
- **R1006:** all 54 existing/new backend and inbound contract cases pass (1 CAS,
  3 filesystem, 50 ingress). The new filesystem case reopens durable state,
  submits a changed retry, preserves the original reference and refuses another
  tenant's lookup. Strict all-targets Clippy passes.
- **R1005:** the fresh actual Linux integration build passes the due trigger,
  recurring trigger, disabled-poller, future-slot and unpaired-actor cases (5
  passed). All original 15-second firing and 5-second settlement limits remain.
  All test child groups and dedicated PostgreSQL instances are confirmed ended.
  [Run and exact source](https://github.com/chtugha/brassclaw/actions/runs/49279111187).
- The sixth R1005 case fails before firing because it expects a null prompt in
  the authenticated create result. The current native `trigger_output` contract
  and `builtin_trigger_create_stamps_caller_scope_and_persists_record` test
  explicitly retain the caller's own prompt. The corrected integration assertion
  keeps every subsequent pairing, persisted-original, delivery and settlement
  check, and retains omitted tenant/creator identities. Its affected real case
  passes in [R1014](https://github.com/chtugha/brassclaw/actions/runs/49282845192)
  (1/0/0, 22.95 seconds) after a fresh default-profile Linux integration build.
  Its process group and dedicated PostgreSQL instance are confirmed ended.

R1005 remains a partial packet. Its five unchanged passing cases plus the
corrected affected R1014 case establish all six scoped trigger scenarios; they
do not establish full PR CI. The current test captures cross-crate native spans
through the existing test-only tracing dependency and includes the settled
record in failure diagnostics. No production logger or callback is changed.
The archived integration ZIP is retained on the authorized test host at
`/var/tmp/brassclaw-pr3-r1005-artifact/artifact.zip`, with verified SHA-256
`508ef92ccf9dfe761adb8df1adb834cec9abca09518de53ce4ecca095de0eee1`.
The exact program digest is
`5ea5f26f1f8d2f83913ca3b1b5d2518e09ca9927823b8cb4a26bdd5fde09ed0f`;
the actual companion worker is
`fe2b7880724d8294804d639b2d76fa6263155cc34604d1672f472e9c954e5aae`.
Local native receipts are in `target/validation/pr3-trigger-reference-local-r1004`
and `target/validation/pr3-trigger-reference-local-r1006`.

## Qualified production and Conversation contract source

- `crates/brassclaw_conversations/src/traits.rs`: `b10273a52a9ce76c535122634fbcc89cf51d66bbd700bc61daf36a2ccc71c4ed`
- `crates/brassclaw_conversations/src/memory.rs`: `a634605718bbfa25c90c0d68ae3268ca4545dee8789ad708c3d2825242f42b5e`
- `crates/brassclaw_conversations/src/filesystem_store.rs`: `18ab5f49fb18dfaa965560081415addfbf346bc13016b5ef9160155d94cc02ad`
- `crates/brassclaw_conversations/src/inbound.rs`: `e168e058dd8008031aabd4948c6e0869296e42e1f682a0bd5f935a4c00a55cde`
- `crates/brassclaw_conversations/tests/filesystem_store_contract.rs`: `c6b8ceb24efbf01dd435369e8252bd16e5703dbed6f1b841e6c4e78cf60aed4e`

R1014 exact test executable SHA-256:
`f6cf695cca7ce134da24d70273bca0088aaeaa543c1b2c47896340fc547ddd64`.
The worker is unchanged from R1005. Corrected fixture SHA-256:
`38ddf6a43e6248666795d3996d98e494c5723d493091237f6091b9816cc945f0`;
case log SHA-256:
`d85f09f0c44e5cc0b5d585c87faa2213a07381c6f5ff61b45816d7c210b8a071`.
GitHub retains artifact `16750003225`, ZIP digest
`c6b5d7854333e634d385b31e85a1dcd81b697f37aaa6333642ebf771cb47cdec`.
