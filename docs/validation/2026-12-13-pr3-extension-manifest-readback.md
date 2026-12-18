# PR 3: canonical packaged Extension manifest readback

Status: canonical readback, transactional reinstallation, local strict checks,
the native lifecycle module and the ordinary product API caller passed. Broader
CI and unrelated lifecycle/credential claims remain open.

## Source diagnosis and implementation

The actual current API can install NEAR AI and complete its protected manual-token
setup. R798 then receives HTTP 400 on removal. Source inspection finds that removal
reads the persisted manifest through `PgExtensionInstallationStore`; that reader
previously parsed every raw TOML row as `InstalledLocal` with an empty host-port
catalogue and no manifest hash. The actual canonical first-party manifests use
host-bundled declarations and runtime ports, so that reconstruction cannot preserve
the constructor's validated record. Merely changing the persisted source label
would not establish packaged provenance.

The store now accepts explicit canonical records from the existing host constructor.
Only exact original TOML bytes can reuse that validated record and hash; an upsert
or stored label cannot populate this context. Reads also check the stored name and
version against the actual manifest. Other bytes retain the existing InstalledLocal
validation. Composition supplies only the five first-party constructor results,
before merging the filesystem catalogue, and installation reuses the same manifest
preparation helper. There is no new approval service, component qualification at
startup, secret-store reader, runtime lane or schema migration.

This is the current canonical package readback scope. It does not certify arbitrary
historical package restoration, permissive handling of installed edits, general
third-party loading, or automatic credential cleanup. Current manual setup creates
a user-reusable credential account; the original R798 diagnostic's assumption that
this was an extension-owned secret was incorrect. Ownership-aware cleanup remains
the Auth owner's responsibility. No claim that uninstall should revoke a reusable
account follows from the retired WASM/libSQL scenarios.

## Observed local checks

R799's first two commands passed on the frozen relevant source:

- `cargo test --locked -p brassclaw_extensions`: 116 passed, 0 failed, 0 ignored;
  log SHA-256 `36a7915e2a05167c229ff18441702e453e320ab8736ad8a4d1b68ad74e3ba0e8`.
- Strict all-target Clippy for Extensions and Composition with Composition's
  `postgres,skills-db,test-support` features: passed; log SHA-256
  `cab7a475a054e49d43ad5cb35eed7e95f55c08cb7f3d7d419eaaee9820a66b9f`.

The following architecture command was refused before execution by the disk guard
after metadata growth. Preserve that failed packet. After verified lossless
archival of closed historical programs, R805 ran only the unexecuted architecture
command: 33 passed, 0 failed, 0 ignored; log SHA-256
`1d19299a79bbdee937bb0b5cfc167492bc7ffe2ba2351786d353bf98172ef842`.
The 116 tests and strict lint were not repeated at that checkpoint.

## Native PostgreSQL acceptance

R807 successfully cross-compiled the actual Composition libtest and its worker.
Job `0bfd3690-b056-4a2d-8f52-c09db65b988b`, manifest
`3ce63d8823fc601b598e96f692dec17bfa50c95c035a4461034169e25889f721`.
The 436,733,360-byte libtest has SHA-256
`1eefe1c5577a658a0e29aea46f7b66a1aaf7f7627e5e76c5bca7258c290db6f8`;
the worker has SHA-256
`3f49b5d53584ef4ef88f3d0363f8b42aa0e7ad72e320a5164c8e1c6c7a4c33e6`.

R809 verified those exact artifacts and the captured relevant source, then ran
`extension_lifecycle::tests::native_pg_packaged_manifest_keeps_exact_validation_and_hash`
against its own temporary native PostgreSQL instance: **1 passed, 0 failed,
0 ignored**. All five canonical records survive persistence and store reopening
with their exact validation and hashes. The reader rejects missing constructor
context, edited raw bytes and forged name/version keys. Log SHA-256
`26578354296cb9b8e7bf1f240d67de881ce871b8fe0651c360d7093d29c34aed`.
No postmaster, invocation process or worker remained after normal cleanup. Both
Screens completed successfully; final notifications were accepted and received,
and their sockets ended. Full acceptance remains in
`target/validation/pr3-extension-manifest-native-r809`.

The native packet excludes explicitly recorded independent browser/Python/CI
and narrative-receipt changes. All Rust, manifests, locks, packaged Extension and
native fixture inputs remain exactly captured. It directly exercises the actual
store, rather than a mocked database or ordinary CLI removal.

## Ordinary caller and retained failed packet

The ordinary product must prove install, protected setup, removal and reinstall
through the actual API, with current credential ownership semantics. R822 supplies
that evidence below.
R795's earlier serialization product capture predates this correction and cannot
provide that evidence. R813 built the corrected product; R815 then passed all four
independent history/resource cases and completed initial install, protected manual
setup and removal. Its final reinstall returned success but the registry still
reported the package absent. The store's installation upsert filtered out the
removed row and ignored its zero affected-row count. Preserve the failed packet
`target/validation/pr3-extension-history-product-r815`, log SHA-256
`3ad35e57c5c8e6349ec7a9b468c865666b89b43888c6bf0a988dc631dfffeb17`.

The follow-up repair uses the existing paired manifest/installation operation for
explicit install, upgrade and removal compensation. PostgreSQL commits both writes
in one transaction and revives only the same tenant/extension identity. Ordinary
installation upserts retain the removed-row guard; conflicts and zero-row updates
return an error. Rejected paired writes roll back their manifest write. A native
regression covers actual removal/reinstall, stale updates, cross-tenant and
cross-extension ID conflicts and pair coherence. The follow-up local lint, native PostgreSQL and rebuilt ordinary caller
acceptance below pass.

