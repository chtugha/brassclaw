# B1 supporting full-suite CI corrections

Status: investigation and sequential implementation in progress. This supports
the existing B1 acceptance gate; it replaces no class profile, approval or Bob
step. Finish each correction's actual source review, then combine only the
necessary compilation/checks for the connected reviewed source.

## Observed gate and retained inventory

Commit `135719b075907b7a80b940e077e5db4c35f0ef5c`, Tests (Reborn)
run 46762302735, Composition job 143054459692: 1459 passed, 47 failed, seven
ignored. The failure inventory and initial panic context are retained in
`/private/tmp/brassclaw-ci135-composition-failures.json`; the original job log is
the authoritative receipt, not a local rerun. Some panic output belongs to
expected-panic tests and must not be classified as another failure.

All other crate jobs passed. The Code Style failure is the existing Chrono/
Chrono-TZ dependency migration; its existing dependency-health subplan remains
the owner. E2E substrate/runtime/architecture Rust jobs and product build passed;
actual Python scenarios still fail and require their existing route/custody
migration. No bypass or all-CI claim is allowed.

## Accepted supporting slices — 2026-12-02

Steps 1 and 2 below are implemented and accepted through their actual callers:
[historical inbound](../validation/2026-12-02-ci-historical-inbound.md) and
[retained review preparation](../validation/2026-12-02-ci-review-preparation.md).
Failures and harness corrections remain documented; no full-suite pass is claimed.
The admission/cancellation connection-custody repair is also accepted under
[subplan 28](subplan_step28_of_bob1.md). Step 3's installation-observer fault
scope is accepted through [subplan 29](subplan_step29_of_bob1.md) and its
[ten-case native receipt](../validation/2026-12-03-installation-observer-faults.md).
Continue the remaining recorded clusters, including explicit original-readback
fixtures; neither supporting acceptance closes the full CI gate.

The two private Structure/Pure original-readback fixtures are now accepted too:
explicit native preparation precedes their unchanged audit and settings reduction.
Both actual callers, Modal compilation/collection and strict lint pass; see
[the exact receipt](../validation/2026-12-03-ci-structure-original-fixture.md).
The expanded queue submission is now accepted under
[subplan 30](subplan_step30_of_bob1.md): complete locked capture reuses the SQL
owners without redundant large-body exchanges or duplicate digest work. The
unchanged large HTTP/deadline case and seven other native queue cases pass,
including new request-membership/JSONB/checksum attacks. The real ownership-loss
fixture also requires the existing public aggregate shutdown error and passes.
See [the exact receipt](../validation/2026-12-03-ci-original-queue-capture.md).
Continue the other recorded CI clusters; this does not close the full suite.

The independent factory memory regression is also accepted through the full
initialized runtime and acknowledged shutdown across three starts; see
[the native receipt](../validation/2026-12-03-ci-memory-runtime.md). The unattached
source-slot refusal is preserved; no production provider fallback is introduced.

## Ordered corrections

Provider/history/settings/reload and historical Secret lease fixtures have scoped
acceptance through four actual native cases, Modal/local compilation and strict
lint. Exact target binding and legacy-generation refusal are preserved; see
[the receipt](../validation/2026-12-03-ci-provider-custody-fixtures.md).
The independent L01 captured-policy case still returns HTTP 503 at R208, with
confirmed cleanup. Diagnose its actual I/O stage next; do not extend a deadline,
weaken the captured-policy/original checks or claim full CI completion.

1. Repair the two V176 inbound-upgrade fixtures first. Their old helper drops
   only the receipt table/index and deletes a middle history entry while later
   migrations remain applied. Refinery correctly refuses that history before
   the real backfill is tested. Preserve complete actual thread rows produced
   through the existing adapter; rebuild **only the owned temporary database's**
   schema through the real compiled runner to V175; restore those exact rows
   after checking source/destination column agreement. Require exact full-row
   roundtrip and actual pre-V176 history. Then exercise the unchanged ordinary
   migration runner, genuine invalid-identity/ambiguous-event refusal, corrected
   retry and idempotent replay. Do not ignore missing/divergent migrations,
   reconstruct metadata with a fake encoder or erase an active/foreign database.
2. Diagnose the existing Source/preparation fixture failures against the actual
   required coverage declaration, preserving complete rule/typed-result scope.
   Update genuine historical/current fixtures through their correct constructors;
   do not relax production coverage to make an old synthetic graph pass.
3. Follow the remaining recorded failures in their existing owners: original
   admission/cancellation ACK tests, installed fault boundaries, private outcomes,
   provider/captured-policy tests, catalogue/publication and memory/child paths.
   For each, determine actual product defect versus invalid fixture/ordering or
   transport fault before editing. Keep production and fault-test effects real;
   no skips, fixed sleeps, increased deadlines, fake approved positive subjects,
   swallowed diagnostics or weakened assertions substitute for repair.
4. Compile reviewed corrections once per necessary artifact. Use independent
   Screen/Modal and local checks with frozen admitted inputs, preserving current
   R142 based-original compilation and its R144 source snapshot. Run only the
   affected exact native cases before broader suite validation is justified.
   Record failures as failures, including final notification delivery separately.

After these supporting gates pass, resume subplan 20's complete class profile and
qualified phase binding, then subplan 19's distinct Work/settlement. Full B1,
B2 and B3 remain open. The current Main protection/release gate is unchanged.
