# Original private preparation projection

## Change and boundary

`PrivateWorkDefinition::read_preparation` reads the retained resource policy
before admitting the complete original definition across the wire. Its previous
`LATERAL` subquery could be flattened, repeating the large JSONB conversion for
the projected fields. A materialized CTE now converts only the matching original
once. The Work/run/request/definition checksum joins, supported formats, exact
request identity checks, bounded preparation fields and subsequent full original
verification remain unchanged.

There is no SQL migration, new definition format, policy increase or worker
substitution. This is the existing private-definition reader, used by original
recovery and private dispatch; it creates no approval or execution authority.

## Observed native evidence

- R963 compared both SQL projections on a dedicated PostgreSQL 17.11 UTF-8
  cluster: twelve result/error/predicate variants agree, including missing/null
  preparation, oversized preparation, short checksum, malformed UUID and each
  Work identity mismatch. A ten-MiB original produced old-query timings of
  29.854/29.722/29.151 ms and materialized timings of 12.474/13.773/12.633 ms.
  The plans retain the original primary-key joins; the successor has one CTE
  original. This isolated SQL measurement alone is not Rust caller acceptance.
- The first R962 timing fixture used SQL_ASCII and rejected its Unicode input
  after the twelve parity cases. Its private cluster stopped before cleanup;
  R963 explicitly selected UTF-8. Preserve that failed packet.
- R964 strict native Composition library Clippy passed with
  `postgres,skills-db,test-support` and `-D warnings`. Scoped rustfmt and
  `git diff --check` passed.
- R967 rebuilt the actual native Composition library with the default opt1 test
  profile, debug assertions and overflow checks. All nine selected original
  cases passed, with zero failed or ignored cases: escaped queue, L01 retained
  bytes/nodes/pairs, authored Catalogue activation, lost delivery COMMIT ACK,
  cold delivery readback, original outcome policy, claim/chat collision, same-ID
  capture/reconstruction/worker mismatch and the live resource-store deadline.
  The complete native inventory remains 1,551 cases; only those nine cases were
  executed for this packet.

The R967 executable is
`e51888315f073464d700c5766e134019982746c06e3cd32d3b4d236cbea4d17d`;
the actual R913 worker remains
`550ec5fb6d50b1638a4687d06e08562e32df8c1b18ceedbafccae414e8c9c14e`.
The independent encoding oracle reuses the verified R825 receipt. Source and
program identities stayed unchanged throughout execution. Each case settled its
process group and private PostgreSQL instance; no postmaster markers remained.
The whole compile/execution packet took 1,277.30 seconds.

Raw receipts are retained under `target/validation/` in
`pr3-private-projection-sql-r963`, `pr3-private-projection-clippy-r964` and
`pr3-private-preparation-local-r967`. R966 stopped before Cargo because the
additional storage reserve was not met. The following owned duplicate-container
cleanup and incremental-cache records preserve exactly what was removed and the
retained executable archives. The native source/worker programs were not replaced
by cache cleanup.

## Linux and publication limitation

[R965](https://github.com/chtugha/brassclaw/actions/runs/49244767012) tests the same
reader change with the default profile and nine original cases on native Linux.
Its source is the dedicated diagnostic commit
`bcaeb8608c3f3738b6496fb6e22b162bf0a4a5cb`; all nineteen ordinary workflow jobs are
preserved. Unlike the preceding codec experiment, this run adds no SQL logging
or repeated live log reads. Compilation passed and seven cases passed, with zero
ignored cases. The escaped queue case still exhausted the authoring transaction
deadline before COMMIT. L01 still returned 503 at its existing 200 assertion.
All nine process groups and private PostgreSQL instances settled. Authored
activation, lost COMMIT ACK, cold-process readback and all four remaining
custody/resource cases passed. This result is a failed acceptance packet, not a
green Linux library or repaired queue/L01 claim.

R968 retained artifact `16732497692`, 234,318,639 bytes, ZIP SHA-256
`8dacd588e1c621e46fd91b3f7b05c423c9d3488210f08e5b7cb90675c7280cab`,
under `/Users/ollama/brassclaw-target/pr3-r965-diagnostic`. Its complete case logs,
receipts, Cargo profile evidence and original executable/worker archives remain
available. The decoded job log is `target/validation/pr3-private-preparation-linux-r965.log`.

The preceding codec/SQL experiments remain failed evidence. The seven Linux
passes and isolated timing comparison do not establish that the remaining hosted
deadlines are repaired. The existing PR's full CI, Chrono/Chrono-TZ migration and remaining
E2E/lifecycle work remain separate open gates.