Existing Extension/OAuth and engine/auth matrix failures remain open until their
applicable current caller paths actually pass; none are skipped or declared covered
by these checks.

## Follow-up local checks

R817 repeated only checks affected by the new PostgreSQL write/compensation change:
Extensions again passed all **116** tests, log SHA-256
`116f7cc90b5581abc6f0594b6123996025918f9475316bd861ab9bbe88ef7d2b`;
strict all-target Extensions/Composition Clippy with
`postgres,skills-db,test-support` passed, log SHA-256
`b274aa20a20cf89cf64acc984f8af9a3371f2a759c535f446237e70e0e21bd2d`.
The prior architecture result is reused because no crate dependency or owning
boundary changed. The following R818/R820 packet supplies actual native PostgreSQL acceptance;
ordinary product reinstallation is recorded separately below.

## Follow-up native lifecycle acceptance

R818 cross-compiled and verified collection of the corrected libtest and worker:
job `4a65599e-f71a-4b31-b440-11f9e9d49485`, manifest
`6cb2d479d2042eca10dca4ba6c555e498d540bd4ad4fcb1f44e174c672afe55d`.
The 432,074,384-byte libtest has SHA-256
`a3851fe6747987f7a3e3632fe99f1c531665f9b8e37cb3ab5206505668859702`;
the unchanged worker has SHA-256
`3f49b5d53584ef4ef88f3d0363f8b42aa0e7ad72e320a5164c8e1c6c7a4c33e6`.

R820 ran the complete `extension_lifecycle::tests::` module: **28 passed,
0 failed, 0 ignored**, in 8.02 seconds. This includes both actual dedicated
PostgreSQL cases: canonical manifest round-trip and transactional same-identity
reinstallation with stale-write and foreign-ID refusals, manifest rollback and
pair coherence. Existing installation, activation, trusted publication, restore,
manifest migration and removal-compensation cases also passed. Log SHA-256
`95235812ffc832388b7a65f088f62479209fa015cd614da4957cdac3e7b9e4d5`.
No postmaster, invocation process or worker remained after normal cleanup. Both
Screens returned zero, final notifications were accepted and received, and their
sockets ended. Exact source/artifact checks and results remain under
`target/validation/pr3-extension-reinstall-native-r820`.

The ordinary standalone CLI and its previously failed API case are accepted
below. The earlier four actual history/resource browser passes are reused because
the follow-up changes only Extension persistence and compensation.

## Accepted rebuilt ordinary API caller

R821 completed and verified collection of the standalone CLI, its native worker
and pgvector package. Job `1e2a4d92-4ef6-4a25-b5d5-3814c4df1c0b`, manifest
`e28f3e8b49819daf1de178e8f5a66ff51a742ba4c5ea6c888b5b05ec7a63415c`.
The 450,647,376-byte CLI has SHA-256
`dbd8cc6a55bed9a361302e3de6294d53cfea452e5cb449bb6c6b2c9713ec711f`;
the worker retains the exact SHA-256 recorded above.

R822 ran only `test_current_extension_remove_preserves_user_reusable_credential`
against that actual program and dedicated PostgreSQL: **1 passed**, zero failures
or skips, in 37.38 seconds. Actual v2 install, protected manual setup and raw-token
submission succeed; removal makes the registry report absent; reinstallation makes
it report installed again; setup then reads the same original user-reusable
credential reference. Log SHA-256
`07326abb3b65b1b6b7346c8637d8f9d6d0462f45fe94a6a4ab1411ea71853689`.
No process group or postmaster marker remained after normal cleanup. Build and
caller Screens returned zero, final notifications were accepted and received,
and their sockets ended. Full acceptance remains under
`target/validation/pr3-extension-reinstall-product-r822`.

The build capture used baseline `5bd6f70ad` plus its exact reviewed working-tree
inputs. The independently accepted history commit advanced Git metadata to
`2fd64897e` while that remote build ran. R822 records both heads, requires capture
ancestry and exact current membership, bytes and modes for all captured runtime,
asset, fixture, manifest and lock inputs; only narrative validation receipts and
three unrelated Finder/operator files are excluded. Artifact hashes are checked
before and after execution. This is explicit source equivalence, not a claim that
the captured Git head changed or that a historical program became the new build.

The normal Features matrix now includes this case without removing its existing
Extension/OAuth cases. This result preserves user-reusable ownership; it does not
certify automatic Extension-owned credential cleanup, retired hosted MCP/WASM
behavior, arbitrary historical manifest restoration or cross-worker upgrades.

## Complete PR production panic guard

Before committing the Extension packet, the unchanged production panic guard
checked the exact reviewed staged tree `ff26d9ecf7192de7afcf17aa9e7d26c3475b354f`
against actual PR merge-base `86ee91b341ae1f735510bc73bd4f12c0cd0313c8`:
passed, exit zero. The resulting Extension commit has that exact tree. Log
SHA-256 `1899e03f7b44a251b1062c30fbdd06887504727ff03c07ad2cb22d14a9e2d284`;
receipt `target/validation/pr3-extension-panic-r827/result.json`. Later narrative
validation records change no Rust input, so this full-PR guard result remains
applicable. No panic guard or suppression policy changed.
