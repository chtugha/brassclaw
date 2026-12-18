# B1 large-original runtime closure

Status: investigation in progress after subplan 38's durable Source preparation
matrix. Existing global owner, task execution and native preparation owners only.

1. Retain R293's failure and R298's passing diagnostic independently. R302 now
   reproduces the later HTTP 503 with the actual response: acknowledged
   preparation is unavailable because the global runtime is closed. Desired,
   effective and ownership revisions all equal 3; the reduced limits are applied.
   The unchanged large single and joint authoring operations already succeeded.
   Two Recipe contexts and two host calls remain. These facts alone do not
   distinguish owner-connection loss, executor starvation or native VM failure.
2. Before changing production semantics, join the actual failed runtime and
   retain its existing closed service/ownership-exit facts. Keep original
   requests, attempts, effects and failed receipts. No forced process stop,
   synthetic ACK, larger timeout, altered body limit or permissive fallback.
3. Trace the identified failure to the concrete owner and all affected callers.
   If synchronous large-graph construction starves the executor, move that work
   through the existing bounded preparation/resource mechanism with correct
   cancellation custody; do not introduce an unbounded detached CPU queue or
   change snapshot/qualification meaning. If native service failure is instead
   demonstrated, repair its actual task/root boundary and ordinary settlement.
   Preserve fail-closed ownership and current Tool policy.
4. Require the actual unchanged L01 original-policy/HTTP path plus the relevant
   native interruption/owner-isolation regression. Reuse already accepted Source
   preparation, restart, legacy and cancellation evidence where unaffected.
   Compile and lint the reviewed connected fix once sufficiently; keep failed
   and diagnostic-only results distinct from acceptance.
5. Update subplans 38/27 and scoped receipts, then resume the remaining CI
   clusters and B1 profile/phase work. Complete B1, B2 and B3 remain open.

R300 compilation and collection are verified; R299 strict lint passes. Corrected
R301 proves actual restart completion with exactly one answered Source inspector,
no other Tool invocation and no Pure approval. R303 proves actual large negative
Source diagnostics, original-policy persistence/restoration and SQL refusal
boundaries. Both have zero ignored cases and clean owned PostgreSQL processes.
R302 remains failed, not reclassified by either success.

## Identified native cause and connected correction

R306 joins the actual service: ownership_failure is null; the service fails
Transport after Vm(InvalidHostArguments), with one original task retained and
no shutdown acknowledgement. The global owner queries remained healthy. The
reduced revision was acknowledged before a still-running large task exported
its next host arguments. R313 additionally exposes an earlier concurrent
authoring deadline refusal; it remains a separate failed diagnostic.

Extend the existing iterative value converter to distinguish configured
depth/node/byte exhaustion from malformed graphs and allocation failures.
Only a data port authenticated against its actual VM scope and task token may
receive task_value_limit locally, before creating any external future or
dispatching an effect. Cancellation/account failure takes precedence. Enter,
finish, coordinator and malformed/token contracts remain fatal and unchanged.
Current live bounds still apply; do not capture old limits or enlarge them.

Require real contained-worker/file cases for all three outgoing limits, zero
rejected-port calls, honest failed settlement and subsequent actual file work on
the same Root/PID. Preserve strict foreign-token, malformed-data and control-call
regressions, existing completed-answer custody and queued-input rechecks. Then
rerun actual L01 with the newly paired worker and independently reassess R313.

The native Root boundary correction is accepted in the
[scoped receipt](../validation/2026-12-03-root-outgoing-value-limits.md): R314's
32 tests, R317 strict lint, R315 paired compilation/collection, R320 actual L01
and R321 Source/restart/cancellation all pass. R314's disk-gate lint refusal is
retained independently. R319 reproduces the earlier joint HTTP 503; R322/R323's
passing read-only diagnoses do not close it. Continue that separate original
authoring/preparation boundary before closing the supporting Source package.
