# B1 supporting repair: fallible embedded PostgreSQL build

2026-12-01. Owns the concrete panic findings from CI at `999afc7e5`, before
resuming subplan 20. This extends subplan 22's existing package/build owner;
it creates no component, workflow Tool, approval grant or runtime downloader.

1. Trace the entire `brassclaw_embedded_postgres/build.rs` call chain. Replace
   panic/assert/expect termination with ordinary propagated build errors,
   including existing environment, download, cross metadata, hashing, traversal,
   packaging and sanitisation paths. Cargo must still fail on a required error.
   Keep the exact archive/version/source pins and target scope. Do not waive the
   panic check, manufacture placeholder extensions for supported targets or
   weaken a checksum/integrity requirement.
2. Distinguish missing cached inputs from unreadable/corrupt operations. An
   absent/mismatched private download can be fetched under the existing verified
   GET policy; unexpected I/O failures must report their operation and path.
   Never interpret an unknown target checksum as a successful verification.
   Finish extension validation before publication/receipt. Failed steps cannot
   publish a valid receipt; no unverified fallback executable may be selected.
3. Keep successful as well as failing native command diagnostics visible. A
   missing/failed `pg_config --cflags` probe is an error, not empty flags. Reject
   invalid/non-Unicode build configuration instead of silently choosing defaults.
   Keep cross compiler and captured metadata bound to the exact target archive.
4. Traverse installed extension files with visible entry/type/read errors;
   preserve deterministic packing, reject duplicate/unsafe/non-file/empty members,
   and require the actual library, control and current-version SQL script.
   Retire only private build intermediates after complete packaging; report any
   cleanup failure. No tests or runtime paths may force-stop PostgreSQL.
5. Remove the runtime major-version `expect` through checked bundled-version
   parsing with the existing data-directory error. Nonempty data is never
   reinitialised to repair a malformed or incompatible version.
6. Compile the two affected integration-feature crates once under the normal
   local lock/Screen runner; strict affected Clippy/fmt and the real build must
   pass. Exercise the produced actual build-script executable's negative paths
   with isolated temporary outputs (missing configuration, unreadable archive,
   missing compiler) and verify useful non-panic failures with no receipt. Run
   the applicable existing pure/archive and actual native start cases; reuse
   unchanged lifecycle/effect evidence. Inspect changed source before executing.
7. Record exact scope/results and update changelog. Commit through the existing
   review branch; this does not close hosted E2E, the Chrono maintenance gate,
   other-target package gaps, complete class Q1 or the three Bob plans.
8. Reconcile the existing filesystem-boundary check with its actual native
   package owners: exact `pgvector_cache.rs`, `extract/package.rs` and read-only
   `download.rs` paths, with explicit justifications. They read build artifacts
   and native installations before a database exists, not persisted product
   state. Keep every other module subject to the existing scanner. Run the real
   repository-wide filesystem boundary test; do not broaden to a crate exemption.

Status: implemented and accepted for this bounded package in R80–R83/R87 and
complementary Linux R81. See [the receipt](../validation/2026-12-01-postgresql-fallible-build.md).
Continue the diagnosed serve transition/fixture repair in subplan 24, then the
other explicitly open CI/maintenance gates and complete class Q1 in subplan 20.
