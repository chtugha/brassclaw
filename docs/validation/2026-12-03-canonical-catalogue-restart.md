# Canonical Catalogue checking graph on restart

Scoped acceptance on `89bf9f239a7e0517ae2fca698a525a34ea300c2b` plus the
reviewed `bootstrap_catalogue_workflow.rs`, Changelog and subplan-27 changes.

The canonical Catalogue checking graph was loaded against the current admission
policy before the existing shipped-transfer branch. A later acknowledged
component-count cap of one therefore blocked restart even though the retained
canonical graph and its shipped validation remained valid. Within the existing
installation-transfer scope only, this private canonical constructor now uses
the same packaged graph profile as the other shipped readers. Explicit
development qualification keeps its captured policy.

The caller still constructs the graph from canonical definitions; exact bytes,
topology, mandatory rules/exports, checker prerequisites, immutable retention
and transfer verification remain required. No authored label selects this path,
no admission limit is increased, and no Tool permission is granted. Snapshot
errors now identify their owning stage without exposing private data.

## Evidence

- R402: relevant five-package all-target strict Clippy, same relevant features
  and profile, `-D warnings`, exit 0 in 19.7426 seconds. Receipt
  `target/validation/b1-canonical-restart-strict-20261203-r402/result.json`;
  log `b752f360166f83e53ed198472302eabc4729fb7c3ef232796aec81e3a57eee3f`.
- R403: Modal Apple libtest build, job
  `292bf41c-1ff6-407c-803f-e869a095c9c3`, app
  `ap-X03Eo1mOuRwglAfbRVpHc5`, exit 0 in 551.6311 seconds, collection verified.
  Source manifest
  `4c53b53469498c0b89c929a19a1df9cd5587f6be5355b6bd41a0d077056f6e9f`;
  image `im-qm70mVr4NTtFZgxk748qWZ`, Rust 1.98.1,
  `aarch64-apple-darwin`, SDK 26.5, deployment 14.0.
  Test artifact `2e003f608ecce4f45799d5af4cf304fb52380bfc6c8584dc022508e3cd416b64`;
  normal worker `1d17b1e4eaf416b3e1a3c8aa115caab99d77129cb09a96ea6967ce4e7aea762e`;
  pgvector `6ddd1e53b324ac961d63e930329e959ee99ea89ad1018f68f6b2fb43b4ad0280`.
- R404: complete exact
  `native_catalogue_routing_choices_survive_restart_and_reactivation`, one
  passed, zero failed/ignored, 100.3423 seconds. Actual historical-format
  restoration, later acknowledged graph-count reduction, full runtime restart,
  provider-free execution, unavailable model-role refusal and original pins.
  Receipt `target/validation/b1-canonical-restart-native-20261203-r404/result.json`;
  log `84658b4dbbe6d8deb35b5b30160002b454338b9b740f3ebb685e8fd0388cbcd9`.
- R405: exact
  `native_k01_real_streamed_batches_keep_complete_membership_and_original_limits`,
  one passed, zero failed/ignored, 30.7756 seconds. Actual complete 5001-revision
  graph survives under its original explicit policy after a reduction; the
  tighter newly captured policy refuses it, and missing/duplicate membership is
  still rejected. Receipt
  `target/validation/b1-canonical-graph-guard-20261203-r405/result.json`;
  log `8cd4a2312b5d238c4aba01fc547233126c72d7936acc9aa4760f42e25db01c4b`.

The native groups ran concurrently with full source/artifact verification before
and after, ordinary retained workers and separate owned temporary PostgreSQL.
Both report no remaining postmasters/processes. All final notifications were
actually received and accepted, with sessions confirmed ended. Rustfmt and
whitespace review passed. R406 removed only the two superseded compiler graphs
after their R402 successors passed, keeping current artifacts, source and evidence.

R389's previous restart failure remains recorded in the catalogue/MCP receipt;
the corrected real case now passes. Its separate 9000-template activation failure
still needs diagnosis. This does not certify cross-version native-artifact
restoration, complete Q1, full CI, all Bob plans or Main/release acceptance.
