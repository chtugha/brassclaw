# Calendar original portability prerequisite

R1308 captures an actual idle Monty Repl original on native macOS; R1309 loads
that exact original on Linux. Both runs completed successfully and were
independently accepted after actual final notifications and Screen session end.
This is retained compatibility evidence before a future calendar replacement.

The actual Repl corpus contains 22 legal Python date/time/datetime keys and
19 distinct dictionary/set keys, including fold aliases, fixed UTC-offset
aliases, boundary dates and UTC year crossings. Dump/load/reencoding is byte
identical; actual lookups of the retained dictionary/set keys succeed on both
platforms. The BC05 fixture is 13,499 bytes, SHA-256
`8b5e5dbc41a299f5a3ea70c7529b27675dd2ca8aa9c575760042f3e29a9cc5b2`.

R1308's parent is `6d9311127f8ee2497f6ed5e32f8dcc33ec9733b1`, with the
then-present installed-Google candidate captured in its complete 10,343-entry
source manifest. It actually builds normal Monty/Monty-types libraries with
Rust 1.98.1: opt-level 1, debug information level 1, assertions, overflow checks
and unwind support. Its generator executable is retained with SHA-256
`b11fbe5e7100081c341ae910e927269ecc7a4df0c74bb412e89d430741b02cbc`.

R1309's parent is `be6efcaec9c5b1031f0547c5fda0aca525c5fdb7`. Its actual
normal libraries retain their R1304 build attribution; no Cargo rebuild is
claimed. The dedicated restorer is compiled with Rust 1.98.0 and the same
profile properties, then executes the transferred fixture. Its executable is
retained with SHA-256
`e371218d902eeaf206b975feeca413d6bafc6e94b8403fd46f6b30d35c2b5327`.
Both runs retain complete source manifests, actual library/program identities,
runners, outputs and separate acceptance records under
`/Users/ollama/brassclaw-target/validation/pr3-calendar-original-native-r1308/`
and `pr3-calendar-original-linux-r1309/`.

Existing calendar storage still uses Chrono. This legal fixed-offset corpus
does not cover every accepted raw out-of-range, leap or malformed serde carrier,
IANA-zone behavior, suspended-task recovery, public Timestamp/SQL migration,
worker execution or dependency-advisory remediation. The
[integer-duration change](2026-12-16-pr3-integer-duration-storage.md) has its
separate implementation and execution scope. No historical lost executable is
claimed restored, and this receipt adds no new execution claim.
