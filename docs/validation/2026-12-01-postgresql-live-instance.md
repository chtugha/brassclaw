# PostgreSQL live-instance identity — scoped acceptance

2026-12-01, existing embedded-PostgreSQL lifecycle owner, B1 supporting
[subplan 22](../plans/subplan_step22_of_bob1.md). Compiled pins remain 16.4.0.

## Source boundary

A permanent native lock serializes lifecycle changes for the canonical data
directory. The startup owner retains it through bootstrap/readiness and error
cleanup; Drop can reuse that held lock during cancellation instead of waiting
on itself. Concurrent initial starts create one ready owner, with subsequent
handles verified and nonowning. Unknown cleanup results preserve resources and
report recovery, without an implicit second Drop shutdown attempt.

Existing nonempty data must have the supported major-version marker. The wrapper
never guesses that a PID file is stale and unlinks it; PostgreSQL retains its
native lock rules. Live reuse binds positive native PID, exact executable path,
canonical data directory, lock-file PID/start/port fields and a real SQL query
returning the endpoint's data, numeric version and own lock-file contents.
An old/different binary requires its original owner to drain and stop normally.
The retained native instance is rechecked before explicit and Drop stops.

Linux uses `/proc/<pid>/exe`; macOS uses the native `proc_pidpath`; Windows uses
query-only process handles with RAII closure and native UTF-16 paths. Only local
macOS execution is claimed here. Permissions/unknown liveness refuse reuse.
The query driver runs inline under the existing startup health window; cancelled
verification leaves no detached task. Neither new resource caps nor another
runtime, approval path, workflow Tool or service is introduced.

The SQL start timestamp is deliberately not equated with the lock-file start
field: PostgreSQL assigns `PgStartTime` later than `MyStartTime`. The exact
server-side lock file avoids an invented timestamp tolerance. See PostgreSQL's
[postmaster source](https://raw.githubusercontent.com/postgres/postgres/REL_16_4/src/backend/postmaster/postmaster.c)
and [lock-file writer](https://raw.githubusercontent.com/postgres/postgres/REL_16_4/src/backend/utils/init/miscinit.c).

## Actual local acceptance

Evidence roots below are under `target/validation/`. Their frozen source and
actual artifact hashes define scope; later prose-only guide edits are not claimed
as compiled inputs.

- `b1-pg-build-custody-20261201-r68`: actual integration-feature test compilation
  and strict all-target Clippy for embedded PG and authorization, plus formatting,
  all pass. R67 had already passed before the additional connected startup-lock
  lifetime and real concurrent-start/changed-stop regressions.
- `b1-pg-installation-pure-20261201-r69`: seventeen actual filesystem/cache/config/
  native-process/parser cases pass. The two PG-starting library cases are selected
  separately, not silently ignored. Probe tests use this actual test process;
  archive and no-replace checks use the real filesystem.
- `b1-pg-native-custody-20261201-r70`: nineteen real PostgreSQL cases pass,
  zero ignored: two exact library lifecycle cases, all nine integration cases
  and all eight lease-consumer tests. The new two-server case refuses another
  installation root, another port on live data, a foreign port occupant and SQL
  endpoint B substituted for native instance A. Both original servers remain
  queryable. Concurrent initial starts yield exactly one owner; changing the
  retained start identity refuses even its stop. Metadata is restored before
  assertions and orderly cleanup. Shutdown failure/retry, bootstrap failure,
  real pgvector execution, existing data/auth configuration and stale PID handling
  retain their actual acceptance cases.

Native acceptance strips external DB URL overrides and uses only its own
temporary loopback clusters. Its runner verifies no PID files or matching owned
processes remain before deleting successful resources. No forced stop/watchdog.
The four logs are distinct, including the two separate library invocations.

R70 integration log SHA-256:
`eaf8d7a442395241823fc2bbe30cc791013c6a4fb48fa4720498ffdfd9f04dec`.
R70 lease log SHA-256:
`a564d5f424aa5c1c16279c3440a894f18732d5edf0733fc1e8d7d4fff9d42780`.
Screen `b1-pg-live-identity-native-20261201-r70` ended with zero exit code;
its final notification was accepted and received and session end was confirmed
in `/private/tmp/screen-sockets-501`. State root:
`/var/folders/x5/7_xq13_x5y5cdj1b_plpjt9c0000gn/T/screen-build-b1-pg-live-identity-native-20261201-r70-n079nt28`.

## Complementary Modal build of the preceding cache slice

Job `d1d7d537-a411-4f0f-942a-b0040a26bf9e`, app
`ap-fNsDnDS3Det2rOFitBiW49`, image `im-qm70mVr4NTtFZgxk748qWZ`, environment
`brassclaw`: build and verified local collection pass for the prior immutable
cache stand, independently of the later lifecycle edits. Rust 1.98.1,
Apple ARM target, actual full default-feature CLI plus normal Monty companion
and embedded pgvector archive. Remote compilation duration: 323.514 seconds.
CLI SHA-256: `88ecce5742fae766656c6daccdb42765f04d4a3a7086c83b67a71c154de12231`.
Manifest: `bad77c6c67ce80c6f2fcc8476fbee782e6cf40f5005c3ebcae3a82bdd0920e00`.
Evidence: canonical target `modal-build/jobs/<job-id>/` with original request,
source manifest, build log, result and collected artifacts. Initial observation
arrived before the worker created its job directory; later observations confirmed
the actual Cargo process and progress. This was not hidden as a successful probe.
Screen R66 completion, accepted notification, actual receipt and ended session
were checked separately. R65 failed local command preflight before paid work;
the corrected R66 explicitly selects the real `brassclaw-reborn` binary.

## Remaining work

This establishes local lifecycle/cache behavior, not Linux/Windows process API
execution, genuine 16.4-to-successor data handover, all-target package uptake,
macOS 14 successor packaging or the missing Windows extension build. Those remain
in subplan 22 before the existing complete Catalogue-Q1 work resumes. No complete
class Q1, authored approval, final CI gate or Bob completion is claimed.
