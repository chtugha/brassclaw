# B1 native Pure terminal-failure custody and child release

Status: bounded native failure/cancellation slice accepted at R290; prerequisite of subplan 27's actual native
failure acceptance. Existing retained executor and global lifecycle owners only.

1. R246 proves lost native answer ACK recovery and V207-to-current original
   upgrade/native terminals. The compute-failure original is retained, but its
   independent follow-up times out. The actual original receipt has the same
   live root, an exact failed child and `Vm(ResourceLimit)`, with an explicitly
   failed task account and absent compute value. `check_received` incorrectly
   requires a healthy account even for that authenticated technical failure;
   it leaves the receipt unresolved and skips child cleanup. R250 cancellation
   has a similar stalled follow-up; do not assume it has the same cause.
2. Authenticate known task-local terminal failures separately from healthy
   execution. Preserve exact actor command, root, child, receipt and task-account
   identity. A failed account is never zero consumption or successful candidate
   data. Only the exact acknowledged child release may follow such a failure;
   never Start/Resume or replay. Unknown transport outcomes, missing/contradictory
   accounts, wrong roots and protected-root events remain fenced.
3. Keep actual terminal originals, receipt chain and failure classification.
   Require exact cleanup acknowledgement without inventing parent continuation,
   effect settlement, approval or metadata completion. Trace cancellation and
   root/task cleanup through the existing service and diagnose any remaining
   follow-up failure using actual native/DB evidence.
4. Strengthen existing real compute/cancellation cases with original receipt and
   independent-task/root assertions where supported. Run affected strict lint
   and one immutable test build in parallel, then real compute, cancellation,
   MemoryError, worker-death and healthy case acceptance with owned PG cleanup.
   Do not extend budgets/watchdogs or manufacture errors, receipts or completion.
5. Record exact scope and unresolved findings, resume subplans 36/35/33/31/27,
   then remaining B1 -> B2 -> B3 work. Native journal transaction custody and the
   separately diagnosed large joint authoring deadline remain open until their
   connected repairs and actual acceptance; no general Q1 or Bob completion.

## First native result and connected root classification

R252 strict actual-feature/all-targets lint passes. R253 compilation succeeds;
its first local collection is refused by the disk gate. R256 removes only two
audited superseded incremental sessions, preserving their newer successors;
R257 verifies collection of that same completed job without rebuilding.
R255 passes actual MemoryError, worker death and healthy return/exception/result
contract cases with acknowledged orderly native PG cleanup.

R254's first original now retains the exact terminal ResourceLimit and child
release, with no pending/received receipt or cleanup error. Its independent Work
still remains Ready. The read-only owned-PG observation is retained at
`/private/tmp/brassclaw-ci-terminal-recovery-live-r258.json`. The remaining native
path converts every Recipe error to `recipe_execution_failed`, even when the
same worker reports the actual task compute failure or the actual task fence is
set. Global VM interruption then replaces this different exception and retains
it as a withheld answer; private settlement correctly refuses that unresolved
custody, and the runner stops admission.

Preserve the actual known native interruption classification through the
existing Recipe port. Cancellation must come from the real task fence; compute
or accounting failure must come from the exact worker/task account, never Python
exception prose or candidate data. Keep the original retained error/evidence and
all real withheld-result refusal paths. Do not waive terminal/withheld checks or
claim completion. Add immediate actual native-failure terminal assertions before
the distinct follow-up, so this boundary cannot hide behind its 600-second wait.

R254 continues on its immutable R253 executable without interruption. The next
source correction intentionally invalidates its final whole-checkout comparison;
it is retained as diagnostic failure evidence only, not acceptance of the changed
source. The selected native cases have no runtime reads of the changed Rust file.

R254 ended with the expected failed follow-up and changed-source diagnostic;
its owned PG/processes are clean. R259 strict lint and R260's immutable build/
verified collection pass. R263 now passes actual compute failure, failed native
terminal, exact child release and a distinct successful task on the same root.
R264 cancellation instead fails immediately at the missing native terminal,
without a ten-minute follow-up wait; its cleanup also succeeds. The existing
task host retains the actual late kernel outcome after fencing, without an
invocation-bound journal acknowledgement path. Subplan 39 owns this connected
handoff and the adjacent raw native-journal transaction custody. Cancellation
and this subplan remain open until that real acceptance passes.

R290 now passes actual cancellation, exact native terminal/journal ACK and a
distinct successful same-root task after subplan 39. Combined with unchanged
R255/R263/R278 acceptance this closes the bounded native failure/custody matrix;
see docs/validation/2026-12-03-native-pure-failure-custody.md. Resume subplan 38;
full CI, complete approval and Bob plans are not closed by this slice.
