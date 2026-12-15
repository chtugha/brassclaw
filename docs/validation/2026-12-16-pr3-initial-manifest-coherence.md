# Initial installation-manifest coherence

Source parent: `626da809e8fa9c3dd75659bf21483dc57e4d5355`, with the five
reviewed Extensions/native Auth paths admitted by R1279 and R1280. This receipt
is ordinary validation documentation, outside the embedded runtime references.

A bundled manifest upgrade retains the installation generation. A generation
check alone therefore cannot establish that a NEW credential requirement belongs
to the same installed manifest selected before waiting. The existing installation
owner now exposes an initial-admission guard that locks and validates the original
row, separately checks removal custody, and compares the selected manifest.
Native manual setup uses it in the SAME transaction before flow, interaction,
account or private metadata locks. No transaction spans issuer/network I/O.

Already accepted originals retain their generation and exact usage. Original
readback remains first; same-generation upgrades do not rewrite or invalidate
those originals. Fresh raw publication still uses its retained generation fence.
No serialized private original, approval, authority or database schema changes.

macOS R1280 independently accepted 38 actual cases with no failures or ignores:
five PostgreSQL 16 guard cases, including the actual canonical manifest migration
waiting race, and 33 Architecture cases through unchanged retained Architecture
programs reading the current canonical source. The guard executable was rebuilt
for the actual admitted source with opt-level 1, debug information, assertions,
overflow checks and native unwind tables. Strict all-target/all-feature Extensions
and Architecture Clippy passed. Previous 119 unrelated Extension case results
remain attributed to R1265 and were not rerun here.

Linux R1279 independently accepted eleven current cases, all passed with no
failures or ignores: six managed Auth cases, including initial mismatched/missing
manifest refusal and original recovery after same-generation replacement, and
five existing setup/raw/held-COMMIT custody regressions. Strict Composition and
Extensions all-target/all-feature Clippy passed. The one actual all-feature
Composition library retained opt-level 1, debug information, assertions, overflow
checks and native unwind tables. The prior 194 Auth passes and one existing
ignored helper retain historical attribution; they are not counted as current
execution or blanket current applicability for this changed Auth owner.

macOS independent acceptance verified all 10,338 source entries, byte/mode/link
identity, executable hashes and actual schedules, twenty preserved pre-build
programs, ten settled child groups and fixture process end before cleanup.
Linux independent acceptance checked the same 10,338 source entries, byte/mode/link
identity and base snapshot, two actual retained program copies, one preserved
pre-build program, 568 runtime-reference inputs and seventeen settled execution
groups. Own temporary fixtures were absent after confirmed process end. Both
final notifications were accepted and actually received; both Screen sessions
ended before acceptance and source changes.

Evidence is retained under `/Users/ollama/brassclaw-target/validation/` in
`pr3-manual-initial-manifest-native-r1280/accepted.json` and Linux
`pr3-manual-initial-manifest-linux-r1279/`. Remote admitted sources and actual
programs belong to the existing authorized test root, `source-r1279` and
`evidence-r1279`, with its accepted `source-r1276` base preserved unchanged.

This qualifies a native initial-admission prerequisite only. The public Native
Extension selector/factory connection remains an unapplied candidate. Public
OAuth/DCR writers, late issuer-result custody and tenant-wide irreversible
uninstall remain open; filesystem managed publication and complete CI acceptance
are not established.
