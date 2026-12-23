# Monty datetime boundary keys

Reviewed against parent `c4e80317e7badc0fc1a0e062386ca012c06c106b`.
Code patch SHA-256:
`53f50a03b6eb8caf4189e9e609e3425206e46549d238138f5ac864784eb1f558`.

`monty-types` now calculates the datetime boundary carrier's local and UTC
comparison/hash keys with integer proleptic Gregorian arithmetic. Its public
fields, serialization, equality/hash consumers and invalid-value fallback remain
unchanged. The calculation preserves the previous raw year range
(-262143 through 262142), represented leap seconds and offset overflow refusal;
Python's narrower input validation remains separate.

Two distinct real library regression tests passed on macOS and Linux, with zero
failed or ignored cases. The differential case checks 1,330,560 explicit carrier
combinations per platform against the actual previous Chrono implementation,
including negative years, Gregorian leap rules, range boundaries, malformed
components, represented leap seconds and extreme offsets. The second case checks
offset aliases, equality/hash agreement, naive/aware distinction and unchanged
JSON round trips. These are boundary carrier tests, not complete interpreter or
worker acceptance.

Both platforms also passed strict `monty-types` all-target Clippy. Initial Clippy
reported a redundant test-only clone. Removing the two struct-update clones
copies the same remaining `Copy` fields; their non-Copy field is explicitly
replaced. The exact inverse matches the executed test source. Those actual test
results retain their original source/program attribution; only lint was rerun.
Both test programs used Rust 1.98.0, optimization level 1, debug information,
debug assertions, overflow checks and unwind sections.

Evidence: `pr3-calendar-carrier-r1329/accepted.json` in the canonical native
target's validation directory. Native test program SHA-256:
`9ba224c8b40942813dd490201eda40608906c5203e5785ff23436b7c60b83329`;
Linux: `d7201230b36a69ce8f50883e597a107e84122f5810210b0e2282936fd4ac0fa5`.
The final frozen input contains 10,349 entries. Both actual test runs, corrected
lint results, original logs, source correction and retained programs were
independently checked. All five associated Screens ended and their actual final
notifications were received. One Linux lint attempt stopped at the disk gate
before Cargo; only inactive `monty-types` incremental cache was then removed
under the target lock, preserving verified executable evidence and source.

Chrono remains in the interpreter calendar/clock, public Timestamp/SQL and other
consumers. This change does not resolve RUSTSEC-2026-0543, replace interpreter
calendar storage, prove checkpoint migration or establish whole-product CI
acceptance. The original published-head CI continues independently.
