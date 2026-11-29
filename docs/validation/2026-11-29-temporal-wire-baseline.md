# Temporal wire baseline and time-Tool failure — 2026-11-29

Accepted scope: the existing canonical host Timestamp wire contract and malformed
format handling in the actual first-party time Tool. The timestamp library and
VM backing have not changed. This is not Chrono/Chrono-TZ advisory closure, new
component approval, retained-worker migration or full Bob completion.

## Exact changes

`brassclaw_host_api/tests/timestamp_wire_contract.rs` tests the actual exported
Timestamp type against fourteen fixed original/canonical pairs. They cover
pre-epoch nanoseconds, AutoSi fractional precision, offset normalization across
date boundaries, leap seconds, year zero, negative/extended years and the current
type's year endpoints. Each canonical value is restored and re-encoded byte for
byte. A second case preserves optional null and rejects invalid required values.
These are existing representation examples, not newly imposed product limits.

`first_party_tools/time.rs` uses the existing fallible formatter instead of
`Display::to_string` for caller-supplied directives. It returns the existing
InputEncode/InvalidInput failure and never publishes a partially formatted result.
Both UTC and named-zone branches retain their original formatting context, aliases
and valid output. No `catch_unwind`, substitute result or replacement Tool is used.

The added first-party integration case makes twelve invalid actual kernel/runtime
calls (two timezone branches, two aliases, three malformed formats), followed by
valid calls on the same runtime. It checks typed failures, Unicode output, the
original timezone abbreviation and unchanged UTC output. Three existing time
cases cover parsing/conversion/difference, missing/ambiguous local timezone and
the established optional-null-sentinel behavior. These calls exercise the actual
registered time primitive. They require neither a simulated formatter nor an
external issuer/database; no PostgreSQL-path acceptance is claimed.

## Execution and evidence reuse

Source: Main `1ae3ed5fe` plus these three source/test changes, Rust `1.98.1`, native
Apple Silicon, canonical target directory, test profile. The runtime integration
artifact uses `postgres,test-support`; tests actually selected are the four time
cases above. Both golden tests and all four actual time cases pass individually,
each 1 passed, 0 failed, 0 ignored.

`target/validation/b1-temporal-contract-20261129-r1/` retains exact runners,
commands, build/test logs, results, full source manifest and both executables:

| Artifact | SHA-256 |
| --- | --- |
| Timestamp contract program | `fd029eff78d62e86b78f8928bfa72040deb37529478cf9d454744988e3e968a4` |
| Actual first-party Tool integration program | `182a85a4d2c9fd22831eaf60438611d8b1f864b4c0991715b6d3cf9a86058e83` |

Source manifest SHA-256:
`a0cec34e1943e94d7d3c7f42fb1b1a025683399feb04e1729d30f65a85be84c1`.

The first batch's final lint command was refused by the local disk gate before
Cargo started. The six passing cases remain passing evidence in that batch;
the whole first batch remains failed. No test was rerun to obtain another result.
After cleanup, `b1-temporal-strict-20261129-r2/` verifies those exact original
source/result/artifact hashes and runs only:

```text
cargo clippy --locked -p brassclaw_host_api -p brassclaw_host_runtime
  --features brassclaw_host_runtime/postgres,brassclaw_host_runtime/test-support
  --all-targets -- -D warnings
```

Clippy passes with no warnings in 14.17 seconds. The continuation's
`accepted.json` references the original six cases explicitly. All owned Screen
sessions ended with their final messages actually received and socket state
confirmed. These subsequent unembedded status/plan edits are not execution of
the checks a second time.

## Disk remediation and next boundary

Under the canonical Cargo lock, a complete per-entry audit selected only cold
incremental cache directories predating the current accepted B1 source checkpoint
`66cc40fff` (2026-11-29 13:02:49 UTC). All 318 current-batch incremental directories,
actual artifacts, source and validation evidence were retained; 849 audited cold
directories were removed. Actual free space rose from 24,043,520,000 to
38,010,880,000 bytes. The inventory/results are retained in
`b1-temporal-cold-incremental-cleanup-20261129/`; the disk rule was not relaxed.

The broader temporal replacement still needs its exact compatible codec/calendar
implementation and B2's existing original-artifact/restore boundary. The current
image owner holds a temporary copy; private original restoration checks the
current image's checksum. Those source facts justify the connected B2-06/B2-07
handoff in the dependency subplan. They do not authorize a checksum bypass,
latest-worker substitution, advisory suppression or successful CI claim.
