# Original Pure policy and shipped-transfer fixtures

Scoped acceptance on `23082839dcfcd56b93c95505a8834b18f0b28c49` plus the
reviewed `original_pure_case_tests.rs` and subplan-27 changes. No production
policy, approval, readiness implementation, deadline or limit changed.

The live-policy fixture now uses the actual revisioned instance-settings CAS
owner to disable and restore the Tool, preserving its original limits. Both
before and after restoration the denied original has exactly one answered
attempt with `retained_tool_authorization`, its original case/Work, and zero
candidate executions, observations or settlements. A new independent case
succeeds after restoration; the denied original is never replayed.

The installation fixture now verifies the current shipped-validation contract:
the exact retained harness has provisioning-origin Q1 and behavior transfer
records with `installation_execution=false`, and installation creates zero
Monty task admissions. Technical catalogue readiness does not grant permission.
An actual submitted case is refused by live policy with the same exact journal
and no-effects assertions, while a new independent Source original succeeds
and the Tool remains disabled.

## Applicable evidence

- R380: same five-package, relevant-feature all-target strict Clippy batch,
  `-D warnings`, exit 0 in 17.3395 seconds. Receipt:
  `target/validation/b1-pure-policy-strict-20261203-r380/result.json`;
  log SHA-256 `af46d7d987116f0916ccd83bf7b7f65d066809d0f99e40f5f09131ce8035714f`.
- R381: actual Modal Apple libtest build, job
  `caeeadac-c1b0-41e6-a647-1da829a266be`, app
  `ap-BtJfft7kKpFuyoBbwnXw7H`, exit 0; collection verified. Source manifest
  `3ed086b0426600dc4c7e5bd82805e6fc0e426d9c1f62bbbe54ea7afb57526d61`.
  Rust 1.98.1, target `aarch64-apple-darwin`, SDK 26.5, deployment 14.0,
  image `im-qm70mVr4NTtFZgxk748qWZ`; remote build 630.2386 seconds.
  Libtest SHA-256
  `84421fc45305d1630e1e47bf7b6e87bde35fa2fa4da3b7b56b67247773a8ed93`;
  ordinary worker
  `1d17b1e4eaf416b3e1a3c8aa115caab99d77129cb09a96ea6967ce4e7aea762e`;
  embedded pgvector
  `6ddd1e53b324ac961d63e930329e959ee99ea89ad1018f68f6b2fb43b4ad0280`.
- R382: exact
  `native_original_pure_case_uses_its_own_live_policy_and_does_not_inherit_parser_allow`,
  one passed, zero failed/ignored, 45.4999 seconds. Receipt:
  `target/validation/b1-pure-live-policy-20261203-r382/result.json`;
  log `b3ac512f0bd629e51268bba0b0ae51f754a2f05cb70b6581c983507ff26b964e`.
- R383: exact
  `native_original_pure_case_shipped_transfer_retains_live_block_without_blocking_source_work`,
  one passed, zero failed/ignored, 44.0539 seconds. Receipt:
  `target/validation/b1-pure-shipped-policy-20261203-r383/result.json`;
  log `f5c3eacf55887a710951077aeb016804a7b53a8062c8b1463397d3625d825b91`.

Both native groups ran concurrently with full source and artifact verification
before and after, real retained workers, and separate owned temporary PostgreSQL
instances. Both report no remaining postmasters/processes. All three final Screen
notifications were actually received, accepted, and their sessions confirmed
absent from `/private/tmp/screen-sockets-501`. Whitespace review passed.

R384 necessarily retired only superseded optional compiler caches after the disk
threshold was reached; binaries, runtime inputs, current lint caches, permanent
locks and validation receipts were retained. No build was restarted or silently
retried. This closes only these two fixtures. Remaining subplan-27 CI clusters,
B1 approval/profile work, B2/B3 and Main/release gates remain open.
