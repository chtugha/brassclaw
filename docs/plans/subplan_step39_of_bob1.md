# B1 cancellation: original late Tool-result acknowledgement

Status: bounded native cancellation/journal slice accepted at R290; connected prerequisite of subplan 37.
Existing Monty task host, native answer journal and supervisor owners only.

1. R259 strict lint and R260's actual immutable Apple test build pass. R263
   proves real compute failure, native failed terminal, exact child release and
   an independent successful task on the same live root. R264 cancellation
   instead fails immediately because its native terminal is absent; the own
   PostgreSQL/process cleanup succeeds. This remains a failed acceptance case.
2. The actual host's finish_call correctly retains an already obtained kernel
   RuntimeCapabilityOutcome after fencing, including an outcome classified Failed.
   invoke_retained_tool currently loses the original invocation/capability identity
   in this receipt. The dispatcher sees cancellation and journals its generic
   error, while Factory correctly refuses the still-withheld actual result.
   Preserve the real receipt and add an exact, private native identity binding.
3. Add targeted acknowledgement in that same host: select exactly one actual
   invocation/capability/call receipt, retain immutable payload across await and
   cancellation, and remove only that receipt after the existing native journal
   owner acknowledges its real original answer. Failed/lost acknowledgement keeps
   custody for the same retry of evidence persistence. Never dispatch or resume.
   Other withheld result kinds and conflicting/unknown originals remain refused.
   In particular, the coarse ordinary error projection is not a qualified late
   handoff for Auth/approval/resource gates, process handles or unknown outcomes.
   Those keep the original receipt until their existing domain owner supplies
   its complete qualified handoff; do not relabel them as acknowledged failures.
4. Reuse one existing runtime-outcome classification for ordinary dispatch and
   late acknowledgement. Preserve authenticated raw case/native evidence, exact
   journal identity, captured data limits and stack-safe JSON cloning/cleanup.
   The cancelled Recipe receives no successful answer. Connect the existing
   NativeToolAnswers reconciler; do not create a new queue, task, VM or grant.
5. Repair the adjacent raw pooled transactions in native intent/answer writes:
   use existing TransactionClient custody and recycle only after acknowledged
   COMMIT. Preserve exact immutable answer comparison, claim checks and no-replay
   guards; unknown results must resolve against their original records.
6. Review actual callers, sealed identities, concurrency/drop/ACK boundaries and
   all feature configurations. Run affected strict lint and one immutable build
   in parallel, then real cancellation and lost native intent/answer ACK cases.
   Add assertions proving actual journal transfer and absence of false success;
   retain applicable R263/R255 evidence unless relevant changes invalidate it.
   Use genuine native worker/owned PG and confirm orderly cleanup. Update receipts
   without claiming full Q1/Bob completion, then resume subplan 38 and B1 -> B2 -> B3.

R267 lint passes for Reborn/Engine/PG/Skills/Composition, with actual features
and all targets. R268 is deliberately stopped during source preparation after
the additional unsupported-outcome boundary review, not accepted as a compiler
result. Its provider App ap-LaPm06QafBMQ7KCUAn4o3j is confirmed stopped with zero
tasks; the original local job 0fba2799-5af4-4af6-9293-84d478c632c7 remains marked
unresolved and must not be replayed or presented as a completed build. The
correction receives a distinct source manifest and new build request.

R269 strict lint also passes after the late unknown/gate/process-outcome refusal
was added. Its received final notification and ended Screen are confirmed.
Subplan 40 now resolves R268's controller custody using actual provider stop,
zero containers and the retained original request, without asserting a compiler
outcome. R270 remains a correctly rejected admission, not a failed compilation.

R274 compiles and verifies collection of job e694ae77-a08a-45d2-a081-cc7601ea6848
in 1093.595 s, source manifest f10b9e14840b8ae4760d10180d103e852d94b3dfc41e984f4320b8cd60c6bf23.
R278 passes both real lost NEW-intent and native answer ACK cases with clean own
PG/process shutdown (35.451 s / 37.835 s). R277's unknown-outcome refusal passes,
but its deep-value unit exposes a missing complete encoded-byte check before
clone_json: that helper accounts decoded strings, not punctuation/number bytes.
The failing assertion also exposes recursive Drop of the unit's naked fixture
Value during unwinding. Count full bytes after bounded borrowed depth/node
validation and before cloning; keep fixture cleanup iterative and re-throw the
original assertion failure instead of hiding it with stack overflow.

R277 cancellation is diagnostic failure, not acceptance. Its actual own PG lock
graph shows the probe behind other native failure/journal waiters, with the held
gate as an indirect ancestor. Requiring pg_blocking_pids(probe) to contain the
gate directly can never finish in that queue order. The exact own read-only
probe statement was cancelled with pg_cancel_backend after verifying its PID,
query and fixture server; the test unwinds and stops its own server orderly.
No product operation or PostgreSQL server was forcibly terminated. The failed
172.752 s case, empty remaining-process/postmaster lists and original logs remain
failed. The test now follows actual blocking ancestry using a cycle-safe recursive
UNION, then cancels its own probe future through its existing intended path.
R280 proves that exact test SQL against PostgreSQL 16.4 with three actual queued
sessions: direct blocker false, transitive blocker true, all transactions finish
normally and own server/process/resource cleanup succeeds. This SQL proof does
not replace corrected native cancellation acceptance.

R281 strict lint and R282 immutable compilation pass. R283 confirms both the
late unknown-outcome refusal and the full encoded-byte/deep-value limits, but
actual cancellation still lacks a native terminal (38.693 s; own PG shutdown
complete). Preserve that failure. Add filtered, read-only observations from the
existing Factory and Driver only on the failed assertion, to distinguish retained
native evidence, withheld answers and durable settlement before changing behavior.
Remove unused clean/acknowledged trait defaults: both real case owners already
implement the complete evidence custody methods. No fallback acknowledgement.

R284 strict lint and R285 compilation/verified collection pass (792.263 s;
manifest ad8eb76918fca264cd63611076dac5c646d5cd4a33687bbe98e3c3c73cc31804).
R286 remains failed (38.730 s, clean own PG/process shutdown). Its actual witness
shows ProducerDelivery interrupted, admission still started, no service receipt,
no Factory settlement started and the real host result still retained. The
actual Worker drops the producer when its heartbeat reports cancellation, then
awaits stop_attempt. The fixture must not confuse the first interrupted delivery
with that later acknowledgement. Await the existing Driver acknowledgement
passively, require actual failed native SQL terminal plus completed ACK, retain
the original failed outcome/no-observation assertions and same-root follow-up.
No test call polls settlement or supplies an ACK, and no budget is enlarged.

R287 strict lint and R288 immutable compilation/verified collection pass. R290
passes the actual cancellation and independent same-root follow-up in 40.015 s,
with exact native terminal, completed Driver ACK, journal identity transfer and
no false candidate observation/settlement/delivery. Own PG/processes are clean;
finals received and Screens ended. See docs/validation/2026-12-03-native-pure-failure-custody.md.
Subplan 38 and full CI/Bob/approval work remain open.
