# PR3: private terminal waits use the native driver watchdog

Published head `dc02f787b9d3acc529d16c0ca0d600db2b90f503` fails two complete
Composition cases in partition 4 of
[run 49411831380](https://github.com/chtugha/brassclaw/actions/runs/49411831380).
The authored-Catalogue case applies the public ten-second message-poll timeout
to a private failed Prefix build. The private fallback case applies a
30-second terminal waiter even though its other real native drivers already
allow 60 seconds. Both fail with `Elapsed`, before observing the actual terminal.
The fallback is already claimed and heartbeating when its waiter expires;
subsequent pool-closed errors follow fixture teardown, not proof of an earlier
database or VM failure.

Only those two outer test waiters change to the existing native driver's
60-second watchdog. Public message polling, product executing-time limits,
kernel/Tool/resource deadlines, the L01 two-second authoring budget, selectors
and all semantic assertions remain unchanged. A timeout still fails the test;
it is never accepted as a failed-build acknowledgement.

[Run 49425661553](https://github.com/chtugha/brassclaw/actions/runs/49425661553)
qualifies private head `46ff95f3d498841babe317dcf60b0fe39707705c`, based on
`07eb2a76b955b3915301bdff3b5b073fca880b39`. It uses the actual CI Composition
features `test-support,libsql,skills-db` plus defaults, the ordinary test profile
with `opt-level=1`, debug/overflow checks, PostgreSQL and the real native worker.
All four exact cases pass, zero failures or ignores:

- Complete authored-Catalogue activation/failed-build/invalidation workflow:
  28.114 seconds.
- Complete original capture/race/reconstruction/fallback workflow: 69.044
  seconds across its multiple operations; the individual terminal waiters
  retain their 60-second watchdogs.
- Accepted-finish cancellation with unchanged effects and same live VM:
  44.095 seconds.
- Accepted-finish orderly shutdown joining the original VM: 30.070 seconds.

Strict Composition lib/test Clippy, Monty-host all-target Clippy and 33 actual
architecture tests pass. Each case's owned process group, temporary PostgreSQL
processes and postmaster files are absent afterwards. Final source and actual
program identities remain unchanged. The Composition program SHA-256 is
`b1a92a4ff9cc031c09fb0961d92db37d784c2e462d7604611b5ad84df8ec1f02`;
the worker is
`ba6dd4a7fbc7a6e5510202ee49a3584b52c32c6fb4dee04977299a84c1b6dbe0`.
Actual programs/logs remain in
[artifact 16829450806](https://github.com/chtugha/brassclaw/actions/runs/49425661553/artifacts/16829450806).

Native formatting and diff checks pass. The Screen exits 0; its final
notification is accepted and received, and its session ends in the recorded
socket directory. This is scoped Linux qualification on the combined source
graph, not a native Apple runtime pass or a complete green PR matrix. The
published failures retain their historical result.

## Lost-acknowledgement delivery uses the same native bound

The final partition 7 of the same complete published-head matrix also fails
`private_delivery_lost_commit_ack_does_not_reexecute_source_compiler`. Its
preparation-policy response deadline expires while waiting for the real driver
to reach its retained private-settlement pause. The acknowledgement-cut proxy
has not yet been armed, so that failure establishes neither an unreconciled
cut COMMIT nor a second compiler execution.

Only the two whole-driver stage waiters in that case now use the existing
60-second native-driver watchdog. The preparation policy itself, child-process
readback deadline, transport cut, original row/count/checksum assertions and
all product/kernel/authoring deadlines remain unchanged.

[Run 49432228491](https://github.com/chtugha/brassclaw/actions/runs/49432228491)
qualifies private head `f1f085ae90554094abc7b327a99d4663eab7d7ed`, based on
`5dedf0752bcdbb2c485d88bedac7a581e861c222`, with the same actual public CI
features and ordinary test profile described above. All three complete real
PostgreSQL cases pass, zero failures or ignores:

- Lost-COMMIT-acknowledgement delivery and original compiler readback:
  58.054 seconds.
- Original delivery readback across a cold child process and restart:
  70.667 seconds across its multiple operations.
- Review-confirmation COMMIT loss with one connection and original delivery:
  28.025 seconds.

Strict Composition lib/test Clippy, Monty-host all-target Clippy and 33 actual
architecture tests pass. Each owned process group, temporary PostgreSQL process
and postmaster file is absent afterwards. Source and program identities remain
unchanged. The changed test source SHA-256 is
`acab575ada9e76ebbabf6e61c9f0c39aac9067a92202e93fb3b9426c4c7d83de`;
the actual Composition program is
`b562f6c6f63274ec9ffe88e849bf91074e9fad946545925059e4ad2a773b3b2a`.
The worker retains the preceding qualification's exact bytes.
[Artifact 16832056723](https://github.com/chtugha/brassclaw/actions/runs/49432228491/artifacts/16832056723)
retains the actual programs and case logs; the scoped local receipt is
`target/validation/pr3-private-delivery-watchdog-linux-r1172/verified-remote-result.json`.
Native formatting passes. The Screen exits zero without signal/helper error;
its final notification is accepted and actually received, and its session ends
in its recorded socket directory. This is Linux caller acceptance, not a native
Apple runtime pass or a complete green combined-head PR matrix.
