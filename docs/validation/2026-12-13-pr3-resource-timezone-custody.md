# PR3 calendar timezone data and retained budget custody

Resources calendar periods now reuse the Common immutable packaged TZif
definitions. The unused Root dependency and final Resources `chrono-tz`
dependency are removed. Offline full dependency resolution removed only the
now-unused `chrono-tz 0.10.4`, `phf 0.12.1` and `phf_shared 0.12.1` packages;
no unrelated versions changed. Chrono remains in the workspace, so its separate
unmaintained advisory remains open. This is not a successful whole cargo-deny
gate or complete UTC migration.

`BudgetPeriod::Calendar.tz` now takes Common `ValidTimezone`; its persisted
JSON shape, exact timezone names and units remain. The calendar deserializer
keeps case-sensitive, untrimmed names. Tests round-trip all 597 previously
accepted names. Existing persisted UTC anchors, spent balances, active holds
and immutable reservation receipts retain their formats and meaning.

`period_bounds` now returns `Result<_, ResourceError>`. Callers must handle a
failed timezone lookup or an unrepresentable date before changing a budget.
The shared governor resolves the next window before clearing spent usage or
replacing limits/anchors. Admission, reconciliation, release and status methods
propagate failure through the existing sanitized fail-closed error contract.
The two existing infallible in-memory tally readers retain the current balance
and log the sanitized error; they do not authorize work.

The calendar owner retains its existing actual-midnight-gap fallback and
earliest-normal-instant fold behavior. It distinguishes an actual skipped
midnight from parser, missing-transition or representable-range failures.
The Time primitive's distinct local-input contract still rejects gaps/folds.
Normal DST windows, week/month boundaries and year rollover remain in the
calendar owner. No new workflow primitive, SQL schema or approval service is
introduced.

Native R1138 ran the complete actual Resources library and governor caller
targets with the normal test profile: **48 library tests and 65 governor tests
passed, with zero failures or ignored tests**. Strict all-target Resources
Clippy, the actual architecture suite and formatting passed. The new shared
caller contract spends seven units, retains a two-unit hold, moves its clock
to an unrepresentable next-period boundary and verifies that failed cap edits,
admission, reconciliation, release and inspection preserve the original cap,
spent balance, hold and reported window. Returning to the original clock
retains quota denial and allows the original hold to be released once. It ran
against both in-memory and actual file persistence.

- Native result: `/Users/ollama/brassclaw-target/pr3-resource-timezone-native-r1138/result.json`
- Library program SHA-256: `4d77787ef110771a60213f3acf9d70db2bc2f755d9b3376d059323745d153ebf`
- Governor program SHA-256: `e5a16645df56f567e9a2e2f00039cac9dc3adde45cfa20ad0dd901c6d5620700`
- Linux R1139: [run 49392898953](https://github.com/chtugha/brassclaw/actions/runs/49392898953), exact private candidate `996c6b98513727e8879f1770bd02a9e0e9ad1126` based on `e822eb4fa0ad35a71c9b3ae9749bceeff01e4592`.
- Linux Composition program SHA-256: `16da459fcba0894fdb4ac8183f8bbe6c16ef1c296fe2d65a6367aa8f5e72ddac`
- Linux worker SHA-256: `8d0f190e46494fa8854619a182e4c67ef8e5bcaf401cee29e6de3f8dcd763d68`

Linux ran the same complete 48 library and 65 governor tests, plus all five
actual PostgreSQL resource modes: live captured store deadlines through owner
shutdown; read-only status versus real rollover writes; cap edits and expired
ledgers; atomic aggregate representation; and the new calendar-boundary failure
contract. Each PostgreSQL case passed with zero ignored cases and its dedicated
process group, cluster processes and postmaster files absent after completion.
Strict Composition library/test Clippy, Resources all-target Clippy and the
actual architecture suite passed. Final source identities remained unchanged;
actual programs and diagnostics were retained by the workflow artifact. The
local remote-monitor Screen exited zero, its notification was accepted and
actually received, and its session ended in the recorded socket directory.

The eight production/test input hashes agree between the frozen Root Resources
candidate and the qualified private Linux commit. The private workflow/helper
are qualification machinery, not changes to the PR workflow. The subsequent
Identity clock and Windows clipboard lock edits are separate work packages and
are excluded from this Resources commit.

R1136 failed before compilation because the first manual lock edit retained two
orphan PHF packages. Full offline metadata resolution removed precisely those
orphans. R1137 compiled the production library but the new caller fixture
incorrectly assumed `AccountSnapshot` was serializable. The fixture was corrected
to compare its actual account, limits and ledger fields; production types were
not expanded for the test. Both failed attempts retain their logs and exit
status and are not represented as passing checks.

R1138 source/program identities were verified unchanged after all checks.
Required old executable evidence was retained in verified gzip archives;
protected Composition/worker programs remained unchanged. The final Screen
exit was zero, its notification was accepted and actually received, and its
recorded session ended. Native free space at each completed command remained
above the unchanged native floor. No broad cache cleanup was performed.
