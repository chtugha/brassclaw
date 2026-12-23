# PR 3: reuse the same canonical Source document

The complete published `4472b2d53` partition 4/8 still fails the original retry
in the large L01 case. Its unchanged two-second authoring budget records the
checked original at 545 ms, Source verification starting at 563 ms and finishing
at 2,041 ms. The preceding scoped Source results therefore do not establish
complete-partition acceptance.

The existing structural codec decoded and canonically encoded the capture, then
historical verification decoded and encoded those same large strings again.
`StructuralCaptureDocument` now privately owns both that canonical document and
the exact boxed typed fields used to encode it. Its writer constructor rejects
noncanonical input; the existing decoder still reconstructs canonical bytes
and the complete private-envelope comparison rejects changed external encoding.
Historical `/2` verification borrows these same immutable fields. It retains
every digest, Subject, selection, preparation, worker and original-input check.
Historical `/1` structural and phase readers keep their existing full parsing
and canonical comparisons. There is no global cache or transaction authority in
this encoding value, and no format, SQL migration, deadline or approval change.

R1115 freshly compiles the actual default native library, with optimization
level 1, assertions and overflow checks enabled. All six selected cases pass,
with zero failures or ignores: canonical encoding/mutation rejection, the full
large UTF-8/node/pair L01 case and original retry after acknowledged reductions,
Source restore, producer-independent concurrent finalization, cancelled unsealed
Source and genuine V207 retained upgrade/Q1. Strict affected library Clippy and
formatting pass. Compiler inputs remain unchanged; every own process group and
PostgreSQL instance settles. The final Screen message is received and its
socket ends. Inventory size 1,559 identifies the library; it is not a claim that
all of those cases ran in this batch.

Actual native library SHA-256:
`306131bd2ed123dbbb9afb1cf8e37813e7386e9340eaa3fd5331cbe3e4ba59b9`;
companion worker SHA-256:
`8e15a6eec2fa4591cf617ca635ac28a818d70160b34cecaa74d76c3f276f797a`.
The source manifest, executable identities, commands and individual results are
retained in `target/validation/pr3-source-canonical-native-r1115/`.

R1117 reuses this exact executable without a rebuild and passes the unchanged
Gmail OAuth setup/activation case in 30.140 seconds, with zero skips and all
private processes settled. This connects the Gmail caller to the boxed startup
owner and current Source codec; it does not claim live Google use or complete
product acceptance.

[Linux R1116](https://github.com/chtugha/brassclaw/actions/runs/49366341736)
freshly compiles the same four codec changes on the checked Root commits.
All six original cases pass with zero failures or ignores; the large L01 case
finishes in 27.140 seconds. Strict affected library Clippy passes. Source and
program identities remain unchanged and every own process and PostgreSQL
instance settles. The final Screen message is received and its socket ends.
The actual default-profile library SHA-256 is
`fb2adc20d8858ba0cadd08a948ed5e2c3025b01d32db332083a365d69c951c18`;
its worker SHA-256 is
`5709bb11f6a9293a66608d1c515c84af9dae3b184d6879d2f55bccb166559eb1`.
Commands and the extracted actual runner result are retained in
`target/validation/pr3-source-canonical-linux-r1116/`. The subsequent complete
PR matrix remains pending; these scoped results do not resolve the separate
validator-preparation race or native manual-token HTTP failure in partition 0.
