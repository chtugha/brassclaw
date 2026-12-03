# Serve transition and E2E process custody — scoped acceptance

The exact hosted product at `999afc7e5` (run 46701821787) reproduced its real
startup error on Ubuntu in R85: after migration V222, local-yolo authority lacked
its original confirmed home. Complete stderr retained the cause hidden by the
old fixture's first-8192-byte excerpt. PostgreSQL stopped normally. The product
artifact was reused, not rebuilt for diagnosis.

`start_postgres_and_upgrade_input` now consumes the original services through
the existing `into_postgres_with_reborn_home` transition, preserving authority,
mounts, OAuth and remaining runtime inputs. Missing services/policy fail before
database effects. No alternate execution loop, approval or weaker profile is added.

The E2E process helper uses explicit listener arguments, dedicated HOME/cwd and
file-backed complete output. It requires the test's explicit bearer token and
checks the actual authenticated JSON Monty status descriptor. Early child exit
reports the original terminal cause; static HTML 200 is not readiness. Shutdown
requires acknowledged SIGINT (Windows process group: CTRL_BREAK); timeout never
authorizes kill or deleting an unsettled resource. The existing CLI signal owner
handles CTRL_BREAK on Windows and reports listener errors. Mock processes retain
their separate protocol. Failure logs are uploaded by the existing CI workflow.

Pytest now requires an explicit prebuilt product path (CLI argument or environment),
records SHA-256, optionally requires a known digest and detects mutation during
tests. It never runs Cargo or resolves a target by guessed configuration/mtime.
The workflow selects the actual downloaded artifact. Regular package installation
replaces editable CI installation, following the [pip CI guidance](https://pip.pypa.io/en/stable/topics/local-project-installs/).

## Actual evidence

Local evidence is retained under `target/validation/`:

| Run | Actual result and limits |
| --- | --- |
| `b1-serve-transition-build-20261201-r93` | CLI lib/smoke test compilation, normal companion build, affected all-target strict Clippy/fmt pass. No smoke execution claim. |
| `b1-serve-preflight-unit-20261201-r97` | One actual unit covers missing services and missing policy; no PG resources created. |
| `b1-e2e-process-helper-20261201-r100` | Six actual child/file tests pass: full logs/backpressure, terminal cause, unacknowledged stop then original child recovery, unknown PG marker, HTML refusal and missing token before spawn. No PG/component qualification. |
| `b1-e2e-prebuilt-fixture-20261201-r102` | Four actual Pytest invocations prove absent path refusal, wrong expected digest refusal, real product selection and changed-file teardown refusal. Three deliberate errors are expected results, not hidden passing product tests. |
| `b1-serve-product-native-20261201-r99` | Actual native macOS product, fresh own PG, transferred shipped definitions, global Monty, current status API and orderly shutdown pass. Startup 16.168 seconds; no remaining PG marker/process. |
| `b1-pg-linux-native-20261201-r95` | Actual native Linux root product/companion compilation passes in 592.555 seconds. Original post-build probe fails because it requests absent `/api/health` as JSON; product exits 0 and PG cleanup is confirmed. Original failure retained. |
| `b1-serve-product-linux-reuse-20261201-r101` | Same Linux binary/companion, corrected current-API probe, no recompile. Actual PG/Monty/WebUI startup and orderly shutdown pass; startup 26.197 seconds. No remaining marker/process; sync acknowledged before idle sandbox termination. |
| `b1-monty-lock-repair-20261201-r86` | Actual offline resolution followed by stable `--locked` resolution for the standalone control harness. Only missing tempfile/windows-sys references are synchronized; no version change, compilation or native execution claim. |

R93 local CLI SHA-256:
`691a809f22fa14c14292ddcf7ab04da97fe08168dc8d7f5d13958c7145f585ee`.
Its unit artifact SHA-256:
`492497708505dcdaedd439c51f4b3a7163a1f34c239dbea0b081acbea936050d`.

R95 source manifest SHA-256:
`917f6cda8afef8947b712679e81d3b6b27af06a18b4d945e12f1a3f45d4e3ed6`.
Linux product SHA-256:
`e4c5d1a951370374bd9ca79580b039fcfc704bfbd9da210228d381ab2568ca1f`;
companion:
`989db43f3a13e9c079e7d39113005e5369113043519decbee80e1e0c9b85c857`.
R101 binds its changed Python harness/probe hashes separately in `request.json`;
it does not relabel the old image or old failed probe as accepted.

R98's initial macOS probe made the same absent-health-route assumption; R99
corrected the probe without rebuilding the product. R90 exposed a real macOS
`/var` versus `/private/var` ownership comparison bug, fixed by canonical fixture
paths; its owned signal-resistant child was allowed to exit normally, never killed.
R96 exposed missing test-token setup, corrected by pre-spawn validation and an
explicit fixture token. Original failures remain available. Final Screen results,
accepted notifications and ended sockets were checked separately.

## Remaining gates

This is startup/process support, not full B1/Q1, ordinary model/Tool execution,
browser scenario acceptance or Windows native console qualification. Historical
Python v1 route/assertion migration remains explicit B3-11 work in subplan 24;
Windows native package support remains subplan 22 work. Existing Chrono/chrono-tz
maintenance findings and full hosted checks remain open, without ignores or
suppression. Continue subplan 20's actual Catalogue originals/profile, then its
phase binding/lifecycle through subplan 19 and subsequent B1/B2/B3 work.

## Concurrent-instance follow-up — R109/R110

The hosted gateway job `142970399554` at `29d4e1fb9` exposed a second product
using the default embedded PostgreSQL port 5434. The generic browser fixture
unnecessarily required the general product fixture even for a dedicated gateway.
Remove that dependency and make the shared process helper select an available
loopback PostgreSQL port per canonical fixture home. Preserve that selection on
same-home restart; honor valid explicit ports and refuse conflicting changes.
Cleanup forgets the process-local mapping only after actual resource removal.
PostgreSQL cannot inherit the reservation socket, so a later bind race remains
an explicit startup error, never an automatic restart or effect replay.

R109's real double startup then exposed the additional MCP default-port 9090
collision. Both PostgreSQL processes ended normally; complete original logs are
retained at `target/validation/b1-e2e-pg-isolation-20261201-r109/`. The actual MCP
listener already supports port zero and reports its bound endpoint. The helper
now passes `--mcp-port 0`; it does not disable MCP or change product defaults.

R110 (`target/validation/b1-e2e-pg-isolation-20261201-r110/`) runs nine real
helper child/file cases and reuses the unchanged R93 product SHA above, with
normal companion SHA-256
`0c1d0dadb597669894d23a39864752bcb2041fc472ae2144a9dc2e7370685eb8`.
Both native macOS products reach authenticated Monty status concurrently.
Actual postmaster PID files show separate ports (52776/52779); authenticated
MCP status shows both listeners running at separate ports (52867/52869).
The first product restarts on its original PostgreSQL port while the second
remains alive. All owned products exit 0; no PostgreSQL PID marker/process
remains. Total run 32.758 seconds. Source/artifact hashes are checked before
and after; no Cargo or native rebuild occurs. Final notification was received
and the owned Screen ended. This proves test-instance isolation, not historical
browser globals/routes, full model/Tool scenarios or Windows behavior.
