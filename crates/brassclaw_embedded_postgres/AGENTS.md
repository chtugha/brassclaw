# brassclaw_embedded_postgres

Embedded PostgreSQL lifecycle management for brassclaw.

## Responsibilities

- Downloads and verifies the pinned PostgreSQL archive at build time, bundles
  it in the product binary and extracts it into the runtime cache
- Verifies SHA-256 checksums of downloaded archives against compiled-in values
- Runs `initdb` on first start to create the data directory
- Reuses live servers only after native executable/data/lock-file identity and
  real SQL endpoint/version verification; PID liveness alone is insufficient
- Manages `pg_ctl start / stop / status`
- Bundles and installs the pgvector shared library for `CREATE EXTENSION vector`
- Writes tuned `postgresql.conf` (`jit=off`, log rotation, conservative memory settings)
- Exposes `ManagedPostgres::start()` and `ManagedPostgres::shutdown()`

## Security notes

- Building supported targets requires curl 7.71 or later. Public pinned archive
  GETs use at most five retries, including nonstandard HTTP transfer errors,
  and request cache revalidation. Initial and redirected URLs are HTTPS-only.
  Archive bytes are written with curl's `--output` so retries discard partial
  output; callers verify the compiled-in SHA-256 pin before using the archive.
- Runtime startup uses the bundled archive; it does not invoke an environment
  configured downloader or consume `POSTGRESQL_VERSION` / `GITHUB_TOKEN`.
  Do not mutate process-wide environment from the async startup API.
- The default cache selects an immutable version/target/archive-digest root
  through `extract::bundled_installation_dir`; explicit `bin_cache_dir` remains
  an exact installation root. Never move or reinitialize the data directory
  when changing this binary selection. The existing extractor verifies every
  member against embedded originals, including modes and links, on reuse.
  Permanent per-root native locks and private same-volume staging precede
  synchronized no-replace publication. Preserve nonempty unmarked, corrupt or
  foreign roots; a marker or existing `initdb` alone is never sufficient.
- Checksums in `checksums.rs` are compiled-in; every version bump requires a
  deliberate, reviewed commit updating those values.
- The canonical reviewed version/target pins live in `archive_identity.rs`,
  shared by build.rs and the public runtime checksum facade. Linux/macOS
  pgvector output needs an input-bound receipt and matching output digest;
  build failures are fatal, not empty successful packages. Startup verifies
  required bundled files before initializing/resuming an owned cluster. There
  is no runtime URL/system/brew substitution of executable extension code.
- Preserve initdb's local/loopback authentication rules. Changing listen
  addresses alone must never create a password-free network grant.
- Default port 5434 avoids collision with a system Postgres on 5432.
- Startup and shutdown share a permanent per-data lifecycle lock. Retain the
  lock in the startup owner through readiness and cleanup, including cancellation,
  so concurrent initdb/start calls cannot publish a partially bootstrapped owner.
  Reuse grants no shutdown ownership. Before owned stops, recheck the original
  native instance; refuse changed identities rather than signalling them.
  A different binary installation requires the original owner to drain/stop.
- Validate the existing `PG_VERSION` major before reuse; a nonempty directory
  is not a valid cluster by itself. Never reinitialize foreign/incomplete or
  different-major data. PostgreSQL handles its own stale PID lock files; this
  wrapper does not unlink them based on an uncertain liveness probe.
- Explicit shutdown remains primary. Drop uses acknowledged fast shutdown,
  never immediate stop or a kill. Preserve possibly live test directories on
  failure; do not remove resources without confirmed process exit.

## Current package upgrade scope (2026-12-01)

GNU x86-64 now selects 16.16.0; build and runtime consume one exact target/version/
digest owner. Other targets retain 16.4.0. Native Rust/pgvector/lease and genuine
16.4-to-16.16 data/auth/configuration/extension handover pass on Linux, with the
same integration executable also passing on Ubuntu 24.04 and 26.04. See
[the GNU receipt](../../docs/validation/2026-12-01-postgresql-gnu-minor-upgrade.md).
The audited Apple successor requires macOS 15; do not silently raise 14.0.
Immutable cache publication
has scoped local Apple acceptance, including the shared lease-test consumer;
see [its receipt](../../docs/validation/2026-12-01-postgresql-immutable-installation.md).
Live-instance identity and concurrent startup have local Apple acceptance in
[the lifecycle receipt](../../docs/validation/2026-12-01-postgresql-live-instance.md).
Other-target minor upgrade, full hosted product CI and Windows'
missing extension-build path remain open in
[subplan 22](../../docs/plans/subplan_step22_of_bob1.md). Exact acceptance is in
[the scoped receipt](../../docs/validation/2026-12-01-postgresql-package-custody.md).

Run the genuine historical GNU fixture explicitly with `upgrade-integration`.
Its old archive is build-verified and embedded only for that test feature; it
does not create a runtime downloader or selectable downgrade. Put native test
clusters on a local PostgreSQL-capable POSIX filesystem, not object-backed Modal
Volumes. Keep compiler caches/reports on the Volume. An unsupported atomic
filesystem operation is a technical refusal, never permission to overwrite.

## JIT / MemoryDenyWriteExecute invariant

`jit = off` in `postgresql.conf` is required when `MemoryDenyWriteExecute=yes`
is set in the systemd unit (§7). The JIT compiler allocates executable memory at
runtime, which the MDWE flag forbids. **If you remove `jit = off`, also remove
`MemoryDenyWriteExecute=yes` from the systemd unit — and vice versa.**

## Crate boundary

This crate only manages process lifecycle and PostgreSQL configuration.
SQL schema migrations live in `brassclaw_pg`.
