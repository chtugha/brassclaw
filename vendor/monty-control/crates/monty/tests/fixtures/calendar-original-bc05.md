# Original calendar interpreter dump

`calendar-original-bc05.cbor` is actual idle-session output captured on
2026-12-16 before the boundary calendar and clock changes. The accepted native
R1308 receipt identifies parent `6d9311127f8ee2497f6ed5e32f8dcc33ec9733b1`
and all 10,343 actual unchanged source inputs. Independent Linux R1309 restored
the exact original, re-encoded it byte for byte and executed its retained lookup
function against the actual original Monty libraries.

The fixture is 13,499 bytes, SHA-256
`8b5e5dbc41a299f5a3ea70c7529b27675dd2ca8aa9c575760042f3e29a9cc5b2`.
Original generator source SHA-256:
`54055e68311872e15fbc685d31b6bef6f7f8b7cdd591e9460e3da1dc6157b2a8`.
The complete original generator, actual programs/libraries and command receipts
remain in `pr3-calendar-original-native-r1308` and
`pr3-calendar-original-linux-r1309` under the canonical target's validation directory.

It retains 22 date/time/datetime values as dictionary and set keys, with 19
distinct keys. Its retained function rebuilds them and checks boundary years,
Gregorian leap dates, fold flags, fixed-offset aliases and UTC year crossings.
The regression loads these exact old bytes before executing that function,
then re-encodes and restores the resulting session and checks the keys again.
Do not regenerate this fixture with a successor writer or relabel new output as
the original. It covers an idle session; it does not authenticate untrusted
snapshots, establish suspended-task recovery or complete the dependency audit.
