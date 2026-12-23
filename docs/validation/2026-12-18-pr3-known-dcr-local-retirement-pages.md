# Confirmed DCR local retirement and bounded private pages — 2026-12-18

The existing native Auth owner can retire a completed ExtensionOwned DCR original locally after its exact retained issuer-cleanup result and account cleanup are confirmed. The operation performs no provider lookup or issuer request. The bounded known-private page owner now includes those originals while keeping general Auth inventory pending.

## Existing owners and behavior

`PgAuthProductServices::retire_completed_dcr_original_for_uninstall` uses one existing transaction client and transaction, locking removal, flow, account and canonical Secret identities in that order. It verifies the captured removal incarnation, completed DCR disposition, confirmed issuer outcome, current revoked Owned account, exact retained cleanup digest and actual encrypted output closures. Existing DCR selections, refinements and confirmations close all eleven local identities atomically with the final flow write. Suppressed writes roll back the closures. An unknown COMMIT reply stays an error; retry reads the same authenticated closed original without another issuer operation or another closure generation.

An already confirmed historical closure is read before consulting today's mutable account projection. Fresh closure still requires the actual unsettled Removing incarnation. The existing product-auth lifecycle facade delegates to this native owner. The extracted pure metadata selector preserves the existing generic cleanup reader's physical ordinary-byte check and exact parent authentication; its former unreachable branch now returns a classified conflict.

`known-private-auth-retirement-page/2` adds a bounded DCR phase after Manuals. Partial private `/1` cursors retain their original phases, reference seeds and Manual-to-terminal transition; only an explicit unblocked old terminal adopts `/2` DCR work. Native `/1` remains unchanged, including its qualified terminal adoption into the private sweep. A quarantined terminal cannot be adopted. Unknown issuer cleanup stays `UnresolvedEffect`, failed progress writes preserve exact closed originals, and only successful reconciliation clears that row's quarantine.

The page still ends at `InventoryRequired`. It never acknowledges `AuthOriginalsSettled`. Shared and UserReusable DCR material remains untouched. The System fixture asserts the existing callback-publication denial and noncompleted flow, then verifies grant removal preserves the System account's other fields and actual ordinary Secret reference. No System authorization rule was relaxed.

## Applicable execution evidence

| Source/result | Applicable cases |
| --- | --- |
| Initial local-retirement batch r2220 | 24 retained successes: 18 actual PostgreSQL cases and six existing memory/fault-port regressions |
| Connected page batch r2229 | 21 actual PostgreSQL successes: six new partial-plan/page cases and fifteen existing page consumers |
| Final fixture correction r2240 | One freshly built and executed PostgreSQL System/Shared/UserReusable preservation case; zero failed or ignored |

These are **46 distinct applicable cases**, including 40 PostgreSQL cases and six memory/fault-port cases. They are not 46 fresh executions on the final snapshot or a full-suite total. Exact source comparison establishes reuse: the final change affects only the failed System fixture's final account assertion; all production bytes and the other tested subjects remain unchanged.

The six new child cases cover reconciliation of an existing partial plan without reclosing, provider-unavailable recovery through the existing facade, preservation of reusable material in real page selection, unknown issuer quarantine without DELETE replay, failed checkpoint readback, legacy private continuation/adoption and current-account rechecking before quarantine removal. The initial atomic-owner cases additionally cover a one-connection pool, suppressed final writes, actual COMMIT acknowledgement loss, foreign identities, current account/removal fences and historical closure readback.

Both hosts passed Composition Clippy for all targets/features on the production snapshot. Native formatting, panic checks and 33 architecture cases passed. The final test-only assertion correction was formatted and freshly compiled, executed and linted on Linux; the earlier native production/architecture results apply to unchanged production. No fresh native Composition behavior or native lint of that last assertion is claimed.

The two earlier fixture failures remain recorded. The first attempted to complete a System callback that the existing owner correctly refuses. The revised fixture then compared an unchanged modification timestamp after real grant removal; only `updated_at` differed. The final assertion permits that legitimate metadata change, compares every other account field and reaches the unchanged final ordinary Secret-reference assertion. Neither failed batch was retroactively reported as fully passing.

## Source, artifacts and limits

Final source manifest: `/Users/ollama/brassclaw-target/validation/pr3-known-dcr-pages-system-correction-r2238/source.json`, SHA-256 `8170699b79eab1fcbce3f3277961e91423645acb0393a4635b31143fd3000210`, based at published head `e0e96e8736599938f9d21c7125b900f579adea4d` with the reviewed pending source captured explicitly. The final actual Linux test programme SHA-256 is `6a3544312e3616bd95b20d989da75b21120714977fa5b0c4403ecbfbe501c147`; its profile retains opt-level 1, debug information, assertions, overflow checks and unwind support. Its 1,751-name library inventory preserves every preceding name. The unchanged normal production library was reused and its exact hashes verified.

Canonical final evidence is under `/Users/ollama/brassclaw-target/validation/pr3-known-dcr-pages-system-linux-r2240`, including `accepted.json`, raw execution results, source, programme/split-debug archive records and independent remote verification. It references the independently checked partial receipts for r2220 and r2229. Latest Linux strict-log SHA-256: `2fee9a82b71e319d3164172e0940b8422a9c71b7be394cf67a90c975d4c88105`. Native production strict-log SHA-256: `cf434251b961f3ad086583122dafecd1b00bf301e363d42a248866846762af8e`.

All own PostgreSQL processes ended before their disposable resources were removed. Programme and split-debug originals were archived and verified before closed caches were retired for the unchanged disk reserve. Foreign processes, actual workers and original qualification archives were preserved. All producer and independent-reader final notifications were actually received and accepted, and their Screen sessions ended. Final independent reader `pr3-known-dcr-pages-system-accept-r2241.py` succeeded in Screen r2245.

The existing Native CI job now selects the twelve local-retirement cases explicitly. Expected next inventories are 2,023 Composition names and 61 Native cases per host; actual hosted execution requires the next original CI logs. The [complete preceding CI receipt](2026-12-18-pr3-complete-ci-e0e96e873.md) covers the earlier published head, including its remaining failures.

General physical inventory, superseded publication/output lineage, unknown or late issuer effects, protected-consumer reconciliation and the public irreversible tenant-wide uninstall workflow remain open. No live external issuer qualification, ordinary component activation, cross-upgrade original-worker restoration or full-v3 completion is claimed.
