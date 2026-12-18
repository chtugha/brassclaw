# B1 native test PostgreSQL port and startup-directory custody

Status: port/directory slice accepted through R346/R347 and all three R348
native cases; see [the exact receipt](../validation/2026-12-03-native-pg-start-custody.md).
R349 reopens Source stability at its actual seal stage; subplan 45 now accepts
that correction through R354/R355, all five R356 cases and simultaneous R357/R358. R342's independent startup deadline remains an unresolved receipt.
Existing
Composition test-instance owner only; this introduces no product fallback.

1. The hosted manual-edit case failed with actual PortInUse after reserving and
   releasing a TCP port. `ManagedPostgres::start` can detect that conflict only
   after package/lifecycle checks. Its typed PortInUse originates in reusable()
   before initdb/start for this fresh dedicated cluster. Retry only that definite
   refusal, with a newly selected ephemeral port and finite fixture attempts.
   Never retry arbitrary startup errors or an unknown native start.
2. Keep the temporary directory protected from automatic deletion throughout
   unacknowledged startup, including cancellation while pg_ctl is in flight.
   A small pending-directory owner reports its retained path on drop. Transfer
   cleanup ownership only after the actual ManagedPostgres and pool are safely
   held by NativePostgres. Existing orderly shutdown/identity checks remain;
   unacknowledged shutdown retains resources and never force-stops a process.
3. Add a genuine occupied-first-port case in the existing runtime test module.
   Hold the fixture's own TCP listener throughout startup, exercise the actual
   typed refusal and verify a different port, actual own SQL/data-directory
   identity, the still-held listener and orderly directory cleanup. Do not copy
   the start flow into a test or put another test in every integration include.
4. Observe the actual Runtime construction through the existing sanitized
   submission-I/O observer in the L01 fixture. R342's generic original-observation
   deadline precedes Source. Preserve it; any recurrence must name its real
   original bounded phase before choosing a production repair. No wider timeout,
   startup retry, synthetic evidence or guard suppression.
5. Review actual callers/feature gates, then one joint strict/Modal compile.
   Include the already prepared changelog in that snapshot because it is an
   immutable packaged Prefix reference. Exercise the new native port regression,
   the original hosted manual winner and the affected actual startup/L01 case.
   Keep Source/custody acceptance scoped to its exact recorded original inputs.
   Then commit the reviewed checkpoints and continue subplan 32/27 and B1.
