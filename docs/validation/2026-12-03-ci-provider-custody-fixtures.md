# Provider CI fixtures aligned with existing publication and secret custody

Accepted supporting subplan 27 correction. Only test fixtures change; production
provider selection, history triggers, secret parsing and lease custody stay intact.

- The reload fixture uses the existing valid test master key. Its manually supplied
  placeholder is initially Untracked, while the actual database selection is
  Configured. Successful real reload must establish exact convergence. The
  deliberately failing publication-preparation closure now captures the new target
  through RebornProviderAdmin, instead of incorrectly using the old effective
  publication. Failure must identify that exact new target; original mutation
  reconciliation must restore equality and clear the failure. No model request or
  real issuer failure is claimed.
- The history fixture exercises TRUNCATE CASCADE inside its own rollback transaction,
  after later real foreign keys would otherwise reject plain TRUNCATE before the
  intended trigger. UPDATE, DELETE and TRUNCATE require SQLSTATE 42501 and the actual
  immutable-history message. Complete original revision rows/metadata remain equal.
  The genuine V138 upgrade/copy proof and stale-revision CAS checks remain intact.
- The settings fixture preserves an unknown external selection for operator repair,
  with unresolved desired metadata, its exact stored model and a visible valid
  catalogue. It never becomes unconfigured or marks another provider as active.
  Other roles stay coherent; genuine database failure remains unavailable. This
  follows the existing [desired/actual contract](2026-10-24-k3-desired-publication.md).
- A historical encrypted lease without record_reference cannot select the current
  credential. The legacy fixture now requires exact LeaseRevoked, unchanged old
  ciphertext, explicit authenticated revocation and an empty lease list. Only an
  explicitly new lease may select/consume the already migrated credential. Existing
  owner/AAD isolation, wrong-key rejection, rollback, migration/read-only-reference
  and deletion checks remain. No reference is retrofitted onto an old envelope.

## Actual Modal/native acceptance for the first three fixtures

R200 Composition strict Clippy: --locked, postgres,skills-db,test-support,
--all-targets, -D warnings; 38.458 s, exit 0. Log SHA-256:
`cb24576ec4651614053de707b629da740a8157a5ef9d45adc3dcf9457f708dbb`.

R201 actual Apple libtest/normal-worker build and verified collection pass:
job `744d61c5-085a-492d-a16c-019b93d4b836`, image `im-qm70mVr4NTtFZgxk748qWZ`,
Rust 1.98.1, eight CPUs/32 GiB, provider boundary 5400 s, automatic retries zero.
R202 preserves the complete admitted immutable source, based on 7b066de69b93bd0c5ec651a17fb543dc850d30a0
plus the reviewed fixture changes. Manifest:
`ca19af9d94ada80fe8c66569caddde9f2e0ddcaf337ad751f994642fe7de4595`.
Executable: `2a68cea005f0cc2879d1a56cdb5236fcf7feeb1354917b1fdb1285c997010c5e`.
Worker: `80a285ddb7b291ef12af850b00a6dcd6981f3312966bf8532312a15e119f0d4d`.

R203 executes all three exact native PostgreSQL cases on macOS, one passed and
zero failed/ignored each:

| Exact suffix | Seconds | Case log SHA-256 |
| --- | ---: | --- |
| `native_provider_revision_history_fences_stale_reactivation` | 3.140 | `94f73817501d84ee59233da89fab8ebd8d9a7b07640f4740ae5c2467a41b7c5e` |
| `native_provider_settings_view_is_coherent_and_resolves_aliases` | 2.050 | `0768e05e4ff535cb366fb4ad7a386c0e40e1de3d453fa04b78b2f10da58209a6` |
| `native_provider_reload_failure_captured_and_reconciled_via_mutation` | 2.433 | `cf6afd8c04b8fbd0e0952ca2dd2a0cef5af9d23c994b1c1aaba15ccb043061f7` |

## Local acceptance for the historical lease fixture

R207 uses the configured canonical local target, permanent Cargo lock and four
jobs with Rust 1.100. Strict actual-feature/all-target Composition Clippy passes
in 11.767 s; log `a01c5f1b881f08a66a1afc1ceaee5eb2053557c0cfd2cdb58d8607c43425d537`.
The real libtest build passes in 462.370 s, without compiler warnings/errors;
log `93a09b95b8d2d0e5177c78206d6d8a15f1919c38137e6884dd673b78a60a1545`.
The complete admitted source manifest SHA-256 is
`afba5759b80024cc5b3d8fbd57ee9499d65c29c0b152499147086b80c2b0cc4c`.
Its executable is `b4dcf89eb2846f36a6d19e685ae820aad36676a6751eaa21847582e920ba83d7`.

`native_pg_secret_owner_keys_and_authenticated_legacy_upgrade` passes one actual
native PG test, zero failed/ignored, in 3.243 s; log
`45d62cd843f43c4cd7b9b25dbba87453ebfc0bafba3689ecbe09627c4fce8e4b`.
The R203 function bodies and production implementation are unchanged by this
additional test-only lease correction; their scoped results remain applicable.
The complete final fixture source is compiled and linted by R207. Runtime evidence
uses a verified immutable source and executable; no alternate Cargo checkout or
simulated database supplies acceptance.

All owned PG instances stop orderly, with no remaining owned processes or
postmaster files. Screen final notifications were received and their exact socket
sessions ended. Source/artifacts are checked before/after. Evidence is under
target/validation/ci-provider-fixtures-strict-20261203-r200/,
ci-provider-fixtures-snapshot-20261203-r202/, ci-provider-fixtures-native-20261203-r203/
and ci-provider-legacy-native-20261203-r207/. Retired obsolete test/debug cache
objects retain their exact verified test image on SSDE; no product artifact was
removed and no active process/file was touched.

The original full CI failures remain recorded under subplan 27. This scoped
acceptance is not a full hosted pass or general provider/SSO/lease qualification.
The independent captured-policy L01 failure is still reproduced at R208 with
HTTP 503 and clean owned resources; it is not fixed or weakened here. Complete
Q1/behavior/Q2, remaining CI/dependency/E2E gates and all Bob plans remain open.
