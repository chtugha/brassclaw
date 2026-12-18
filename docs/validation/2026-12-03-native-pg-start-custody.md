# Native test PostgreSQL startup custody

Scoped acceptance of subplan 44's test-instance port/directory repair. Product
startup, Source stability, full CI and the Bob plans are not declared complete.

The shared native fixture retries only ManagedPostgres's definite PortInUse
refusal, which for its fresh dedicated data directory occurs before initdb/start.
Each retry chooses a new ephemeral port. Other errors are visible and never
retried. Pending directory ownership disables automatic deletion before the
first asynchronous start operation and reports its retained path on cancellation
or error. Cleanup transfers only after the actual acknowledged server and pool
have a NativePostgres owner. Its existing orderly-stop/identity checks and
retain-on-failed-stop behavior remain; no forced shutdown is added.

The new held-port regression uses that same helper flow. It holds its own TCP
listener at the first port, then verifies a different actual PG port, the exact
own SQL data_directory, the still-held listener and successful directory cleanup.
The existing failed-stop case still verifies live-file retention, restoration of
its own control binary, orderly recovery and subsequent ordinary cleanup.

R346 passes Reborn/Engine/PG/Skills/Composition all-target Clippy with
postgres,skills-db,test-support, --locked and -D warnings: 29.515 s; log
`e0f6207688af6c83036f7133adc4f85d93d3e42a30b08f42f5edf34dd4ac5e86`.
R347 compiles and verifies collection of original job
`4f26bacc-4e2f-4b10-9d29-338d7d3c652d` in 811.705 s, manifest
`976f097ae90903cadb43d0686eb03981cfed9536e098c0a7fa76225e937a915e`.
The Apple libtest is
`210e7319e3f0540b374516b5f3cbba5ae45c1b30510ae5760c688106a0cf9f21`;
normal worker remains
`1d17b1e4eaf416b3e1a3c8aa115caab99d77129cb09a96ea6967ce4e7aea762e`.
The snapshot includes the updated embedded changelog reference.

R348 selects three genuine native cases, each one passed, zero failed/ignored:

| Actual case | Seconds | Log SHA-256 |
| --- | ---: | --- |
| Occupied first port, new own cluster, preserved listener | 3.116 | `6fa5bfcd8c61b7702448c84b9ef8a0fe22adc9a074b92091d0382d53c670f2c6` |
| Failed orderly stop, retained cluster and actual recovery | 17.646 | `2ed7d368610c393fad5e3f4f3c1f362beea6c5c3d246d1c7de8511ece4c6064c` |
| Original hosted independent manual-token winner | 2.606 | `9b3e76d090bb7163c47315c8a0d24fc922ccdd3966cdcf6e6fb0600f0c4f0ee8` |

Full source/artifact identities are verified before/after. All own PG processes
and postmaster markers are absent; final messages were received and Screens
ended. The L01 startup helper now uses the existing sanitized I/O observer.
R350 passes its full native case in 52.655 s, log
`9f8ead8155bff168e8039ef1d8be951d4925a2944a66ff5555adafe7846d152e`.
R349 instead reproduces the separate Source-seal deadline after acknowledged
authoring, not a PortInUse/startup failure; see the
[Source evidence and reopened gate](2026-12-03-source-original-preparation-seal.md).
The earlier R342 runtime-start deadline remains an independent failed receipt.
No larger deadline, hidden fallback or success substitution is introduced.
