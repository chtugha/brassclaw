# PR3 SharedPool replay and gateway lifecycle repair

The ordinary SharedPool PostgreSQL reader ignored `ReadScope` and incompletely
partitioned authority. A real model reply was persisted, but the live browser
rejected a projection from another thread. Runtime and audit readers now apply
store/payload tenant, user, exact optional agent and requested project/thread/
process filters before `LIMIT`. They observe one stream head, reject invalid
limits/future cursors, and advance across filtered tails. Projection validation
and permissions remain effective. The replay type comment is reconciled with
the existing events/projections contract; it already requires filtered progress.

An actual browser restart then exposed graceful shutdown waiting on an open
SSE response. Host ingress now ends only SSE bodies when its shutdown channel
fires or closes. Ordinary in-flight HTTP requests still drain. A real listener
case checks both behaviors for explicit shutdown and sender loss.

The migrated connection/chat/SSE/HTML/CSP/smoke cases submit real v2 messages and
read their correlated durable timelines. The synthetic model and Prefix pair
are configured through supported operator APIs, not legacy database approval
writes. This proves test transport, not real-model quality. Network-cut cases
use a transparent owned TCP relay; responses and frames are not fabricated.
Chat copy restores selected plain text while leaving cross-boundary selections
to the browser. Text-only attachment refusal does not claim file extraction.

Validation over `9be6bfb0215d0b0a273f8c3b2ee6f67108a58399` plus the reviewed
repair uses the canonical native target and an independent immutable Modal build:

- R753: event-store all-target strict Clippy (`postgres`), Composition all-target
  strict Clippy (`postgres,skills-db,test-support,migrate-from-libsql`) and the
  actual root product/companion build passed. R755 then passed six real live
  model/Tool/sidebar/multiple/empty chat cases; its later network-emulation
  failure was retained and corrected with the actual TCP relay.
- R754: Apple Composition libtest cross-compilation and companion packaging
  returned zero. Initial collection refused the local disk reserve; R766
  collected that same original job, without recompilation or resubmission.
  Job `402b02db-7057-42c2-adec-c3c9fac6448f`, image
  `im-qm70mVr4NTtFZgxk748qWZ`, manifest
  `6e7d0d1cce1d3e83139f3c2174b762065fd7d9db4b89d49d46a7c17a78a03421`.
  Collected libtest SHA-256:
  `2abe05deed15b05c902201f10088591f27fb60e91b348b8f1147ed80ee0c319f`.
- R761: `native_shared_pool_replay_filters_authority_before_pagination` ran on
  dedicated native PostgreSQL: **1 passed, 0 failed, 0 ignored**, 2.956 seconds.
  Log SHA-256 `13247139aec3847633078dcc9f80ca3f66d5ee70d98598d0427c9aca801e25ff`.
  Runtime/audit authority, optional filters before pagination, trailing progress,
  empty streams and invalid requests are covered. This case does not execute
  a model or worker. PostgreSQL/process groups ended normally and were checked.
  Exact PG/runtime/compiler inputs remained at the remote manifest. Independent
  E2E/workflow inputs, ingress-only shutdown files and the one unused chat JS
  file were explicitly excluded. The complete lockfile was checked to differ
  only by the unused ingress package's existing `futures` dependency edge.
- R762: ingress all-target strict Clippy and **4 actual listener cases passed**.
  Logs: `89d48a0b02a0f330d67bf6d576feccd5fc2056a26fe6a9fed41248c2e6688f17`
  and `7a30562cfddda8626745da21be3b83effd19f72b359a0a2910cef1e6a46e2a9d`.
  The subsequent product preflight refused disk space before invoking Cargo;
  the failed batch is preserved, rather than counting it as a product build.
- R765: actual root CLI/companion build passed in 146.776 seconds. Product
  SHA-256 `e75b57440995f56b593f7ee0cd07f74aa83b5f94390ce4c79abe35a65e1f029b`;
  companion `8e15a6eec2fa4591cf617ca635ac28a818d70160b34cecaa74d76c3f276f797a`.
  Compiler inputs were frozen; only independent E2E/workflow inputs were excluded.
  The existing macOS linker reports a large unwind section; this build warning
  is retained, not described as a failed strict Rust lint.

R760's seven successful SSE cases and actual open-stream shutdown failure remain
in the original logs. With the new product, R771 passed 19 cases, including that
open-browser restart, actual TCP reconnect/fanout, auth rejection, CSP, HTML
sanitization and current shell. Its following slash-response assertion was wrong:
the existing model fixture deliberately answers unknown slash names differently.
No runtime code or mock response was changed to satisfy that assertion. R772
checks the actual model request and fixture response and passed the remaining
12 cases, including clipboard behavior, attachment refusals, raw SSE keepalive,
stale cursor replay, connection-limit release and the actual model/Tool smoke.

R771 log SHA-256:
`c380ed0336878d00b36a624cb180a28e072ef3a49a26b257bd8c4d3704070330`.
R772 log SHA-256:
`75c7de8b37207b61532df195b4b4cd57caea8ae74fec45874486d01163d5e6c2`.
R772's 12 cases passed in 88.800 seconds. Both batches preserved their selected
program/companion hashes and Python/compiler-fixture sources, and left no owned
process-group members or PostgreSQL PID files. These 31 cases plus R755's six
unchanged live-chat cases cover all 37 cases in the migrated seven scenario files.
This is scoped local acceptance, not a green full CI run. Syntax/format and diff
checks pass. Completed Screens' build results, final notification acceptance,
actual chat receipt and socket ends were checked separately.

Disk recovery preserved required programs and receipts. Optional compiler caches
were retired under native/session locks. Twelve older successful libtests were
losslessly gzip-archived and fully decompressed/hash-checked before removing their
canonical copies. Archive capacity stopped a thirteenth: its original remains;
only its closed incomplete gzip was removed. Original job/acceptance states were
not rewritten. R769's cache precondition and R767's fixture-space preflight failed
before deletion or test execution; neither is test acceptance. R770's revised
cache audit determines session recency from retained compiler output mtimes,
because deleting caches changes directory mtimes. Current artifacts remain intact.

Full CI still includes the unmigrated Python groups. Chrono/Chrono-TZ migration
and its existing retained-worker upgrade dependency remain open; no advisory
ignore, lowered guard, skipped matrix or old engine fallback is introduced.
