# Unselected Auth account mutations share the retained removal boundary

This receipt applies to parent `a60302494d7257f098b86c4ff3e85ec49305ff36` plus the nine source paths captured in the frozen R1558 source manifest (10,363 entries). The following commit retains those exact qualified bytes. The separate [complete original CI receipt](2026-12-17-pr3-complete-ci-a603.md) covers the published parent, not this successor.

## Behavior and ownership

Historical extension-owned accounts can lack an installation original. Generic creation, mutation and refresh admission must not invent one from the currently installed package. The first removal claim must also wait for an already admitted unselected writer, including when there was no current installation row at admission.

The existing PostgreSQL Extensions store owns a transaction boundary keyed by tenant and extension. Its first removal-original claim takes that boundary before the installation row, then verifies the actual locked identity and generation. Its negative Auth admission check runs in the caller's READ COMMITTED transaction before account/secret locks and refuses if any retained removal exists. Completed removals remain a negative barrier after reinstall. An advisory-key collision only serializes transactions and grants no authority.

The native Auth owner uses that boundary for new unselected Owned accounts, non-revocation generic mutations and fresh unknown-origin refresh admission/publication. Captured origins retain their exact installation guard. No new table, runtime Tool, permission or provenance flag is introduced. Pure status-only revocation remains available; shared, user-reusable and system ownership is preserved. Original refresh readback precedes admission; returned issuer outcomes remain independently recordable. Changed or revoked accounts can receive retained Superseded receipts after removal without replay or restored credentials. Unknown COMMIT acknowledgement does not authorize replacing an identity or repeating an effect.

## Actual validation

- **128 affected caller cases are covered:** 101 applicable unchanged actual passes from R1549, three from R1554 and 24 actual successor cases from R1571. R1573 independently verified the complete name set and execution records. This combines applicable executions; it does not claim a single full 128-case run of the successor executable. Six unchanged filesystem-only cases are reused separately.
- **Seven direct Extensions PostgreSQL integration cases pass in R1536:** exact incarnation/tenant checks, removal serialization, post-wait visibility, stale-isolation refusal, same-generation manifest migration, retained-removal restoration refusal and activation-waiter fencing. These use actual PostgreSQL row/advisory locks, not mocked ordering.
- **Strict Clippy passes for Extensions and Composition, all targets and features, on macOS and Linux.** Native R1559 emits 43 artifacts; Linux R1573 completes the corresponding strict checks. All 33 native architecture cases pass against the current source, and workspace formatting passes.
- The unchanged no-panics checker passes the full base comparison and all nine working source paths, including the new module. Its 11 self-tests remain applicable. Direct inner `cfg(test)` guards now identify three modules already included through test-only parents; no scanner waiver, case removal or production suppression is introduced.

The emitted Linux Composition library contains all preceding 1,626 names plus exactly four unselected-account cases and three unknown-origin refresh cases: 1,633 names, none removed. Its SHA-256 is `7608235a9c702730ed425b93b9d1bd8cf42d95a40152d9ed8281ef094c8607d3`. The direct Extensions integration executable SHA-256 is `a3d73b95acad6a434cef637993155d1c975f60a0a0ba246061e6db6f02eeb74e`.

Linux uses the existing locked/offline all-feature configuration, optimized development profile with debug information, assertions, overflow checks and unwind panics. Native and remote evidence are attributed separately. Dedicated temporary PostgreSQL instances run as the unprivileged fixture user; their processes end before temporary cleanup. Executables and required split-debug originals are retained. R1573 and R1536 independently verify source hashes, actual execution names/totals, process cleanup, accepted and actually received final notifications, and ended Screen sessions.

## Preserved failures and evidence

The first runner stopped before behavioral execution because its prefix omitted the existing `stale_refresh_preparation_` case; the corrected selection preserves all intended cases. Two new fixture bodies initially attempted ordinary installation restoration, which correctly failed. Each now explicitly asserts that refusal and restores through the existing coherent manifest/installation owner. Production behavior and shared helpers were unchanged by these fixture corrections. Subsequent disk-floor stops ran zero behavioral cases; the final strict continuation completes only the unfinished check. No failed or unexecuted case is counted as a pass. Closed incremental caches were retired only after executable/debug retention and verification; the original logs and partial outcomes remain retained.

Local evidence lives under `/Users/ollama/brassclaw-target/validation/`: `pr3-unselected-admission-fixture-preparation-r1558/source.json`, `pr3-unselected-admission-fixture-native-r1559/accepted.json`, `pr3-unselected-admission-fixture-strict-linux-r1573/accepted.json` and `pr3-generation-contract-linux-r1536/accepted.json`. The R1573 receipt's pending direct-contract field records its historical point in time; R1536 subsequently completes those seven contracts without rewriting the earlier receipt.

## Limits

This package does not connect the public uninstall hook, settle private Auth originals, or finish specialized unselected Manual/OAuth/DCR writers. Account scan completion does not establish Auth-original settlement. Required uninstall scope remains all extension-owned accounts in the authenticated tenant while preserving shared, user-reusable and system accounts. Controlled issuer inputs do not establish external Google HTTP success. These are scoped runtime/store checks, not whole-CI acceptance or full-v3 completion.
