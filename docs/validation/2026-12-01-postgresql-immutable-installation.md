# Immutable PostgreSQL installation — scoped local acceptance

Date: 2026-12-01. Owner: `brassclaw_embedded_postgres`, supporting B1
[subplan 22](../plans/subplan_step22_of_bob1.md). This accepts the current
Apple ARM package/cache boundary; compiled PostgreSQL pins remain 16.4.0.
It does not establish new-version uptake, live-instance identity, Windows
product support, full component Q1 or completion of any Bob plan.

## Accepted source and consumers

The existing extractor indexes the actual embedded PG/pgvector archives once,
verifies their member bytes, modes and link relationships, and validates the
complete cached tree. A ready marker is insufficient. Cooperating publishers
hold a permanent sibling lock; extraction uses private same-volume staging,
syncs before native no-replace publication and preserves nonempty unknown or
corrupt roots. Linux/macOS/Windows primitives have explicit implementations;
only local macOS execution is claimed here.

The default configuration and the existing shared authorization-test cache use
`bundled_installation_dir`. Explicit cache roots keep their existing meaning;
the data root is unchanged. The authorization fixture now owns its resources
before migrations and retains them after any unacknowledged shutdown.
Three consumer comments were corrected to describe orderly Drop behavior.
The only lockfile change adds the already resolved Windows dependency edge.

## Actual checks and evidence reuse

Evidence directories below are under `target/validation/` in this checkout.
Their logs, results, source records and artifact digests remain the execution
evidence; this document does not claim that later prose edits were compiled.

- `b1-pg-build-custody-20261201-r60`: both affected crates compile with
  `--locked`, integration features and collected native test artifacts.
  Strict `--all-targets -- -D warnings` Clippy and formatting pass.
- `b1-pg-installation-pure-20261201-r61`: thirteen actual filesystem/config/
  cache cases pass. These include real archive extraction, concurrent callers,
  corruption, missing provenance, foreign-tree preservation, hard/symbolic
  links and the native no-replace collision boundary. No PG server is involved.
- `b1-pg-native-custody-20261201-r62`: eight unchanged native cases pass.
  The ninth fails because its fixture restored `vector.control` bytes but
  changed its original executable mode from 0755 to 0644. The cache correctly
  refuses that altered installation; the production check was not weakened.
- `b1-pg-build-custody-20261201-r63`: after fixing both restoration fixtures
  to restore bytes **and permissions**, compilation and strict Clippy for both
  crates pass again. The corrected filesystem unit passes exactly once.
- `b1-pg-native-custody-20261201-r64`: the corrected real restart test passes,
  preserving database state; all eight actual authorization lease integration
  tests pass. No ignored cases. This supplies nine native successes, combined
  with the eight applicable unchanged R62 successes: **seventeen distinct**
  native PostgreSQL cases. R62 itself is not reported as an all-pass run.

Commands for both crates use features
`brassclaw_embedded_postgres/integration,brassclaw_authorization/integration`.
R63 compile and strict checks take 2.966 and 1.132 seconds respectively.
The corrected filesystem case is
`initdb::tests::missing_bundled_extension_is_rejected_without_runtime_substitution`.
R64's restart and lease groups take 3.227 and 9.434 seconds.

R63 strict log SHA-256:
`1984910cf8498d709e86d8088db16685488fab6a8efa19009a2086e572b7915b`.
R64 restart log SHA-256:
`6a64124d0f3359f0acb899ceba1b411c8f0ba487eb03baf5a91e2dd3ede700a9`.
R64 lease log SHA-256:
`2b530492a7adfd4121a7d0516f42b1bfb8b817d220e6ee4ecc5fe53901856b83`.

## Process and notification custody

Native runners remove external database URL overrides and use only their own
temporary loopback clusters. Orderly shutdown and absence of owned processes
are checked before successful-resource cleanup; no forced watchdog supplies
the result. The failed R62 fixture preserves its stopped directory for diagnosis.

R64 Screen: `b1-pg-installation-native-20261201-r64`; state directory:
`/var/folders/x5/7_xq13_x5y5cdj1b_plpjt9c0000gn/T/screen-build-b1-pg-installation-native-20261201-r64-ruoyx3fm`.
Exit code is zero. Final notification was accepted and received in this chat;
the session ended in `/private/tmp/screen-sockets-501`. Build completion,
notification acceptance, actual receipt and session end were checked separately.

## Remaining work

Finish the existing lifecycle owner's actual live-server/data/binary identity
checks before accepting reused instances. Qualify genuine minor-version data
handover and target-specific package uptake, retaining macOS 14 support without
pretending the audited macOS 15-only candidate satisfies it. Complete the real
Windows extension path and applicable hosted/product acceptance separately.
