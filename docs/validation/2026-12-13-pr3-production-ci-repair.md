# PR3 production guard and native verifier repair

The full CI run at `98f98e36ad4091f36800a7f905a85e89cc833745` exposed
three production `expect` calls, four test sidecars without their own test-only
attributes, two formatting differences and an async layout-depth overflow.
The overflow was reproduced by Linux native Composition/Chromium and macOS
native Composition jobs; it named the original own-reference verifier.

The passive reference serializers now return `SelectionContractError` instead
of panicking. Checked Pure plans retain their already validated typed submission
UUID instead of parsing it again in the getter. Test-only sidecars carry their
actual parent configuration. The existing sequential batch verifier boxes its
large per-original future; arguments, ordering, error propagation, retained bytes,
approval checks and SQL transactions are unchanged. Compiler recursion limits
and production panic checks are unchanged. The two formatting differences are
resolved.

Validation used the exact eleven reviewed Rust files over the parent above.
Local and isolated Modal compilation ran concurrently with separate caches and
locks. During the remote build and native case only `tests/e2e/` and
`.github/workflows/` were excluded from the final source comparison: these paths
are neither compiled nor read by the selected native case. Every other captured
source, embedded document, fixture/oracle and the parent HEAD remained frozen.

- R732: Skills strict lint, 17 retained-selection contract cases and 33 actual
  architecture cases passed. The wire-byte assertion uses the fallible helper.
- R737: actual Composition library code generation passed in 192.110 seconds.
  The following strict check refused before starting Cargo because the native
  volume lacked required space; this batch failure is retained, not counted as
  a successful strict run.
- R741: Composition all-target Clippy with
  `postgres,skills-db,test-support,migrate-from-libsql` and `-D warnings` passed
  in 211.960 seconds. Log SHA-256:
  `a4f3af35542c4165957511cd33d4b2979bb7195f12f24e89f98a44fbf87ad2c9`.
- R738: actual Apple Composition libtest cross-compilation, companion packaging
  and verified artifact collection passed. Job
  `64c7e582-1541-4f2d-9bdc-5ee4dc18d187`, image
  `im-qm70mVr4NTtFZgxk748qWZ`, source manifest
  `0364a75b53ec711ae65234980a53820ae0a7b77f0794c8e159d49f34e5b0e7fd`.
- R739: the collected executable ran
  `native_original_pure_upgrades_preserve_live_and_approved_originals`:
  **1 passed, 0 failed, 0 ignored**, 108.904 seconds. This exercises actual
  Source/plan/Cases/Factory/Q1/human authored v1/v2 upgrades, exact GET/own
  batches, wrong references, authoring/Q2 ACK cuts and restart without
  requalification. Its log SHA-256 is
  `2682125419e6c3b44c2c32b86636662809cddf311effd194cde5adb262576589`.
  Dedicated PostgreSQL and native worker/process groups ended normally; no
  postmaster PID files or invocation processes remained.

All three collected artifacts were independently size/hash checked before native
execution and again by its runner:

| Artifact | SHA-256 |
| --- | --- |
| Composition libtest | `04b4182bfa3713e94f9cc26c31049879dfeb09349b623cdf3d63384b5c6bcbf0` |
| Monty worker | `c827cbbe7470c429e7a6ac04aee56e7dca9d68cf83198a2cbd825fef64cf68d7` |
| Embedded pgvector | `6ddd1e53b324ac961d63e930329e959ee99ea89ad1018f68f6b2fb43b4ad0280` |

Required space was recovered under the native Cargo/session locks by retiring
exact audited optional compiler caches and losslessly archiving older completed
native test programs with their original receipts. Current programs, workers and
required evidence were retained. No symlink or acceptance-state substitution was
introduced; archived old programs require explicit canonical restoration before
future reuse. Each completed Screen run's result, accepted final notification,
actual chat receipt and socket end were checked separately.

This receipt covers the production guard/code-generation repair. It does not
claim a green full CI run. Current React/WebChat-v2 E2E migration and the genuine
Chrono/Chrono-TZ dependency-health migration remain separate outstanding checks.
