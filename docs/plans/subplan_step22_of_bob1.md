# B1 supporting repair — portable embedded PostgreSQL package and minor upgrade

Status: GNU x86-64 minor upgrade has connected native acceptance, including
Rust lifecycle, pgvector and genuine old-data handover on Debian 13 and Ubuntu
24.04/26.04. Other-target successor packaging and full hosted product CI remain
open. See [the GNU upgrade receipt](../validation/2026-12-01-postgresql-gnu-minor-upgrade.md)
and the earlier [package receipt](../validation/2026-12-01-postgresql-package-custody.md).
Required supporting repair discovered during
actual B1 acceptance/CI. This is native package/lifecycle work in
`brassclaw_embedded_postgres` and its existing callers, not another runtime,
workflow Tool, database service or approval path. Complete this connected
package before returning to subplan 20's next native qualification batch.

## Accepted slice and remaining cutover (2026-12-01)

- Item 5: build and runtime now share `archive_identity.rs`, preserving the
  public checksum API. GNU x86-64 now selects **16.16.0** with its own exact
  version/digest pair. Other targets remain on **16.4.0** until their applicable
  successor is accepted; no silent increase of the Apple deployment floor.
- Item 7, Linux/macOS build/consumer: pgvector output is bound to the exact PG
  archive, source pin, target, recipe, captured cross metadata, compiler/make
  identity and consumed build environment. Receipt plus output digest replaces
  the old nonempty-file heuristic. Cache misses use fresh headers/C objects;
  finished intermediates are removed. A failed build cannot embed an empty
  extension. Native CPU-specific default flags are disabled. Startup verifies
  required bundled files before initializing or resuming an owned cluster.
  Unverified runtime URL/system/brew substitution is deliberately replaced by
  this mandatory build path, not discarded as allegedly unused functionality.
- Item 13, current Apple package: eight filesystem/config/checksum cases and
  nine real PG lifecycle/migration cases pass, including actual vector-distance
  execution, missing-extension refusal on a real stopped cluster, restoration
  without data loss and acknowledged orderly Drop fallback. Strict all-target
  integration-feature Clippy and formatting pass. Later local R68–R70 adds
  immutable-cache and native identity/concurrent-start acceptance (17 filesystem
  and 19 PG cases); R71/R73/R74 accepts the target-version seam with applicable
  unchanged-case reuse. These Apple cases do not establish another minor uptake.
- Items 1–3, candidate Linux GNU x86-64: actual archive and all 2,410 regular
  member hashes were checked against authenticated supplier metadata. The
  unchanged archive passed native loader/initdb/XML/crypto/start/stop/restart
  and retained-row/extension checks in parallel Ubuntu 24.04 and 26.04 Modal
  instances. `libxml2.so.2` and its non-system dependencies resolve inside the
  package. R47 itself did not compile Rust or build pgvector. Later R72 compiles
  the actual Rust owner and current extension with strict lint; R75 reuses those
  binaries on a local POSIX filesystem and passes all remaining cases. Together
  37 distinct checks pass, including genuine minor upgrade and the lease caller.
  R77 runs the identical integration executable on both Ubuntu releases: ten
  real cases per OS, including the upgrade. No duplicate compilation or global
  compatibility package supplies these results. Full hosted product CI remains
  separate; native PG acceptance is not a Monty/Recipe qualification claim.
- The Apple ARM candidate's 3,513 regular files were checked too; actual Mach-O
  inspection finds **macOS 15.0**, while our existing toolchain contract is
  **14.0**. Do not copy its metadata into the active cross-build contract or
  raise the supported floor silently. Obtain/build a verifiable major-16
  successor package and complete native library closure compatible with 14.0
  through the existing packaging/toolchain owner, then qualify it. Never just
  edit Mach-O version fields or reuse old native artifacts under a new digest.
- Before other-target version uptake: the immutable installation/extraction,
  cluster/reuse ownership and genuine GNU 16.4-to-16.16 upgrade now pass within
  their receipts. Finish the other-target successor/extension ABI and hosted
  product acceptance below. Windows extension
  compilation remains a real gap: its old empty build placeholder cannot
  establish support, and startup now explicitly rejects a missing extension.
  Implement and test its native build/loading path; do not turn the absence of
  Windows CI into success or silently delete that planned capability.

## Verified starting facts

