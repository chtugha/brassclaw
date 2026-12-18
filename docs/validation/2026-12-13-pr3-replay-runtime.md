# PR 3: reuse the installed PostgreSQL runtime ABI in Replay

The published-head Replay job failed before tests when `apt-get update` queried
an unrelated Microsoft package feed and received HTTP 403. The Replay workflow
now uses the same installed-package check as the other native PostgreSQL gates:
reuse installed `libxml2`, otherwise run the existing update/install command.
Package signature checks, test selection, snapshot acceptance and the original
25-minute job deadline remain unchanged.

The private qualification commit
`7c02a60121cb4dceb5aee27bf369fb0a0bfaba73` changes only
`.github/workflows/replay-gate.yml` from published parent
`36c5ab918768750a5572f5942490e4f6366c7377`. Duplicate-free YAML mappings and the
complete diff were checked before the explicit normal push to
`codex/pr3-replay-runtime-abi`.

[Run 49313007232](https://github.com/chtugha/brassclaw/actions/runs/49313007232),
job 151735349165, passes the actual Replay workflow: default optimized test
compilation, 14 tests passed, zero skipped (23.301 seconds), no snapshots to
review, trace coverage reporting and rejection of committed `.snap.new` files.
This is the workflow's existing replay scope, not full product or v3 acceptance.
The job reports event-kind coverage of 6/26; no broader coverage is claimed.

The Screen command exited zero, its final notification was accepted and actually
received, and its session ended in the recorded socket directory. The run receipt
is retained under `target/validation/pr3-replay-runtime-linux-r1059/`.
