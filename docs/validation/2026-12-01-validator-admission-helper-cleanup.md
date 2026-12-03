# Validator admission helper cleanup — scoped acceptance

Step 6 Item A explicitly requests conditional removal of three redundant
helpers after checking their callers. A complete current Rust/source search
found only the private `make_and_parse_receipt_round_trip` self-test calling
`make_validator_receipt` and `parse_validator_receipt`. The default-limit input
wrapper had no caller. None supplies the unfinished complete-Q1 implementation.

Removed those helpers, their isolated self-test and their dead-code suppressions.
Also removed the suppression on `validator_review_reference`: actual production
admission and inventory review already call it. Removed the now-unused
`REVISION_LIMITS` import. No primitive, binding, component or future upgrade
implementation is deleted.

Existing connected replacements remain unchanged:

- The selected PythonCode `encode_structural_receipt` returns the receipt data.
- `recorded_receipt_results` handles actual execution and original-record reads.
- `receipt_results` checks the selected program and actual receipt fingerprint;
  `ValidatorReceiptSubject` checks original typed edges before evidence writes.
- `subject_validator_task_inputs` receives captured limits from all three
  `ValidatorInputCapture` preparation/restoration paths. No current default
  replaces the original Preparation.

Screen `b1-admission-cleanup-20261201-r37` completed successfully in 39.866 seconds.
Formatting passed. The same six-package actual-feature all-target strict Clippy
shape as r34 passed in 34.232 seconds: ProductWorkflow, MontyHost, Composition,
Engine, Skills and PG; postgres/skills-db/db-store; `-D warnings`.
Source snapshots before/after agree. The final message was accepted and received;
the actual Screen socket directory was empty afterward.

Local runner/results: `target/validation/b1-admission-cleanup-20261201-r37/`.
Strict log SHA-256:
`9918e04d631e0f934e48ecbf64c0e2a1ff3a6fecd8ffa65a5a129891854d5d61`.

This changes no active receipt grammar, execution, fingerprint or persistence
logic. Existing behavioral evidence for those paths retains its previous scope;
no duplicate native run or new runtime qualification is claimed. Complete class
Q1, phase Work/verdict, behavior and exact human Q2 remain open in B1.
