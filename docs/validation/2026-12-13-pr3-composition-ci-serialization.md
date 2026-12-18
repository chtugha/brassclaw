# PR #3: isolate native Composition cases on hosted runners

The cancelled full Composition job [151173387113](https://github.com/chtugha/brassclaw/actions/runs/49143257381/job/151173387113)
observed four failures before cancellation: PostgreSQL startup for an original
auth flow, an authoring transaction deadline for the large escaped-source
original, a shipped R1 test returning before its intended ACK cut, and a private
Catalogue completion waiter exceeding its deadline. Cancellation did not produce
a complete package result. The failed PostgreSQL startup log does not establish
an exact port-collision cause; no generic startup retry was added.

R863 executed those four unchanged cases sequentially on the verified R853
Composition program, with actual temporary PostgreSQL instances, the actual
retained Monty worker and the pinned offline model oracle. All four passed once,
with zero failures or ignores:

| Case | Seconds | Log SHA-256 |
| --- | ---: | --- |
| Escaped source near the revision limit | 7.45 | `4625338f4ae063ce94eca28eed97ad33fccd7483db5ae6dc10cb6b3e4260b38b` |
| Original auth flow across head change | 2.11 | `77e9a0cf708133f055f0dbd4be51bf3743a198ccf9608725721e6a5527c6383e` |
| R1 unknown intent, no business-root replay | 634.48 | `ee674b7a256146e74bb4f5d43ce0de43c8756b4d29455d02778d2f44565738cb` |
| Authored Catalogue activation without revalidation | 47.92 | `ab4b2ce05d001ed3c0977c1e034df441a50eeaa80ab5217c938c0d335a0af624` |

The exact native test program has SHA-256
`ef7cd502b33f900742ad5a85547ed80d9e178cec34e22eb81a5d164541da9c6d`.
Its original Modal job is `aec20cb2-3a64-4b6f-a6d5-44c36c58a035`, manifest
`f4f0d743da3229fc6931813de4456a958cd7357a3bbc4fb2b2f7d2368e5ae243`.
The runner checked frozen source membership, bytes, modes and artifact identities
before and after execution against reviewed head `2b46af983c626d6433524a5a6907d435548172e4`.
Six explicitly recorded differences from the captured build are unembedded prose
and test inputs not compiled into this Composition program. The receipt and
runner remain in `target/validation/pr3-ci-isolated-native-r863`.

These observations support avoiding unrelated native fixture contention. The
existing crate-test CI step now applies its CLI serialization rule to Composition
as well: `RUST_TEST_THREADS=1`, retaining `--all-targets` and every selected test.
Production deadlines, memory limits, fixtures, assertions and acknowledgement
semantics are unchanged. Other packages retain their existing concurrency.

Actionlint passed for the changed workflow. The actual scope classifier still
selects Reborn tests for this workflow change, and `git diff --check` passed.
The runner recorded no remaining postmasters, invocation-group children or
temporary-root processes after each case. Its final notification was accepted
and received, and its Screen socket ended.

Native macOS isolation does not prove that hosted Linux contention caused every
failure, or establish complete package acceptance. The updated hosted run must
provide that result. No test was skipped, no unknown acknowledgement was treated
as success, and no longer production deadline was introduced.
