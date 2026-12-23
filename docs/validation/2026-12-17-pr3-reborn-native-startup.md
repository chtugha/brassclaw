# Reborn native PostgreSQL test startup

The original e7336c706 CI job failed while starting the dedicated PostgreSQL
fixture, before the resource governor CAS assertions. Two other cases passed.
The wrapper reported only `pg_ctl: could not start server`; its server log was
not captured. The underlying cause remains unknown.

Original failure: [Tests (Reborn), job 154079598175](https://github.com/chtugha/brassclaw/actions/runs/49986330120/job/154079598175).
The original result and compressed log remain retained; the failed job was not
retried or relabeled as passing. Raw log SHA-256:
`805826a3a1d925183a75a919c7ee4ae9214ea5516386d53d2799dd2a5a90f1f1`.

The existing CI serial-harness rule now includes `brassclaw_reborn`. Every case
remains selected, with unchanged production limits and assertions. The CAS case
still creates two competing SQL writers and synchronizes them with its barrier.
This changes scheduling between fixtures, not concurrency within that case.

On unsuccessful PostgreSQL startup the shared integration fixture includes the
server startup log (or its read error) and retains its dedicated directory.
Unknown start acknowledgement, including absent PID files, does not establish
process termination. This change adds no retry or forced shutdown.

Validation used exact source based on local commit
`2561836ce36988b4ec9b47d010468c1ef95bc0a1` plus these two changes:

- R1593: macOS strict Clippy for Reborn, all targets and features; 11 actual
  artifacts, including both integration consumers of the shared fixture.
  Workspace format check passed.
- R1594: Linux rebuilt the actual `resource_governor_pg` executable and ran all
  three cases under the serial harness against dedicated native PostgreSQL:
  CAS concurrency/deleted rows, version exhaustion, and failed-stop resource
  preservation. Result: 3 passed, 0 failed, 0 ignored. Reborn strict Clippy for
  all targets and features passed with no compiler warnings or errors.
- The Linux executable and split debug information were retained and verified.
  Executable SHA-256:
  `b6460a2c2225b42a8e08f2790c4add17f53371b11f771ed7dca4998b19ecc2bf`.
  Fixture processes ended before successful temporary-resource cleanup. Both
  final Screen notifications were received and both sessions ended.

Local receipts are under `brassclaw-target/validation/` in
`pr3-reborn-native-startup-native-r1593/accepted.json` and
`pr3-reborn-native-startup-linux-r1594/accepted.json`. This qualifies the changed
test configuration; it does not establish the old startup failure's cause or a
passing result for the complete GitHub matrix.
