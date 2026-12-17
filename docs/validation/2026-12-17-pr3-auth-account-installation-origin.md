# Native Auth account installation origin

Tested source: `a8f62bd371fff30f36fa59c2b1f2d873e5dd4226` plus the eight
Composition paths recorded in
`$CARGO_TARGET_DIR/validation/pr3-account-origin-review-r1479/source-review.json`.
The frozen full input manifest contains 10,360 entries, including the new private
module and both changed caller test modules. Validation documents are unembedded
evidence and were excluded from compiler input capture.

Native Auth now retains the original tenant, installation ID, generation and
extension ID when an ExtensionOwned account is published through an already
captured managed setup. This private storage envelope is not a public account
field, a new installation selector or an authority grant. Existing unselected
operations keep unknown provenance; a matching current installation cannot
backfill their original selection.

Generic account updates, callback publication, refresh writes and lifecycle
cleanup retain the named origin and cleanup-custody fields. Ordinary account
fields are replaced rather than merged with the old whole document, so stale
secret fields are not retained accidentally. Completed original readback keeps
its historical result without republishing account material.

Four new actual PostgreSQL caller cases passed:

- `owned_manual_publication_retains_installation_origin_through_status_and_cleanup`
- `unselected_owned_manual_original_remains_unknown_and_keeps_its_historical_result`
- `installed_owned_google_callback_records_captured_account_origin`
- `unselected_owned_google_original_remains_unknown_and_keeps_its_historical_result`

The focused Linux batch passed **108 actual Auth/lifecycle cases**, zero failed
or ignored. This includes six existing filesystem cleanup cases, native
PostgreSQL custody/Manual/OAuth/refresh consumers and managed DCR compatibility
cases. One pre-existing ignored cross-process child helper is invoked by its
selected parent through the private fixture; it is not run as a standalone case
or counted as a new skip. The compiled library inventory is exactly the preceding
1,612 names plus the four new cases, with no case removed.

Strict `cargo clippy --offline --locked -p brassclaw_reborn_composition
--all-targets --all-features --message-format=json -- -D warnings` passed on
native macOS and Linux. The actual Linux test profile used optimization 1,
debug information 1, assertions and overflow checks, with native unwind sections
retained. The PostgreSQL fixture uses the actual selected embedded 16.16.0 build.
Test-program SHA-256:
`7ed72606157cb2f1264b30831198a1431bce578bcf62b243cd2e3a7543591210`.

Independent acceptance verified exact source identities, all emitted case names
and summaries, retained compiler output, program/archive hashes and native lint
evidence. Own PostgreSQL/process termination was confirmed before temporary
cleanup. Final notification receipt, accepted delivery, exit/signal/error data
and Screen termination were checked separately. Retained receipt:
`$CARGO_TARGET_DIR/validation/pr3-account-origin-linux-r1481/accepted.json`;
native lint: `$CARGO_TARGET_DIR/validation/pr3-account-origin-native-r1471/accepted.json`.
Interrupted compilation and helper-only failures remain recorded; the successful
compiled program was reused rather than rebuilt for helper corrections.

This establishes private origin recording and preservation, with actual owned
Manual/Google publication and historical-operation compatibility. It does not
qualify a new owned DCR origin path, generic/refresh installation fencing,
private Auth-original settlement, public tenant-wide uninstall, successful
external Google HTTP dispatch or full-v3 activation. Those remain connected work.
