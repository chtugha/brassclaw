# PR classification: missing labels and complete inputs

The observed base-branch classification run 46737608986, job 142965653386,
failed because `size: XL` did not exist. The existing label taxonomy remains
in `.github/scripts/create-labels.sh`; the classifier now invokes that owner in
classification-only, missing-only mode. Existing label colours/descriptions are
preserved. The manual explicit bootstrap retains its existing metadata-refresh
mode. No branch protection, credentials or repository permissions changed.

The classifier reads every file page before mutation and checks the total against
the PR's declared file count. Size is calculated over all pages together with the
existing documentation/test exclusions. Incomplete contributor search results,
API failures and malformed file metadata are errors, never a fabricated new
contributor classification. A desired label is added before old dimension labels
are removed. Removal errors remain visible; `risk: manual` and unrelated labels
are preserved. An uncertain label creation is resolved by original readback,
without repeating the create request. GitHub offers no atomic transaction across
these classification operations; the script does not claim one.

The write-token workflow checks out the event's trusted **base SHA**, retaining
`pull_request_target` and disabled persisted Git credentials. It never executes
the untrusted PR head with that token. Consequently these script changes are not
used by the hosted classification workflow until they reach its trusted base.

## Actual checks

- Bash 3.2 syntax validation passes for both script owners.
- Ten regression tests execute the actual Bash owners and jq filters against a
  controlled `gh` command boundary. They cover complete pagination/exclusions,
  existing operator metadata, missing labels, sticky manual risk, failed/incomplete
  metadata before writes, malformed/partial file lists, failed adds/removals,
  uncertain creation with committed readback, absent readback and invalid targets.
  These tests make no network calls and confer no hosted-CI acceptance.
- Screen `ci-label-bootstrap-20261201-r138` ran those tests and the reviewed
  missing-only classification bootstrap against `chtugha/brassclaw`: exit 0,
  15.89 seconds. All 13 missing classification labels were created; full before/
  after API readback proves every existing label unchanged. No PR was edited,
  no CI run restarted and no protection changed. The final message was received
  and the Screen socket ended.
- Evidence: `target/validation/ci-label-bootstrap-20261201-r138/` retains the
  exact runner, source digests, test/bootstrap logs and API snapshots. The later
  bootstrap comment/final-message clarification changes no API operation.

The regression suite is attached to the existing Linux/macOS installer/support
job. No Rust rebuild is needed for these independent shell/CI changes. Required
Code Style dependency-health and full Bob/runtime gates remain separate.

API basis: [GitHub label creation](https://docs.github.com/en/rest/issues/labels)
supports the existing pull-requests-write permission; [the gh create command](https://cli.github.com/manual/gh_label_create)
documents that `--force` updates existing label metadata. CI intentionally omits
that flag.
