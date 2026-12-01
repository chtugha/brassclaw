# PostgreSQL package custody — scoped supporting repair

This changes the existing embedded package/build/lifecycle owner. It adds no
Recipe, approval path, database service or workflow Tool. Full B1 and the minor
upgrade remain open under [subplan 22](../plans/subplan_step22_of_bob1.md).

## Implementation and review

Build-time download and runtime verification share the same reviewed archive
identity table. Existing public checksum APIs and all **16.4.0** pins remain.
The newer supplier package is a candidate, not an activated replacement.

Linux/macOS pgvector builds no longer accept a merely nonempty old archive or
emit empty success after a failed compile. Their cache key binds PG/source pins,
target, recipe, captured cross metadata, compiler/make paths, executable digests and version output,
and the consumed build environment. The actual tools are Cargo rerun inputs.
The finished archive digest must match its original receipt. Cache misses rebuild
from verified source with fresh C objects/headers; successful intermediate trees
are removed. Packaging requires the library, control and current base SQL script.
Native `-march=native` defaults are disabled; the existing Apple 14.0 default is
preserved. These are build-cache identities, not runtime component approvals.

Required bundled extension files are checked before initializing or resuming an
owned cluster. Unverified runtime URL downloads and system/brew copies were
replaced by the mandatory pinned build, including the actual consumers. This
deliberate retirement closes an executable-substitution bypass; it is not a
removal of supposedly unused future functionality. Windows compilation still
needs its real extension implementation; startup cannot report missing files
as success. Whole-cache integrity/publication and old live-server reuse remain
separate work.

Drop now uses `pg_ctl stop -m fast -w`, retaining the explicit shutdown API and
visible failure diagnostics. It never escalates to immediate stop or a kill.
Test directories preserve possibly live clusters or panic state. The old stale
PID test is accurately described as stale-file recovery, not SIGKILL evidence.

## Actual local acceptance

`b1-pg-build-custody-20261201-r55` compiled the actual crate test targets with
`--locked --features integration`; affected all-target Clippy `-D warnings` and
formatting pass. Compilation took 3.218 seconds and strict lint 2.849 seconds.
Eight actual cache/config/checksum/extraction cases pass inside the sandbox.
The incomplete-extension case uses the real embedded archive and removes and
restores its original control bytes; no fake binary is used as loading proof.

`b1-pg-native-custody-20261201-r56` ran the collected native harnesses directly
under the local lock, without another Cargo build or forced watchdog. Its
dedicated temporary PostgreSQL instances passed **nine cases, zero failed or
ignored**: failed-stop retry plus all eight integration cases. The latter cover
real migrations, a vector-distance C call, bootstrap failure/retry, data-preserving
restart, refusal of a real stopped cluster with a missing extension, restored
original files, live-instance reuse, stale PID handling, JIT setting and orderly
Drop. Postmaster markers and the owned process-prefix check were empty before
temporary resource cleanup. The lifecycle pair took 1.183 + 13.785 seconds.

Evidence roots:
`target/validation/b1-pg-build-custody-20261201-r55/` and
`target/validation/b1-pg-native-custody-20261201-r56/` retain commands, original
source manifest, artifact identities, logs and results. Integration log SHA-256:
`56eae1da664373b00206d8019c302aa54909487d7cad75e907e878cd2786bfc0`;
strict log SHA-256:
`eaa8f4c2c4bf43e377c8a4ba8b1e8139d3076e012572c49ac68ba809ac09a779`.
Early visibility warnings were corrected, not suppressed. A disk-gate refusal
and a later competing test-lock refusal ran no native PostgreSQL. Obsolete
private extension intermediate trees were removed under the lock while finished
archives/receipts were preserved; required supplier audit files moved to SSDE.
No additional cache/target or arbitrary broad cleanup was introduced.

## Independent successor archive acceptance

All seven existing-target 16.16.0 sidecar, manifest and GitHub asset digests
agree. Actual Linux GNU x86-64 and Apple ARM archives and their regular member
hashes were verified. Source metadata is retained at
`target/validation/postgresql-package-source-audit-20261201-r42/`.

Actual Linux archive SHA-256:
`f668fbc685cdcb71d6a82f57035bed7d97b059e2d8a1d3adf317ec36c5e861d2`.
`b1-pg-linux-package-20261201-r47` ran two independent Modal Sandboxes in the
authorized `brassclaw` environment, with actual Ubuntu 24.04 and 26.04 bases.
Only tar/passwd/util-linux and the Python execution runtime were added; no
global libxml compatibility package supplied the missing dependency. Actual
`ldd` resolves libxml and its packaged companions inside the archive; initdb,
XML parsing, pgcrypto hashing, ordinary stop/restart and real retained rows all
pass at server version **160016**. PostgreSQL stopped normally before cleanup
and Sandbox termination. Sandbox code 137 belongs only to termination of its
idle `sleep` supervisor after the test returned success and stopped PG.

Exact image/Sandbox IDs, original probes, stdout/stderr, SQL and shutdown results
are retained under `target/validation/b1-pg-linux-package-20261201-r47/`.
No Rust source or pgvector was built there. This is native archive evidence,
not full hosted CI, installed version uptake or the real 16.4 upgrade test.

The Apple candidate requires macOS 15.0 according to actual Mach-O load commands;
it must not silently replace the existing 14.0 contract. No unsupported platform,
archive label, successful Rust compile or declaration supplies missing native
loading/upgrade evidence. The Chrono maintenance gate and all remaining Bob
approval/publication/lifecycle work remain open.
