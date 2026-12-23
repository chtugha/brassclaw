# Actual original calendar states

These immutable files were written by the actual previous Monty library before
its calendar implementation changed. They were captured on macOS aarch64 with
Rust 1.98.1 in the r2451 development run, using the complete library artifacts
reported by the r2437 all-feature Composition build. That parent build stopped
for resource capacity; it is not claimed to have completed. The separate old
library producer and both old-reader self-restores completed successfully.

The producer used the real LimitedAllocator with a 64 MiB VM limit and 64 MiB
non-VM reserve, a five-second feed limit and attached execution control. The
frozen states contain date/datetime/time/duration dictionary and set keys,
extreme durations, fixed offsets (including seconds), timezone object identity,
formatting, a once-only marker, and cumulative execution/preparation counters.
The suspended file was written at the actual ControlYield boundary.

| File | Bytes | SHA-256 |
| --- | ---: | --- |
| calendar-idle-original-bc05.cbor | 11140 | d9c9992b74f8ff1e1971b89b7b96ee73192c2276428e64015d86f1233d0be2a2 |
| calendar-suspended-original-bc05.cbor | 12520 | 896bed176e42b71b101965baadce14bbda2be36c1678136bf76364a4de9202db |

Never regenerate these fixtures with the candidate writer. The selected
`allocator` integration target invokes the real isolated allocator probe to
load them, verify initial serialization with only map-entry ordering normalized,
attach fresh control and continue without rerunning the setup or marker effect.
Source lookup maps get fresh hashers when loaded; their entry order is not a
dump contract. Scalar encodings, array order, tags and all map entries remain
exact. Missing control remains a latched accounting failure.
The original source/probe/artifact identities and
observed exits are retained in the r2451 validation evidence.

This is interpreter dump compatibility evidence. It does not select an old native
Tool, restore an application generation, reconcile external effects or certify
ordinary global-VM fatal recovery.
