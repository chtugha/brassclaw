# GNU PostgreSQL 16.16 — connected native acceptance

2026-12-01. Existing embedded-PostgreSQL owner, B1 supporting
[subplan 22](../plans/subplan_step22_of_bob1.md). GNU x86-64 selects 16.16.0;
other target archives remain 16.4.0. This is native infrastructure acceptance,
not complete component Q1, authored approval, full product CI or Bob completion.

## Exact source and behavior

`archive_identity::for_target` selects each reviewed version/digest pair. Build.rs
uses it for download, archive verification and the compiled runtime version;
extraction authenticates that same original pair. `Checksums::for_platform`
retains its public digest API. The selected runtime constant is compile-time
data, not an operator environment override. Unsupported targets remain explicit.

GNU archive: `postgresql-16.16.0-x86_64-unknown-linux-gnu.tar.gz`, SHA-256
`f668fbc685cdcb71d6a82f57035bed7d97b059e2d8a1d3adf317ec36c5e861d2`.
Source: [the supplier's exact release](https://github.com/theseus-rs/postgresql-binaries/releases/tag/16.16.0),
PostgreSQL tag `REL_16_16`, source commit
`c0534eb02de050ac1035ad7b3ad7c3f02980f153`, packaging revision
`37a2683dfc8293d6a82df271a2edc8a0e78c57cf`. Source archive hash:
`10b8896073949192c13422c398b5f00de05124d3f35989d57da389e45243b027`.
Archive, supplier sidecar, API digest, manifest and actual member hashes agree;
the supplier reports HTTPS authentication, not a verified source signature.
Its actual private library closure includes the previously missing libxml ABI 2.
R47 separately accepted that archive on both Ubuntu releases; it was not itself
a Rust/pgvector/upgrade test.

The explicit `upgrade-integration` feature adds the historical GNU fixture to
test builds only, from the shared `tests/support/upgrade_archive.rs` identity.
The historical 16.4.0 archive SHA-256 is
`1059350056c24e6dd3974af7582199c2a4d06078ecb2beb9f4b26b6debea6d37`.
Default product/startup builds contain no historical fixture or runtime downloader.

The real test starts historical 16.4, proves `server_version_num = 160004`, creates
a row, vector/crypto extensions and a role password, and retains exact operator
configuration/authentication-file hashes. It refuses to adopt that still-live
old executable; its original owner stops normally. The existing
`ManagedPostgres::start` then selects the current immutable installation and
proves `160016`, row/vector execution, crypto result, role password, unchanged
operator files and successful restart. No live cluster is copied or reinitialized.
The current pgvector major-16 extension is installed into the historical fixture
explicitly; this does not claim it was part of the old PG archive.

The deficient historical package uses the verified successor's actual library
closure via **child-process-only** `LD_LIBRARY_PATH` for its own initdb/server/
control processes. ELF inspection confirms its real `libxml2.so.2` dependency.
No SONAME renaming, process-global environment mutation or global compatibility
installation is used. Current-package execution does not inherit that override.

## Compilation and applicable evidence reuse

Evidence roots below are under `target/validation/` unless identified otherwise.
Each retains its actual runner, frozen inputs/results and log/artifact digests.
Subsequent prose/notice edits are not claimed as compiler execution inputs.

- R71, `b1-pg-build-custody-20261201-r71`: actual Apple test compilation and
  strict all-target lint for embedded PG and authorization, with upgrade/consumer
  integration features, pass. R73 checks the actual build/runtime target identity
  and concurrent complete extraction. R74 passes real full boot/vector/migrations
  and reuse/nonowner shutdown. Applicable unchanged local cases retain R69/R70
  evidence; no blanket local rerun or Apple minor-upgrade claim.
- R72, `b1-pg-linux-native-20261201-r72`: actual native GNU compilation on Debian
  13 with Rust 1.98.1, eight cores and 32 GiB reservation takes 53.956 seconds;
  strict all-target lint for both crates takes 20.018 seconds, both successful.
  All relevant test artifacts are collected from Cargo JSON and hashed.
- Initial R72 execution placed temporary clusters on the object-backed Volume.
  Its no-replace filesystem operation returns `EINVAL`: seven unit cases fail
  before PG startup. Eleven other library cases and the build-cache case pass.
  This failed run is retained honestly; it is not reported as full acceptance.
- R75, `b1-pg-linux-native-20261201-r75`: reuse the exact R72 source and binaries;
  no Cargo invocation or new compilation. Move only ephemeral native fixtures
  to the local container POSIX filesystem, keeping compiler caches/reports on
  the Volume. The actual native no-replace operation now passes. All seven
  affected cases, all ten integration cases including historical upgrade, and
  all eight lease-consumer cases pass: 25 successes plus the twelve applicable
  R72 successes establish **37 distinct** cases. No case is ignored and no
  product invariant/atomic publication is weakened for the object filesystem.
- R76, `b1-pg-linux-artifact-20261201-r76`: stream the accepted integration ELF
  from the existing Volume; verify exact SHA and native loader requirements
  before another paid environment. It needs only system libc/libm/libgcc and
  the GNU loader; maximum required GLIBC version is 2.39. It contains both real
  package fixtures and needs no external model or database.
- R77, `b1-pg-ubuntu-native-20261201-r77`: run that **same** integration ELF,
  without recompilation, on actual Ubuntu 24.04 and 26.04. Each passes all ten
  lifecycle/vector/upgrade cases, zero ignored (30.131 and 41.001 seconds).
  No extra global compatibility package or older runner supplies these results.

Linux integration artifact SHA-256:
`747b0a6d66acbe678a81094c3454170c081b05ef6ff53265e3d374d34791a80f`.
Original source manifest SHA-256:
`d63f3a08284154bf64c23867f7dad797b69d7f1ab2ff4f37e3f6e68d08aad263`.
R72 native compile log SHA-256:
`546d0eaadc106a07ff1ead9e3b537498f42ba5b826f8c52c1b53fd83ef301763`.
R72 strict log SHA-256:
`9fca49682a8a3f301991cf6d345a0b79239cd3d2c0f51a754d0389e5c02957c3`.

## Environment and process custody

All cloud work stays in `brassclaw`. Native builds use their own persistent
cache and permanent native Cargo lock, independent of the Apple compiler cache.
R75 reuses immutable admitted artifacts under that same custody lock. Only
owned temporary loopback clusters are touched; external URL overrides are
removed. Native tests run as an unprivileged fixture user. Successful cleanup
requires no remaining PID files or matching processes. No forced PG shutdown or
test watchdog supplies proof. Compiler source and artifact hashes are checked.

R72 sandbox: `sb-01M8S91E5KR0KGQHDVTM6X1M76`;
R75: `sb-01M8S9A2P5QY46ZNNW23M5W27E`;
Ubuntu 24: `sb-01M8S9KAT8DS2NH7DJXQB7440Z`;
Ubuntu 26: `sb-01M8S9K3MPFXGECR6JRXY3K259`.
All were terminated only after their actual tests ended and owned PG processes
were confirmed stopped. Recorded code 137 belongs to the subsequent idle
`sleep infinity` supervisor, not to a test or PG process. Results and logs were
collected and hash-checked before that termination; caches/reports use the
documented Volume-v2 sync interface. No cloud instance remains running.

All associated Screens ended; exit codes, notification acceptance, actual chat
receipt and socket disappearance were checked separately. Latest R77 state:
`/var/folders/x5/7_xq13_x5y5cdj1b_plpjt9c0000gn/T/screen-build-b1-pg-ubuntu-native-reuse-20261201-r77-wsqwkrz0`.
Screen socket directory: `/private/tmp/screen-sockets-501`.

## Notices and remaining boundaries

Original PG copyright/license and dependency notices remain in the exact
embedded archive and immutable installation. The existing release sidecar
`THIRD_PARTY_NOTICES.md` now includes the original PostgreSQL and pgvector license
texts read from the verified source/archive. Do not remove dependency notices
when repackaging. These document bytes do not grant component execution approval.

The Apple successor's macOS-15 minimum still cannot replace the supported
macOS-14 package. Other-target successor packaging, Windows' missing extension
build and full hosted product/E2E acceptance remain open under subplan 22.
The Chrono/Chrono-TZ maintenance gate, complete Catalogue Q1, phase settlement,
behavior/Q2, remaining B2/B3 and protected-main integration remain open.
