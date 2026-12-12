# Borrowed passive retained-selection encoding

Reviewed parent: `89dcfc26f4c7ad434556e001434b704b12065cff`.
Scope: B2-02's prepared serializer allocation gap in the existing Skills codec.
This does not close B2-02 or enable an ordinary `/3` producer.

`build_v3_bytes` previously cloned the borrowed base and constructed the complete
typed approval tree before checking the requested bounds. It now borrows those
values through private serialization adapters. Those same adapters implement
the passive metadata `to_value` methods, preserving one wire definition.

The writer first validates the supported reader profile, then walks the complete
carrier using the existing incremental `SizeBudget`, including every key, UUID,
checksum-array element, optional carrier and typed map. Shared JSON helpers count
the exact escaped output under the byte limit before `try_reserve_exact`.
The output writer refuses growth beyond its counted size and allocated capacity.
One existing strict version decode checks the resulting complete document.
There is no new resource setting, quota, approval verifier or persistent format.

R725 passes the following checks on the same captured source:

| Check | Actual result | Seconds | Log SHA-256 |
| --- | --- | --- | --- |
| Skills `db-store`, all-target Clippy `-D warnings` | pass | 2.246 | `d029abaa8c0907aca4f6e6fc1a61183ad58e9d72a27a117aa6ada1f0fef58dfa` |
| Engine `skills-db`, all-target Clippy `-D warnings` | pass | 3.447 | `4f6aedfcce735a88bacec49c43b6492f86b22cf8a08ff8ba75018fb3e4c6c916` |
| Actual retained-selection contract module | 17 passed, 0 failed, 0 ignored | 2.840 | `8bcd17e4a3a4b1dd75d10f8fab6af7ba7b82e658326b084afb7cb6fcbeb91fff` |
| Architecture | 33 passed, 0 failed, 0 ignored | 0.955 | `4cd5eaf035d0f6a845ac29a0c452f7b673a5cec37b9dcae3a89b01380272a3d9` |

The tests retain `/1` original-byte identity and `/3` canonical-byte/checksum
regressions. They exercise a large allowed original with smaller fresh bounds,
escaped Unicode/control data, absent and present optional carriers, exact encoded
N/N-1 bytes, and exact aggregate node/depth thresholds compared with the existing
Value owner. Unsupported parser profiles fail before serialization. No timing,
RSS threshold or gigabyte fixture substitutes for the borrowed/counting path.

R723 failed on a converter left unused in production; it was moved into the
existing test fixtures. R724 passed both strict checks but failed two unchanged
byte-identity tests: the new native-reference adapter emitted `class_code` before
`checksum`. Parsed JSON was equal, but canonical bytes differed. The adapter now
uses the original lexical order. The complete final R725 batch above passed.
Failed batches do not establish whole-packet acceptance.

R725 source and all four log hashes were independently verified after completion.
Evidence: `target/validation/b2-borrowed-selection-strict-20261212-r725/`, plus
`target/validation/b2-borrowed-selection-reviewed-source-20261212.json`.
The Screen command exited 0 with no signal/error; its final notification was
accepted and actually received. Its session ended in the recorded socket
directory. Earlier failed sessions also ended; no notification was replayed.

No SQL, migration, runtime execution or store writer changed. Existing exact-byte
native storage/runtime evidence retains its original scope; a new paid remote
compile/native fixture was unnecessary for this passive codec repair. General
approval consumption, dependency compatibility, ordinary capture/restoration and
publication still require their connected B1/B2 owners. B3 and whole Bob gates
remain open.
