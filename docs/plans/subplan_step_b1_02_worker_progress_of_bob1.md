# B1-02 prerequisite: preserve worker progress during lease recovery

Status: bounded repair accepted on 2026-11-28. The final r6 size-one-pool
ACK/cancellation/rollback case and both native cancellation/restoration cases pass;
full-feature all-target strict lint passes. See the
[actual receipt and limitations](../validation/b1-resume-source-audit.md#accepted-final-scope--2026-11-28).

This is a bounded repair in the existing TurnRunner owner, not another workflow
runner or scheduler. Recipes and the global Monty service retain execution.

1. Trace the actual size-one PostgreSQL / lost-author-COMMIT-ACK acceptance
   failure. Preserve its original receipts; do not increase the pool, admission
   limits or I/O/test deadlines to hide contention.
2. In `TurnRunnerWorker::run_with_admission_capacity`, retain one lease-recovery
   future across completions and keep polling the existing `FuturesUnordered`
   executions until recovery ends. Do not spawn detached work, restart recovery
   on each completed task, drop an executing task or create another driver.
   Drivers must continue their own heartbeat, cancellation and original settlement.
3. Check the empty-active, active-completion, recovery-error and cancellation
   paths. With no active executions only recovery remains; with cancellation,
   the still-polled executions run their existing addressed stop/settlement path.
   Recovery errors retain their existing visible warning and do not replay work.
4. Build the actual `postgres,skills-db` Composition test target and reuse its
   unchanged worker artifact. Run the original atomic submission/evidence ACK-loss,
   cancellation and queue cases through real PostgreSQL and global Monty with
   capacity one. This is the required production-caller regression, not a fake
   gateway or synthetic passing record. Use affected-package strict Clippy.
5. Preserve the independently passing source, cancellation and historical cases
   with their exact source applicability. Update B1's audit with actual results;
   return to the joint Source prerequisite. This repair alone closes neither
   full Q1 nor any Bob plan.

Source diagnosis: the old wake branch awaited `recover_expired_leases` outside
the select that polls active executions. An execution holding the last pool
connection could therefore stop being polled while recovery waited for it.
The r3/r4 PostgreSQL diagnostics are consistent with this source-visible wait
cycle, but do not identify every connection owner. Runtime acceptance remains
required before declaring the reported failure repaired.
