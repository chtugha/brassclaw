# PR3 registered Time and daily-log timezone consumers

This continues the checked Common timezone migration. The existing Time
primitive and memory daily-log writer reuse `ValidTimezone` and its immutable
packaged TZif definitions. Host Runtime no longer directly depends on
`chrono-tz`; Chrono still owns UTC values, timestamp parsing and formatting in
this bounded change. Resource calendar periods and the remaining workspace
Chrono dependencies are separate open work. This does not resolve the entire
dependency advisory gate or establish full-product acceptance.

The registered Time caller keeps case-sensitive, untrimmed zone names and alias
identity. Numeric offsets and `%Z` designations come from the timezone selected
for the actual instant; escaped `%%Z`, numeric formatting and fallible invalid
directive handling remain intact. Local parsing accepts exactly one normal
instant. Folds, skipped times and absent results remain typed input failures;
earliest/latest transition guesses are not used. Checked Chrono offset
arithmetic preserves its existing leap-nanosecond representation. Conversion
checks the representable local-date bounds before formatting, so an input at a
UTC range edge returns an input failure without poisoning the runtime.

Daily-log filenames use the same zone resolver and checked local projection.
Their UTC default and existing handling of absent/non-string fields remain.
Actual memory caller tests write through the scoped in-memory filesystem and
read the dated document back. The date assertion allows only the dates observed
immediately before and after the write, including a midnight crossing.

R1134 used the normal native test profile (`opt-level=1`, debug assertions and
overflow checks enabled), the actual `first_party_builtin_tools` program and
all ten selected Time/daily-log cases: **10 passed, 0 failed, 0 ignored**.
Strict Clippy for the Host Runtime library and actual caller target passed;
workspace formatting passed. Runtime was 133.775 seconds. The source inputs,
actual test program and protected prior Composition/worker programs were
verified unchanged after the checks. The old caller executable was retained in
a hash-verified gzip archive before Cargo replaced any slot. Final Screen exit
was zero, the notification was accepted and actually received, and the session
ended in its recorded socket directory.

- Native result: `/Users/ollama/brassclaw-target/pr3-host-timezone-native-r1134/result.json`
- Native program SHA-256: `dc848f5c046266dfa87fce8c5821768e7cde391ec4e64fee717e8e472037dcce`

R1135 built the same five changed source inputs and the same Common ancestor on
Linux with the default test profile. The actual registered caller program ran
the same ten cases: **10 passed, 0 failed, 0 ignored**. Strict library/caller
Clippy, the actual architecture suite, final source verification and artifact
retention all passed. The private workflow completed successfully. Its final
Screen exit was zero; the notification was accepted and actually received;
the recorded session ended.

- [Linux qualification run](https://github.com/chtugha/brassclaw/actions/runs/49390646756)
- Linux program SHA-256: `b5251342189d228cd420b6b702d6d110e99d2011c9fe3f994f94588d1b0211b9`
- Local exact report: `target/validation/pr3-host-timezone-linux-r1135/verified-remote-result.json`

The private Linux qualification workflow/helper are not PR source changes.
Existing test assertions remain; five caller tests were added for named-zone
formatting, gaps/folds/name rejection, leap/extended years, range-edge failure
recovery and actual dated memory writes. No test timeout or resource-policy
threshold was relaxed.
