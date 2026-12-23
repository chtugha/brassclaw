# PR #3: execute component integration fixtures on native PostgreSQL

The completed 68b Composition partitions passed 1,548 library cases, failed two
large original-authoring deadlines and retained seven existing ignored cases.
Partitions 0 and 2 then failed `components_registry` and `builtin_host_seed`
initialization: their plain `postgres:16-alpine` image lacks the `vector`
extension required by V000. These are failed integration gates, not successful
or complete package runs.

`components_registry`, `builtin_host_seed` and the identical `intent_template`
fixture now reuse `tests/common/native_pg.rs`: verified bundled PostgreSQL and
pgvector, dedicated temporary databases, actual complete migrations and
supervised orderly shutdown. Initialization errors fail instead of returning
successful unexecuted tests when Docker is unavailable. Production code,
migrations, component definitions and test deadlines are unchanged.

Executing the previously skipped seed test exposed two stale expectations.
The canonical seed creates eleven `pc-host-*` PythonCodes plus the existing
`pc-memory-write` used by its history Recipe. The test now checks all twelve
exact names, their catalogue membership and unchanged UUIDs after reseeding.
Class-0 Tools are deliberately excluded from the prompt catalogue/registry;
child existence now checks the actual Tool table alongside the prompt catalogue,
requiring the exact tenant, installation marker and validated status for both.
It neither creates a replacement component nor grants approval.

R919 passes all four Registry cases, including foreign-tenant exclusion and
absent UUID handling. R925 passes the seed case and all three existing template
cases, including exact-over-template ordering. Every selected case executes on
real native PostgreSQL; none is ignored. Exact source and cleanup guards pass,
with no owned process group or postmaster remaining. Their log SHA-256 values:

- Registry: `b35e53da611e82051c1f8f7be204250837393fc79533d018c9198076d0318d42`.
- Seed/templates: `6de40062272d6d9b343aeea59e10858267ffd8d3a725d88686e71d3344c2bb3f`.

R926 strict local Clippy passes for all three changed integration targets with
`postgres,skills-db,test-support` and `-D warnings`. The three source files also
pass rustfmt and the complete diff passes whitespace checks. R922 separately
checks the frozen Registry target on Linux/Rust 1.98.1; its result is pending.
These observations do not establish complete hosted integration acceptance.

Preserve failed R923 and R924 packets: they exposed the original seed
expectations above, and their later template cases did not execute. R917 was
interrupted during compilation before the mandatory disk floor; no database
test ran. All compiler children ended before R918's explicit package-only cache
cleanup. The selected closed cache executables were losslessly archived with
verified paths, modes and hashes; collected programs/workers and validation
evidence were retained. Native free space increased by 12,425,101,312 bytes.
The subsequent R919 execution used the unchanged reviewed source.

R919, R925 and R926 ended with zero exit, accepted and received notifications
and no remaining Screen socket. Detailed receipts remain in their named
`target/validation/` directories and the Screen status/log directories.
