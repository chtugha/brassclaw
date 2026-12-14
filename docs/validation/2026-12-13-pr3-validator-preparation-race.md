# PR 3: bound the validator preparation race fixture

Published `4472b2d53` Composition partition 0 reports 198 library passes and one
failure in `private_validator_prepare_race_keeps_first_raw_original_across_ack_changes`.
The compared preparation documents differ only in revision: the retained winner
has revision 3 while the fixture expects revision 1. R1118 passes the unchanged
case alone on the accepted native Source executable. That observation does not
resolve the complete-run failure.

The fixture's two one-shot capture gates do not bound the number of callers:
the actual background reconciler, Q1 consumer and explicit competing preparation
can all prepare absent Work. After restoring current limits, an uncontrolled
third caller can capture revision 3 before the first paused caller seals its
original. The first captured preparation is not necessarily the first committed
preparation under that schedule.

For this race mode only, the fixture now installs its first gate before queue
publication and reuses the existing controlled retained-selection fixture.
The actual reconciler prepares the first original; the explicit second caller
still captures the smaller ACK and races against that original. An existing
native-completion subscription retains the actual producer result while Q1
waits to join the sealed original. This adds no production synchronization,
approval, fabricated completion or SQL-derived native success.

All existing assertions remain: first original bytes/checksum, differing smaller
capture, input larger than 256 bytes, changed subject/original/actor rejection,
one claim/admission/preparation/terminal, actual successful Q1 evidence and no
fabricated chat/thread. Existing deadlines remain unchanged.

R1121 freshly compiles the default native test library, with optimization level
1, assertions and overflow checks enabled. All six shared-helper modes pass
with zero skips: the controlled race, ordinary evidence publication, late
delivery, worker shutdown, heartbeat loss and genuine V207 upgrade. Each own
process group and private PostgreSQL instance settles. The actual program
SHA-256 is
`fda1b0b86559f3da39d905cb578993eb94a68eeae737508a2206d0805b7eabc6`;
its worker SHA-256 is
`8e15a6eec2fa4591cf617ca635ac28a818d70160b34cecaa74d76c3f276f797a`.
Strict library/test Clippy and formatting pass. Source and program identities
remain unchanged; the final Screen message is received and its socket ends.
Commands and actual results are retained in
`target/validation/pr3-validator-race-controlled-native-r1121/`.

The native free-space preflight underestimates link-time growth. The free-space
reserve is briefly breached (24.021 GB observed against the 24.511 GB floor).
Only positively closed preceding metadata-cache sessions are removed during
compilation. After confirmed compiler completion, closed preceding/current
code-generation sessions are removed under their exclusive cache locks with no
open files. Actual current executable/worker digests remain unchanged, and the prior
accepted executable remains in its verified gzip archive. Free space is restored;
this batch does not establish an uninterrupted reserve. The exact manifests and
before/after receipts are retained under `/private/tmp/pr3-controlled-race-*r1121.json`.

[Linux R1122](https://github.com/chtugha/brassclaw/actions/runs/49374857545)
independently builds this candidate with the same default test profile. All six
modes pass with zero skips, followed by strict Composition library/test Clippy.
The actual test program SHA-256 is
`1f4a9f3694993d79b2da5077bd2e3022419b3d590468720b77bc209ff29abf45`;
its worker SHA-256 is
`5709bb11f6a9293a66608d1c515c84af9dae3b184d6879d2f55bccb166559eb1`.
The race case takes 31.463 seconds; all six own process groups and PostgreSQL
instances settle. Candidate source and actual programs remain unchanged. The
final Screen message is received and its socket ends. The extracted actual
runner receipt is retained in
`target/validation/pr3-validator-race-linux-r1122/verified-remote-result.json`.
The 1,559-name executable inventory identifies the library; this qualification
does not execute that entire inventory. Subsequent complete PR acceptance
remains pending. Private qualification workflows/helpers are excluded from the PR.

R1128 also executes the new Gmail OAuth case, complete L01 Source case and this
preparation race sequentially in one actual native Rust process on `b9cd7be91`.
All three pass with zero skips in 98.060 seconds. The accepted executable and
worker above remain unchanged; all own process groups and PostgreSQL instances
settle. This connects the three repaired library cases without claiming a full
library run. The actual runner, command and complete log are retained under
`/Users/ollama/brassclaw-target/pr3-combined-runtime-native-r1128/`; its final
Screen message is received and the socket ends.
