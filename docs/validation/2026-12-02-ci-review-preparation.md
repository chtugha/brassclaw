# Retained review preparation fixture correction

Accepted scope: the existing full-subject refusal and retained model-binding
preparation/restoration tests. Their old three-step private workflow lacked the
required receipt declaration. Production coverage correctly refused it.

Both actual fixtures now stage the canonical class-22 receipt encoder from
`structural_validator_recipe_drafts`, retain its exact component reference, bind
all three original typed results and declare its fourth step/export/coverage.
There is no copied fake encoder, relaxed coverage, execution or approval grant.
The partial single-class preparation still cannot validate the joint Skill/code
subject. Original model bindings and strict forged-binding refusal remain tested.

R148 strict all-target Clippy (`postgres,skills-db,test-support`, `--locked`,
`-D warnings`) passed in 14.542s. Its actual local
Composition libtest compilation passed in 274.936s.
The first native run then failed because the evidence runner copied the binary
without its adjacent packaged worker; this was a harness failure, not a pass.

R151 reuses that exact test executable, SHA-256
`6825d4e8b14d1792a8dd29477b6d582b3f3130e4d46d62de5e9ca4a9f1923547`, without another Cargo build. It supplies
the actual collected normal worker from Modal job
`85d0e32e-1b7a-4f0f-a0de-aed7c47fabac`, SHA-256
`80a285ddb7b291ef12af850b00a6dcd6981f3312966bf8532312a15e119f0d4d`. Both actual native PG cases pass, each
one passed, zero failed/ignored:

- full-subject refusal: 2.452s, log
  `3c3ccac6fa57772ca9c32ead0def23e3ca496d9feaeca24143111c21fa395cc8`;
- six original model-input selections, restoration and forged-binding refusals:
  4.652s, log
  `f2f015c336af974da35e28c6f5aa4590ad4a01bf5a5666869e65f090f78343f7`.

Source membership/content and executable/worker digests are checked before/after;
foreign DB URLs are removed; the dedicated temporary PG fixtures shut down with
no remaining owned process/postmaster file. Final Screen notifications arrived
and sessions ended. Evidence is in
`target/validation/ci-review-preparation-native-20261202-r148/` and
`target/validation/ci-review-preparation-native-20261202-r151/`.

This closes these two CI fixture corrections only. Complete Q1, authored approval,
all-platform and full-hosted/Bob acceptance remain open.