- E2E jobs 142727619431, 142727619498 and 142727619571 start on Ubuntu 26.04.1.
  The existing PostgreSQL 16.4 executable cannot load `libxml2.so.2`, before
  cluster initialization or Monty. The archive has no libxml files. Its verified
  SHA-256 is `1059350056c24e6dd3974af7582199c2a4d06078ecb2beb9f4b26b6debea6d37`.
  Actual ELF NEEDED/RUNPATH inspection is recorded in the private CI audit.
- PostgreSQL recommends the current minor of the existing major. On 2026-12-01
  its [version policy](https://www.postgresql.org/support/versioning/) lists
  **16.16** for major 16. Do not introduce a major-version data migration.
- The existing supplier actually publishes
  [16.16.0](https://github.com/theseus-rs/postgresql-binaries/releases/tag/16.16.0),
  source tag `REL_16_16`, source commit
  `c0534eb02de050ac1035ad7b3ad7c3f02980f153`, packaging revision
  `37a2683dfc8293d6a82df271a2edc8a0e78c57cf`. Its GNU x86-64 manifest lists
  bundled `libxml2.so.2` and its companion runtime libraries, package versions
  and hashes. Archive SHA-256:
  `f668fbc685cdcb71d6a82f57035bed7d97b059e2d8a1d3adf317ec36c5e861d2`.
  GitHub API digest and downloaded sidecar agree. Actual archive bytes and
  platform loading still need verification; manifest claims are not acceptance.
- Existing runtime extraction skips everything when `bin/initdb` exists.
  The default binary root and data root share `$REBORN_HOME/postgres`; merely
  changing the embedded archive would leave existing installations on old files.
  Never replace files used by a running server or overwrite its data directory.
- Existing consumers are `ManagedPostgres`, the native Composition test fixture,
  CLI/runtime startup, the archive build and pgvector build/extraction owners.
  Reuse them. Current release targets are Linux GNU x86-64 and both macOS
  architectures; the checksum table also names GNU/musl ARM and Windows x86-64.
  Listed pins do not establish native support for untested targets.

## 1. Audit the actual successor before changing pins

1. Retain the actual supplier release metadata; select assets by their exact
   published names, not guessed URLs or a mutable `latest` release at runtime.
   For each existing supported target compare the `.sha256` sidecar, GitHub
   asset digest and manifest identity. Record all target/digest pairs for review.
2. Download and hash at least the Linux GNU x86-64 and local macOS ARM archives
   before implementation. Inspect actual ELF/Mach-O loader commands and archive
   layout, symlinks, executable permissions and bundled library closure. Audit
   the other declared platform manifests too. Never rename an incompatible
   library SONAME or infer portability from a successful Rust build.
3. Check actual deployment/GLIBC baselines, CPU instructions, relocatable search
   paths and transitive libraries. For libraries loaded from the package, paths
   must resolve within that exact package; use only legitimate system libraries
   outside it. Check OpenSSL/runtime configuration and timezone/locale resources
   where used. No process-global loader-environment mutation or provider-file
   modification. A target that cannot meet its existing contract requires a
   real packaging correction and native evidence before activation.
4. Verify the successor `pg_config`, headers and `Makefile.global` used by
   pgvector. Refresh the captured Apple cross-build metadata from the actual
   successor rather than editing version strings in old metadata. Check the
   existing source's minimum SDK/compiler flags and cross-target invocation.

## 2. Connect one exact build/runtime identity

5. Centralize the pure version/target/archive digest data used by build.rs and
   runtime checksum verification in this crate's existing archive owner. Both
   are real consumers of the same identity; do not keep diverging copies or
   introduce a package registry/service. Preserve explicit unsupported-target
   errors. New platform support requires its full loading path, not another pin.
6. Update all current-target pins and mandatory source-integrity checks in one
   reviewed change. Preserve HTTPS-only redirects, visible bounded retries,
   verified cached archives and compile-time bundling. If package manifests are
   used as integrity inputs, independently pin their actual bytes too; a digest
   inside an unchecked manifest is not authentication.
   Connected source now selects each version/digest together in
   `archive_identity::for_target`. The GNU x86-64 16.16 pair has native
   acceptance; other targets keep their exact prior releases rather than
   acquiring an unqualified OS floor. Build.rs emits the selected release to
   the runtime constant; extraction checks the same original pair. Do not mark
   other targets upgraded merely because the GNU cutover succeeds.
7. Tie pgvector's cached output to its actual PostgreSQL package, source and
   target/ABI. Old OUT_DIR files must not satisfy the new version solely because
   they are nonempty. Required supported extensions must build, bundle and load;
   replace empty/best-effort native fallbacks with the real supported path.
   Preserve existing future-use functionality rather than deleting it.

## 3. Make extraction and uptake safe for existing installations

Connected cache slice (local Apple acceptance complete, 2026-12-01): keep
`bin_cache_dir` as the exact caller-selected installation root. The default
and the existing shared lease-test cache use `bundled_installation_dir` below
their existing parent, keyed by version/target and both actual archive digests;
`postgres/data` and old binary files remain unchanged. The existing extraction
owner streams an expected index from embedded originals once, validates all
files/modes/links plus the package marker on reuse, and stages privately on the
same volume. Permanent per-root native locks serialize cooperating publishers.
Linux/macOS native no-replace rename and Windows write-through/no-replace move
must reject a competing directory. Synchronize before publication; preserve
stale/corrupt/foreign roots rather than deleting operator files. Exercise real
links, concurrent publication, corruption, missing provenance, normal startup,
restart and native extension loading before accepting the slice. This does not
yet establish a new-version live-server handover or Windows product support.
The lock API is [stable since Rust 1.89](https://doc.rust-lang.org/std/fs/struct.File.html#method.lock),
below the workspace MSRV. Windows uses the documented
[MoveFileExW semantics](https://learn.microsoft.com/en-us/windows/win32/api/winbase/nf-winbase-movefileexw),
not an assumed Unix replacement operation. No new resource cap, task workflow,
database setting or approval service is introduced.

The immutable-cache implementation, affected shared-cache consumer and strict
all-target integration-feature checks pass locally. Thirteen actual filesystem
cases and seventeen distinct PostgreSQL cases are covered, reusing unchanged
passing cases and rerunning the corrected permission-restoration fixture. See
[the exact acceptance receipt](../validation/2026-12-01-postgresql-immutable-installation.md).
Items 8–9 and the current-package portion of 13 have this scoped acceptance;
live-instance identity, new-version uptake and other-platform execution remain
open. The older starting-fact descriptions below describe the pre-repair source.

8. Trace `ManagedPostgres::start`, `resolve_pg_install_dir`, configuration,
   recovery and all direct `ensure_pg_extracted` callers before choosing paths.
   Keep the existing data directory and major-16 cluster. Select an immutable
   version/target/digest-specific binary installation for the ordinary default
   path; never reinterpret an old marker or silently keep old `initdb` files.
9. Preserve the supported explicit-cache-directory API, or migrate every real
   caller together. Detect partial/stale/corrupt caches explicitly. Stage and
   verify a complete installation privately and publish at an acknowledged
   filesystem boundary. Reject traversal/unsafe links and conflicting concurrent
   publications; no partial directory becomes ready. Do not delete unrelated
   files or old binaries needed by a still-running instance.
10. Apply platform-native executable suffixes/loading behavior in the existing
    initdb/pg_ctl/recovery owners. Check actual Windows and Unix conventions;
    no fabricated database variables or silent unsupported success.
11. Handle a still-running owned old server in the existing lifecycle owner.
    Authenticate its data/instance identity, distinguish it from foreign port
    occupants, and use only acknowledged orderly shutdown for a needed upgrade.
    Failure/unknown shutdown preserves resources and reports an error. Reuse an
    already compatible instance only when that is the supported explicit policy.
    Never force-stop, copy a live cluster or run two servers on the same data.
    The connected implementation (local Apple acceptance R68–R70) uses a permanent per-data native
    lifecycle lock, validates `PG_VERSION` before existing-data use and leaves
    stale PID-file decisions to PostgreSQL itself. Bind live reuse to the native
    executable path and canonical data directory, exact lock-file PID/start/port
    fields, and a real SQL query returning that server's data directory, numeric
    version and own lock-file contents. PostgreSQL's SQL start timestamp and
    lock-file `MyStartTime` are assigned at different phases: do not compare
    them using an invented tolerance. Drive the identity connection inline
    within the existing health window, without a detached driver after cancel.
    Retain the native instance and recheck it before any owned explicit/Drop
    stop. A different selected binary root requires the original owner to drain
    and stop; never acquire shutdown ownership merely because its PID is alive.
    Seventeen filesystem and nineteen actual PostgreSQL cases pass with strict
    affected lint, including two real endpoints, concurrent initial starts and
    changed-identity stop refusal. See [the lifecycle receipt](../validation/2026-12-01-postgresql-live-instance.md).
    The Linux/Windows native process APIs still require their applicable platform
    checks; old-data minor upgrade and target-specific archive activation remain
    distinct open steps. The suffix path is now connected in initdb/pg_ctl.
12. Verify installed-version uptake and preserve authentication, operator
    configuration, extension state and data. A minor update does not justify
    rewriting historic component evidence, authored overrides or original task
    pins. Installation transfers canonical validation without running Q1/Q2.

## 4. Real acceptance and release integration

13. Test safe extraction/corruption/concurrent-publication boundaries through
    actual filesystem operations. Test the normal local package with real
    initdb/start/query/pgvector/stop. Check remaining processes and preserve a
    failed cluster; no fake network service or forced watchdog supplies proof.
14. Exercise genuine 16.4-created data through the new minor version, preserving
    a real row and extension state, and cover restart, partial cache and the
    relevant owned-orphan/foreign-instance refusal cases. Any compatibility
    libraries used solely to run the historical fixture must be declared in its
    evidence; do not pretend they were in the old package.
    The explicit `upgrade-integration` feature builds only the historical GNU
    fixture required by its real integration test. Its version/target/digest
    owner is `tests/support/upgrade_archive.rs`; build-time verification precedes
    embedding it in the test. Ordinary startup/product builds contain no old
    fixture and download nothing. The test starts actual 16.4, creates a row,
    role password, operator configuration and real vector/crypto extension state,
    refuses uptake while the original is live, stops that owner normally, then
    invokes `ManagedPostgres::start` with the current installation and verifies
    actual version, row, vector execution, auth/config and restart preservation.
    Declare the successor's actual ABI-2 library closure as a child-process-only
    compatibility aid for the deficient historical package, never a global
    system install, renamed SONAME or claimed old-package dependency.
15. Use complementary Modal Linux/native and local Apple work when beneficial.
    Verify Linux GNU loading/startup on the failing current Ubuntu environment
    as well as the release baseline. macOS/Windows/native-artifact claims need
    their applicable native evidence; platform-independent logic may reuse its
    evidence. Keep one local Cargo and exact source/artifact identities.
16. Keep E2E on the current runner once the actual bundled dependency path works.
    Do not substitute an older runner or global library installation for the
    portable-package repair. Run actionlint and the actual hosted product path.
    Finish required supported-target build/loader checks before publishing pins.
17. Update this plan, package docs, third-party notices, changelog and scoped
    receipts. Compile the connected source once, inspect/reuse existing valid
    evidence, then commit/push through the protected branch workflow. This
    package closes neither complete class Q1 nor the Chrono maintenance gate.
    Continue the existing B1 owner after its supporting repairs are accepted.

## 5. Bounded archive-verifier follow-up

18. The public `download::verify_archive` compatibility helper has no current
    caller in ordinary startup/build (verified at the GNU checkpoint), but it
    remains a supported future-use verification API. It currently reads the
    complete archive into memory and unlinks a mismatch while ignoring unlink
    errors. Make verification read-only and stream bytes into SHA-256, with
    visible read/type errors. Leave retirement/quarantine to the cache owner;
    do not erase caller-selected files or turn a checksum error into success.
    Keep the typed mismatch/API and the exact target digest. Check a real bundled
    archive, preserved mismatched bytes and non-file input. This bounded repair
    needs its targeted actual tests/strict lint; unchanged native lifecycle,
    upgrade and Ubuntu execution evidence remains applicable by caller tracing.
    Implemented and accepted in local R78/R79: three actual verifier cases plus
    affected integration-feature compilation/strict lint pass. See
    [the scoped receipt](../validation/2026-12-01-postgresql-readonly-verification.md).

19. Hosted CI exposed panic-based native-build error paths and the filesystem
    scanner's missing exact package-owner entries. The connected repair and
    accepted scope are in [subplan 23](subplan_step23_of_bob1.md). Reuse them;
    do not introduce a second package-error or file-state persistence system.
