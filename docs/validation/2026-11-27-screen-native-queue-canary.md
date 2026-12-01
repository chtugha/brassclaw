# Native queue canary in the active Desktop chat — 2026-11-27

Result: queue acceptance succeeded; delivery during the active turn was not
observed within 126 seconds. The conditional Screen migration was not performed.

## Real test

CLI: `codex-cli 0.160.0`. Current chat:
`01a21c63-4845-76e1-8957-155519909cf9` (confirmed against `CODEX_THREAD_ID`).

At 09:48:13 UTC (10:48:13 Europe/Berlin), executed:

```sh
codex queue --thread 01a21c63-4845-76e1-8957-155519909cf9 --message '[Screen-Queue-Test 2026-11-27 QIPC-01] Zustelltest bei laufendem Turn. Bitte diese Testmeldung nur als Empfangsnachweis behandeln und die laufende Screen-Reparatur fortsetzen.'
```

The command returned exit 0 and message ID
`01a21c67-c862-7173-b864-0a603e138e3d` in 274 ms. No repeated submission occurred.
Read-only inspection of `~/.codex/queue_1.sqlite` confirmed the exact test row
belongs to this chat. At 09:50:19 UTC, age 126.3 seconds, the row remained present
with unchanged creation/update timestamps. `read_thread` independently reported
this chat active. No incoming test message reached the agent during observation.

This establishes enqueueing, not delivery or eventual restart behavior. It does
not prove that the message can never arrive during a longer turn. The test row
was left intact rather than deleting app-owned state through SQLite. A later
arrival is a test acknowledgement, not a new request or proof of earlier receipt.

## Configuration investigation

The effective `CODEX_HOME` default is `/Users/ollama/.codex`. Its `config.toml`
parsed successfully as TOML. Semantic comparison with backup
`config.toml.backup-20261126-193442` found no differences. Compared with earlier
backups, changes were limited to `approval_policy`, Node/browser environment
entries and disabling `visualize@openai-bundled`; the earlier 19:33 backup differs
only in the Visualize setting. No changed IPC/queue feature setting was found.

The configured `notify` executable exists and targets `turn-ended`; this does
not establish a listener for the old Desktop IPC protocol. The old IPC socket
still exists; the default app-server control socket does not exist. No evidence
justified changing permissions, plugin settings or the notify hook. Configuration
was left unchanged. CLI `--strict-config features list` cannot validate this
configuration: that subcommand explicitly rejects `--strict-config`; no strict
CLI validation success is claimed.

## Decision

The user's prerequisite was actual delivery in the active turn. It was not met
within the bounded test, so Screen's transport and monitoring behavior remain
unchanged. No build or Screen session was started for this short one-shot canary.
