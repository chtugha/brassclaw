# Snapshot corruption reader fixture

The original Run address guard now rejects replacing the snapshot runs with an
anonymous `{}` at the write boundary. The reader fixture first verifies that
refusal (SQLSTATE 23514) leaves the original Run intact, then corrupts the Run
shape while retaining its exact Run ID. Both snapshot readers must reject that
malformed retained shape. No trigger or constraint is disabled.

Linux diagnostic run [49270197346](https://github.com/chtugha/brassclaw/actions/runs/49270197346)
compiled the actual runtime integration target with default profiles and ran
`turn_snapshot_tree::corrupted_run_snapshot_is_reported_instead_of_omitted`:
1 passed, 0 failed, 0 ignored, 3.94 seconds. The source and executable hashes
were unchanged; no test process, process group or temporary PostgreSQL instance
remained. The separate trigger case failed, so the two-case packet is red.

Evidence: artifact 16742579961, archive SHA-256
`b033aa936f40c91cb70fa37d8ce61912839b603ab8e47b2007653362a2a67c40`,
snapshot log SHA-256
`7ee4630ced0c4960b50c176c9a50fd1e03a45d1250a79b5ff8bb3149cf31ce40`.
