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
