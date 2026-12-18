# PR #3: current gateway restart preserves Extension activation intent

The PostgreSQL activation correction was previously accepted through the actual
store, lifecycle restoration and publication owners (R855), but its receipt did
not establish a whole-gateway restart. R873 now builds the current standalone
CLI including that production correction; R874 exercises its protected HTTP
callers across an actual process and dedicated PostgreSQL restart.

The case installs the canonical Gmail and Google Calendar packages on its own
managed instance. Both initially remain inactive. It activates Gmail through the
actual route and requires the authoritative list to report it active. It then
acknowledges exit code zero from the original gateway and starts a different
process on the same owned HOME, database and listener. Gmail must still report
active, while never-enabled Calendar retains its original Installed/inactive
intent. Both packages retain their exact package references, versions and
capability metadata. No direct database mutation or replacement lifecycle service
supplies the result. This checks durable HTTP activation readback; actual runtime
publication is separately qualified by R855. It does not execute Gmail, contact
Google, mint credentials, grant Tool policy or establish uninstall cleanup.

R874 selected exactly
`test_current_gateway_restart_preserves_extension_activation_intent`:
**1 passed, zero failures or skips, 66.08 seconds**, under the unchanged CI
120-second case limit. Test log SHA-256:
`82beffeac09231154f487c62653bb53a72a26d17d044ad682cc8d1bb54535722`.

R873 Modal job `b713a9c4-e83b-447f-801d-ddd8b94ffe8b` retained reviewed head
`21ef0def7068f02419deb86912047257c30ccd06` plus the original test candidate.
Manifest SHA-256:
`dc483a158fa913db70ab906082b4e2fd59fd454e162d9513ee5327edebf245d0`.
The verified fresh program is 450751424 bytes, SHA-256
`fd08a6c5275a517c1f4518aecfce25a8270818d4dbf3698816bbb33d0f01f84a`;
its collected native worker is 70112560 bytes, SHA-256
`3f49b5d53584ef4ef88f3d0363f8b42aa0e7ad72e320a5164c8e1c6c7a4c33e6`.
The existing prepared Apple image, eight reserved cores and 32768 MiB limits were
retained. This is a fresh current product, not an earlier binary substituted for
the changed PostgreSQL reader.

Before execution, source review corrected the noncompiled Python candidate:
the HTTP projection reads persisted activation intent, so never-enabled Calendar
remains Installed, distinct from its internal restoration lifecycle state. The
captured candidate (`11730791a47dc2decf1093cfc5e1461a44e9f1fe6a5cc230096367683ac4cc1d`)
is retained; the reviewed executed test has SHA-256
`c1cf187e78ba8aff5f8c96f58920ca09a75cf54797ab6310db757b641f701111`.
No known-wrong assertion was executed, and no compiled Rust, asset, lock or guide
input changed. The single explicit test-only difference is recorded separately
from the exact captured compiler inputs; all identities matched again afterwards.

Actual runner, test bytes and acceptance are under
`target/validation/pr3-current-activation-product-r874`. No invocation-group
process or postmaster remained after orderly fixture shutdown. Both build and
native-test final notifications were accepted and received, and their Screen
sockets ended.
