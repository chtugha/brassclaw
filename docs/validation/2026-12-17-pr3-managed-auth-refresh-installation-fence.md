# Managed Auth refresh installation fencing

Tested source: `2cce223b939fc35f5db65ffada209a1809bfde81` plus the four
Composition paths in
`$CARGO_TARGET_DIR/validation/pr3-managed-refresh-preparation-r1494/source.json`.
The frozen compiler input manifest contains 10,361 entries. This unembedded
validation document is excluded from that manifest.

The existing native Auth refresh journal now retains an account's captured
managed installation origin when admission still observes its exact prepared
public account snapshot. A stale preparation cannot backfill today's private
origin. The field stays private and survives result recording and publication;
public account/action DTOs keep their existing shape. Historical absent fields
remain unknown, without a new installation lookup or an inferred unmanaged grant.

A fresh managed admission or account-changing publication locks the captured
installation before account, journal and encrypted-source locks. Removal cannot
claim that installation until the transaction commits. Once removal is claimed,
fresh admission/publication refuses. Original readback and recording a late
issuer response remain possible. A revoked or changed account can still receive
its original Superseded journal disposition, preserving the returned outcome
without installing credentials or replaying the issuer call. A changed private
origin with an unchanged public account also refuses publication.

Five new actual PostgreSQL caller cases passed:

- `managed_refresh_admission_commits_original_before_removal_can_claim`
- `managed_refresh_publication_holds_installation_until_account_and_receipt_commit`
- `managed_refresh_retains_late_return_and_supersedes_after_revocation_during_removal`
- `managed_refresh_rejects_changed_private_origin_with_unchanged_public_account`
- `stale_refresh_preparation_does_not_backfill_current_account_origin`

The focused Linux batch passed **45 Auth/refresh/migration cases**, zero failed
or ignored: the five new cases, 22 existing refresh/custody cases, 14 Codex cases and
four filesystem-to-native migration cases. The pre-existing ignored cross-process
child helper is invoked by its selected parent rather than counted as a standalone
case or a new skip. The compiled library inventory is exactly the preceding
1,616 names plus these five cases, with none removed. The actual tests use the
native PostgreSQL and encrypted-secret owners; controlled issuer material is
boundary input, not successful external Google HTTP dispatch.

Strict `cargo clippy --offline --locked -p brassclaw_reborn_composition
--all-targets --all-features --message-format=json -- -D warnings` passed on
native macOS and Linux. The native check emitted all 36 applicable Composition
artifacts. The actual Linux test profile used optimization 1, debug information 1,
assertions and overflow checks; native unwind sections were retained.
Test-program SHA-256:
`e20cb68a12e6b7883c295e1943dadbe014b031299c8941ec1dd20580d5be3472`.

Independent acceptance verified the frozen source, actual case execution names
and summaries, retained compiler output, program/archive hashes and the native
lint evidence. Own PostgreSQL/process termination preceded temporary cleanup.
Final notification receipt, accepted delivery, exit/signal/error values and
Screen termination were checked separately. Retained receipts:
`$CARGO_TARGET_DIR/validation/pr3-managed-refresh-linux-r1495/accepted.json` and
`$CARGO_TARGET_DIR/validation/pr3-managed-refresh-native-r1494/accepted.json`.

This qualifies the managed native refresh boundary and the selected compatibility
cases. Generic account-writer fencing, private Auth-original settlement and the
public tenant-wide uninstall hook remain connected work. It does not certify
unknown historical origins as unmanaged, new owned DCR origin coverage, mixed
old/new binary writers, external Google HTTP success or full-v3 activation.
