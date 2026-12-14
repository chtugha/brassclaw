# PR3 Catalogue presence constructor baseline

R955 compiled the actual native `brassclaw_skills` library tests with `db-store`
and the controlled package-only optimization override. Cargo JSON confirmed
optimization level 3 with debug assertions and overflow checks enabled. The
complete inventory contained 79 cases: 78 passed and one failed. No test was
ignored. The failure compared Catalogue draft 0 against its historical description,
before commit `135719b07` separated Catalogue presence checks from the stored
description contract owned by its structure rule. The current constructor already
emits the corrected description; the baseline assertion had not accounted for it.

The test now permits exactly that one declared description phrase replacement
for class 23 draft 0. It first requires the old phrase to occur exactly once and
then compares every resulting byte, including the UUID, executable body,
dependencies, interface and other metadata. Other unchanged drafts still compare
directly against their original bytes. The historical JSON fixture is unchanged:
SHA-256 `6f0c4058d4cbb5ac14065b6ffa7af4365233db26699f9ed05ed1cf7f060116ef`.
The supplied historical test body remains serialization data, not a runnable
validator or qualification receipt. No packaged constructor or component bytes
were changed by this correction.

R956 rebuilt and ran the same complete 79-case inventory twice: once with the
ordinary test optimization level 1, then with only this package at level 3.
Each run passed all 79 cases, with zero failures or ignored cases. Cargo JSON
confirmed assertions and overflow checks remained enabled in both profiles.
The frozen source, historical fixture and selected program hashes remained
unchanged during execution; no owned process group, temporary PostgreSQL process
or postmaster marker remained. Rustfmt and whitespace checks passed.

The programs were SHA-256
`4f55c6004a7fc9918d4291b2d5e8d72a8923e3a3340eb189e096b776e3f689aa`
and `a092a311f2af145615c8543a73096209bf83e9e04dde0d10d35ac91f425a6366`.
The complete batch took 9.50 seconds. Its commands, profiles and results are in
`target/validation/pr3-codec-fixture-local-r956/result.json`; the earlier failure
is retained under `target/validation/pr3-codec-local-r955`. Both final Screen
notifications were accepted and received, and their sessions ended.

R959 also passed native Skills `db-store` library/test Clippy with `-D warnings`.
Its frozen source remained unchanged; the log is SHA-256
`8ce75c68e4a268d4821203a4841d5e0896ef1fcba68231186442b13fa07ce3f3`.
The final notification was accepted and received and the Screen session ended.

This establishes the constructor regression and these native contract tests.
It does not establish a Linux queue performance repair or select a production
compiler-profile change; that independent experiment remains separate.
