# Original timedelta interpreter dump

`timedelta-original-bc05.cbor` is actual idle-session output from the unchanged
BrassClaw Monty `1.0.0-brassclaw.control.7` interpreter, captured on 2026-12-16
before changing duration storage. Its trusted provenance is the accepted R1284
source map, rooted at published commit
`4ae1c6c4928846a14cff95056d59985cd34ff60d`; that package did not change Monty.
R1290 independently verified all 10,338 source inputs and the actual libraries,
compiled the adjacent generator and checked old-writer dump/load and lookups.

- Fixture: 5,915 bytes, SHA-256
  `0eb21b25eb6db61ffe92fbb1148a37bae00649c5ede78cdf619445913a27a722`.
- Generator source SHA-256:
  `5c539f23cf142fd91ba53addd71e535aef81ffca7acb6cb1bae56e9fed52bd4d`.
- Original Monty Cargo library SHA-256:
  `4a858a39fe2b5e8df3003be57dfa1f0685e11c8c184e9e666fd2e5e0ba7fce1d`.
- Original MontyTypes Cargo library SHA-256:
  `200f920f65f9bc56c0f60009b7fe9a369936a5133692096ddb72f03a56381cfd`.

The original interpreter retains six distinct signed/boundary durations as both
dictionary and set keys, plus a function that rebuilds equal values and checks
lookups, normalization and arithmetic. The regression loads this exact original,
calls its retained function, then re-encodes and restores it again. It must not
regenerate the fixture with the successor writer or relabel a new dump as old.

The generator was directly linked against the actual unchanged Cargo-produced
libraries using Rust 1.98.0, opt-level 1, debug information, assertions, overflow
checks and unwind tables. The retained binary and complete source/library/command
receipts are in the R1290 validation evidence. No provider or Tool was called.
This fixture covers an idle interpreter session. It does not authenticate arbitrary
snapshots, establish suspended-task recovery, replace a live worker or complete
the calendar/timestamp migration or dependency audit.
