# Admission transaction custody and checkpoint contracts

Accepted supporting scope: subplan 28. The existing PostgreSQL snapshot writer
and Monty admission start now use the shared TransactionClient. A connection
is recyclable only after an acknowledged commit/explicit rollback; cancelled
or unacknowledged writes leave the pool. SQL order, CAS, participant binding,
original IDs and error mapping remain unchanged. Only a confirmed CAS conflict
can retry; an unknown commit is never automatically replayed.

Actual admission fault tests require the held original COMMIT, an unreleasable
closed stream, a new PG session, unchanged original bytes and exact run/claim/
effect counts. EOF and IO-failure closure are recorded explicitly; ticket drop,
proxy shutdown or released ACK cannot satisfy the oracle. The cancellation
case proves original readback and exactly one completion version increment.

## Actual acceptance

R156: actual-feature all-target strict Clippy for Turns and Composition passes
in 15.065s; local test compilation passes in 266.592s.
All five exact native PG cases pass, each one passed, zero failed/ignored:

- `native_admission_phase_caller_cancel_keep_exact_original`: 9.057s;
  log SHA-256 `bb6bc607c2584a36019e0594ee77c8755ec725255ad758bc7e4175d46971e9b7`.
- `native_admission_phase_unknown_commit_deadlines_keep_exact_original`: 16.027s;
  log SHA-256 `e2e2cc07c24831b9df468208ee7d3369bbf7bca99df71c753df076f08f4ae7c3`.
- `native_original_cancel_unknown_commit_is_read_back_without_reissuing_cancel`: 4.115s;
  log SHA-256 `7fd4d92c966b155bbde7be5e42526540af6d91b9f7725f1a572f7a7dcb8a968c`.
- `native_atomic_admission_binds_input_and_rolls_back_invalid_or_rejected_commit`: 2.088s;
  log SHA-256 `33630fe11f36aeae2e1f5b8a4018685436c1f6060164ea93c50353d1f3baf144`.
- `native_atomic_child_admission_keeps_input_link_when_commit_ack_is_lost`: 2.081s;
  log SHA-256 `7856ce939ade8f5ae2c3316cd670309e4b16610c1bb1eb659365b8cd5dcfbbc5`.

Test executable SHA-256: `7bc3694ded92d01d6a91e4df515589db1411e08f8747ae4d60b08b2ff56909f5`.
Source membership/contents and program/worker digests remain exact before/after.
Dedicated temporary PG fixtures stop orderly with no remaining owned processes
or postmaster files; no foreign DB URL is consumed.

R153 native Linux compilation and all-target strict lint pass with Rust 1.98.1
on Debian 13/x86-64; 187 tests pass before an older checkpoint fixture fails.
That fixture incorrectly requires version CAS from LocalFilesystem. Its existing
unsupported-version refusal is retained: generic versioned roundtrip uses the
real versioned unit backend, and a separate actual local-file case proves exact
bytes and original checkpoint survive refusal. The TempDir guard now owns cleanup.
No production in-memory fallback or new local versioning service is introduced.

R155 rebuilds/lints only the changed checkpoint test; its four cases pass.
Five remaining original binaries pass 199 tests without rebuilding. The six
previously passing binaries retain their 187 applicable results; exact full
source-delta and original artifact/log checksums are verified. Total applicable
Linux libtest/integration coverage: 390 passed, zero failed/ignored. Doctests
and Linux PostgreSQL runtime behavior are not claimed. Source manifests:
R153 `97eb0f5706fb6cedcabb84529c86f0c83dfeafe501f2c516dce14eaeae43e800`,
R155 `a7954e44581c1ab7873d3cae17a7eb9d43eebbef7f89c895fd594df070996b0b`.
Original native job `75af2de0-68c1-43f6-aaf8-ef0c05aaa2e9`; continuation
`d8378d50-0eca-47aa-aeed-65d7360d2ddd`. The dedicated sandboxes terminated
after confirmed owned-resource cleanup and cache sync.

## Failed receipts and delivery

R152 strict lint passed, but the next compilation was refused before Cargo by
disk policy. R154 compiled, then failed the overly narrow EOF-only test oracle.
R153 failed the obsolete local-CAS fixture. These remain failed records. Only
superseded incremental sessions and standalone objects from two old completed
graphs were removed; current rlibs, executables, incremental sessions and all
evidence remain. The completed remote package was never recompiled to recover
a collection error.

R156 and R155 completed successfully on December 2. Their final notifications
expired while a technical tool approval was pending; neither was delivered or
resent. On December 3 direct local status/log checks confirmed both exit codes
and absence of their Screen sessions. The common checkout still matched the
entire R156 source manifest exactly.

Evidence directories: `target/validation/ci-admission-custody-native-20261202-r156/`,
`target/validation/ci-admission-linux-native-20261202-r153/` and
`target/validation/ci-admission-linux-native-20261202-r155/`.

This closes the scoped custody/checkpoint repair, not full CI, general class Q1,
authored approval, all-platform acceptance or any complete Bob plan. Ledger
prose edits alone do not claim installed uptake.
