# Exact original human-review view — bounded read-only acceptance

Parent: `9654fd8d624e7739e23eaf7949b02cfcc0d181a6` on `codex/b1-catalogue-qualified-phase`.

The existing operator-only original submission GET now supplies an optional
`ComponentHumanReviewView`. It contains the complete bounded original candidate,
base comparison and dependencies, exact original preparation, immutable Source/
plan/Case/Factory checking inputs, selected phase/program, qualification binding
(including profile bytes) and actual native phase confirmation. Its domain-separated
SHA-256 binds the exact envelope and factual gates. This is read preparation,
never a trusted human decision or approval.

The existing phase inspector carries its already authenticated original and
sealed `CompleteValidatorQ1` into the getter's same repeatable-read read-only
transaction. Positive/negative outcomes come from the actual delivered verdict
and exact stored confirmation, not posted booleans. The queue owner preserves
its original Q1-state projection and adds a distinct Q2-state projection;
state 2 never becomes evidence that state 1 was current. Mutable queue/component
changes do not rewrite historical originals. These read projections are not
locked decision/base CAS checks.

The complete borrowed envelope is byte-counted before copying, encoded through
the existing guarded owner, and parsed under aggregate depth/node/byte bounds
intersected from its actual original captures. No truncation, new metadata quota,
new review route, VM, execution loop, approval service, permission scheme or
schema migration is introduced. Existing live metadata I/O deadlines and
connection retirement remain. The optional/default field preserves old wire
responses. Skill-ID association review keeps its historical meaning.

## Required validation

- Local R686 Composition `postgres,skills-db,test-support` and Product Workflow
  all-target Clippy `-D warnings` pass. Architecture has 33 actual passes (4+29),
  no failures. Exact commands/source/log digests and acceptance are in
  `target/validation/b1-human-original-view-strict-20261210-r686/accepted.json`.
- R687 remote macOS libtest build and verified collection pass:
  job `74c4dacb-d1fb-4911-811a-65c5d49aa8b2`, App
  `ap-NjeFDRvl1zPo8Y4tdn99wA`, image `im-qm70mVr4NTtFZgxk748qWZ`,
  source manifest `36de2058e06f914e7a1f0210d3e052f6161115ef68be945ab6b7187e70f17c56`.
  Remote duration 1370.122556436 seconds. The 433,257,088-byte libtest is rebuilt
  (`fresh:false`), SHA-256 `86e9ee5104fbb6232fde15b3f088c9e0f2df0eadfcd670b830e2617192756cca`.
  Worker SHA-256 `1d95402891ca4fd264e946b0893ab57f70ec71fcc30b04640e692f2299ea75b1`;
  pgvector archive SHA-256 `6ddd1e53b324ac961d63e930329e959ee99ea89ad1018f68f6b2fb43b4ad0280`.
  Source and all three artifacts are verified before/after actual tests.
- R683 independent outer-envelope bounds/gate checksum test inside sandbox:
  actual 1 passed, 0 failed, 0 ignored, 0.13836337497923523 seconds;
  log SHA-256 `34af6e52d4a5134465f1c246967ba685103a033f8be399010c6a2abb8bb9c42a`.
  Exact boundary and whole-value node/depth refusal plus changed-gate checksum
  are exercised by `human_envelope_requires_aggregate_capacity_and_binds_its_gates`.
- R684 actual existing facade/getter through genuine queued Pure Source, Case,
  checking W/Factory, both Q1 verdicts, restart, exact original readback and later
  mutable edit/refusal/no replay: actual 1 passed, 0 failed, 0 ignored;
  all five subcases (matching, wrong expectation, missing valid category,
  two exports, missing export) execute, followed by restart and later mutable
  component edits. 102.10723558301106 seconds; log SHA-256
  `c29d2c42df0379bfcab7c87471aa2cb93fafee286e73bfabdb6c0dba7434dd9c`.
  The existing DTO deserializes a response omitting the new field. Exact original
  envelope/checksum is stable across restart; a later mutable edit changes its
  queue gate/checksum while preserving original subject, inputs and confirmation.
  Admission/Case execution/approval counts remain unchanged during readback.
  Own PostgreSQL/postmaster and native worker/process groups have ended; no
  remaining PID/resource is reported by the actual runner.

The native/unit runners, logs, PostgreSQL diagnostics, source/artifact identities,
actual commands/results and independent acceptance remain under
`target/validation/b1-human-original-view-{native-20261210-r684,unit-20261210-r683}`.
The reviewed ten source-file hashes and remote receipt are in
`target/validation/b1-human-original-view-reviewed-source-20261210.json`.
All final notifications were accepted and actually received; the correct Screen
socket directory was checked empty after completion. No completion message was
replayed. R684 finished at 18:12:03 UTC; its final notification was accepted at
18:13:07 UTC, separately from the already completed native test.

## Diagnosed earlier run and required disk maintenance

R681 failed compilation with E0505 only in the new unit test: struct update moved
its still-borrowed gates. The corrected test clones that small gate record;
production behavior was unchanged. Log digest
`81abb5866e8cddc4e0e8c32299741bc0d354e1666adc416e68b5b96f613ae2e2`.
Obsolete remote R682 job `7cc3ddba-197a-4b3f-962b-25016c4cab8a`,
App `ap-fDjvAVxlJpEmnVFxmrtWxn`, was explicitly stopped after that diagnostic.
R685 reconciled the original provider App with zero tasks/containers and missing
worker completion: compiler outcome remains unknown, with no success/artifact
claim or replay. All three final notifications were accepted, actually received,
and their Screen sockets ended.

Local strict checking left insufficient reserve for artifact collection plus an
own temporary PostgreSQL fixture. R688 removed only 243 individually audited,
old, single-link, nonexecutable dependency query/dep-graph cache files, under
global/session locks and no compiler/linker/open-file checks; no Composition
session, metadata/object/executable/source archive/receipt was removed.
It restored 2,002,767,872 physical bytes. The previous accepted immutable libtest
hash was checked before/after. Exact audit retained at
`target/validation/b1-human-view-collection-cache-r688.json`.

R684's own fixture later reduced observed free space to 24,166,400,000 bytes,
below the mandatory 24,510,719,591-byte reserve. R689's guarded cleanup was
requested immediately without interrupting or changing the running fixture.
The fixture had completed and released its resources before the technical
approval actually ran the cleanup (its recorded before value is 26,166,894,592).
It removed 319 separately audited old dependency cache files and restored
2,001,285,120 physical bytes, reaching 28,168,179,712 bytes free. Exact guarded
audit: `target/validation/b1-human-view-native-reserve-r689.json`.
This is an operational reserve breach, not uninterrupted compliance; neither
passing tests nor the later cleanup changes that observation. Future native
preflight reserves at least the mandatory floor plus 3 GB after artifact
collection, using this actual fixture footprint. No source, executable, receipt,
database data or running process was removed by either cache cleanup.

## Limits and remaining work

This standalone Pure view is a connected read-only prerequisite. It does not
supply semantic human Q2, authored own approval, decision/current-base CAS,
compatible successor approval or B2 publication. Class-21 and joint functional
Q2 remain unsupported here; their existing facts/Work projection remains separate.
Queue/detail presentation remains B3 work using the same original GET. The native
fixture's roots have no predecessor/dependency graph; their source reader's
existing contracts are reused, not newly claimed as a complete graph acceptance
matrix. Earlier accepted Source/plan/checker/profile/phase custody evidence retains
its actual scope. All Bob plans and whole hosted/cutover acceptance remain open.
No merge, push, CI success or installed uptake follows from this ledger.
