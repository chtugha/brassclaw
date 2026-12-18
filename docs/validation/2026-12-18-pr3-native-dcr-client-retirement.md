# Native DCR private client-copy retirement — bounded packet

This work extends the existing native callback/refresh retirement owners. It
closes only the ordinary private client copy named by that owner's authenticated
canonical publication, after exact confirmed token/account cleanup of an
`ExtensionOwned` account. It adds no route, issuer request, registration cleanup,
generic account-receipt interpretation or `AuthOriginalsSettled` acknowledgement.

The native publication already authenticates the original, account subject,
logical scope, ownership, extension and exact token/client Source pair. The
ordinary DCR client copy is absent from the existing generic account cleanup
receipt; that receipt continues to prove the exact token generations and account
snapshot. The existing native owner supplies the additional copy provenance.
A matching handle, owner-index hint or current revoked status alone is not proof.

The caller's canonical secret lock set includes the copy and a known per-original
disposition identity. Only the exact live ordinary generation can close. The
owner writes a constant metadata-only Original and immediately retires it in the
same transaction as the copy and known private Originals/children. Its context
binds the full original, canonical publication Source, token/client Source pair
and actual closed-copy reference. No client secret, issuer reply or registration
management material enters this disposition.

A fully closed original requires the exact authenticated retired disposition
before historical success can be reconstructed without current client/account
rows. Missing, foreign, preoccupied or partly retired state is not implicit
success. Fresh closure still requires the retained removal's completed account
phase, open Auth phase and actual confirmed cleanup metadata. A later suppressed
disposition write rolls back all private/copy changes. An unknown commit reply
remains an error; retry reads the atomic historical result rather than calling
the issuer or touching successor generations. Parent registration/client records
and other copies are preserved.

## Frozen source and current evidence

Preparation `pr3-dcr-private-copy-preparation-r2004` freezes local HEAD
`7d3432faecc84b159eded8c8dcb1009063c97b3a` plus seven Composition source changes.
Source manifest SHA-256:
`e840be4bc8f54747518d7ba3fc778db209c309ba7f0b4e34e11156c930f8551c`.
The preceding refresh-retirement packet is separately accepted and committed;
its runtime results are not results for this extension.

The selected runtime packet has 55 distinct names: seven new DCR retirement
cases plus 48 existing native callback/refresh consumers. The new cases exercise
actual callback and rotated-refresh publication, exact private-copy closure,
reusable-account refusal, replaced generations and forged publications, later
suppressed disposition rollback, partial originals, preoccupied/authenticated
foreign dispositions, and lost commit acknowledgement followed by current
client/account replacement. Callback/refresh variants inside a case do not count
as additional distinct test names.

For this frozen source, native strict Auth/Composition Clippy passed with every
target/feature and `-D warnings`; format and production panic checks passed.
The independent reader verified all 41 strict artifact hashes and unchanged
source/programme/archive evidence for 131 previously executed Auth contract
passes. Strict log SHA-256:
`da4f9b90cfd9aa3e290c1d1ae5d9b17a3946a7796cd1467fd5705c2a584b310b`.
Architecture programmes freshly executed all 33 cases against the frozen source;
independent readback verified the actual names, programmes/archives, process
completion, received final notification and ended Screen sessions.

The corrected Linux behavioral packet below is independently accepted. An initial full-build resource
preflight rejected the unavailable 8.5 GiB starting margin before any cache
mutation. Its remote `evidence-r2006` directory was confirmed absent.

The first normal-library staging command used `cargo build --profile test`.
Actual emitted dependency features proved that this did not reproduce the
`cargo test` dependency graph. Its own Cargo group was explicitly interrupted
with SIGINT; all children ended before resource recovery. No complete normal
library or runtime pass is claimed from that stage. Its unused noncanonical
library bytes were archived and verified before retiring their singly linked
physical cache copies and closed incremental object/query copies. All earlier
actual programmes, canonical normal libraries, debug files and evidence archives
were verified unchanged; multiply linked metadata was preserved. Failed
preflights and the interrupted stage remain retained.

The corrected stage uses the actual `cargo test --lib --all-features --no-run`
invocation. Stopping immediately after its normal compiler-artifact event proved
too early: Cargo had not persisted its completed job fingerprint, and the next
invocation began recompiling the library. Those interrupted attempts remain
retained and do not establish normal-library reuse or runtime success.

The subsequent checkpoint observer preserves the ongoing real normal compilation
and waits for both its actual artifact and Cargo's nonempty newly persisted
completion fingerprint before interrupting only that owned Cargo group. It
captures these markers without creating or editing Cargo fingerprints. This
boundary is not a complete test-build success. The following full invocation
must observe actual `fresh: true` normal-library reuse with identical hashes;
unexpected normal recompilation stops before expensive code generation. Only a
fresh completed test programme can then execute all 55 selected names. The starting
test-only margin remains 6.5 GiB, based on the prior actual test-stage footprint
plus its 754 MB temporary executable and PostgreSQL scratch space. The free-space
floor remains max(15 GiB, 10 percent), with a 512 MiB compilation resource stop.
No runtime case is claimed as passing from compilation or source inspection.

Source review also found a fixture error before behavior execution: ordinary
`SecretStore::put` must reject the `RetiredOrdinary` identity used by the Lost-ACK
test. The owned test compilation was interrupted before any runtime case.
Correction preparation `pr3-dcr-private-copy-correction-preparation-r2030`
changes only the inner `cfg(test)` file; all production inputs remain identical.
Corrected manifest SHA-256:
`a3e6a9ccba3eca148952efad88ce5fd4ffde3767dfbc8d88eec6557d669d9ff1`.

The helper now proves that normal writes remain denied and the retired reference
unchanged. It then explicitly simulates an administrative storage replacement in
its isolated fixture transaction, under the actual target lock, using an exact
physical-row comparison and the real secret-store writer. The replacement is
authenticated ordinary client material; the current account projection has its
own independent access generation. This does not alter production fencing or
qualify a public reinstall/reauthorization operation.

For the corrected source, native strict checks passed again; the independent
reader verified all 41 actual artifact hashes and retained the scoped 131 Auth
passes only as unchanged evidence reuse. Strict log SHA-256:
`db12674112569903045b07386eb7cb2fb418e651e9f95e496feb3bdfbffe2267`.
All 33 architecture cases executed freshly and were independently accepted.
The corrected full Linux packet `pr3-dcr-private-copy-correction-linux-r2035`
freshly executed all **55 distinct selected cases: 55 passed, zero failed, zero
ignored**. These comprise all seven new DCR retirement cases and 48 existing
callback/refresh consumers. The actual compiled library inventory contains 1,723
names. None of the interrupted builds contributes a runtime pass.

The producer observed real `fresh: true` production-library reuse with identical
hashes and Cargo's actual completed checkpoint, then completed fresh test-program
compilation under the unchanged opt-level 1/debug 1, assertions, overflow and
unwind profile. Strict Auth/Composition Clippy with all targets/features and
`-D warnings` passed on Linux. Actual programme SHA-256:
`5609a1b3ee74693fbfee3ba95a5b6774f4b1740c4dd9907ff497ce275e584b43`.
Linux strict-log SHA-256:
`b5ca8979ccb907ee43f269577c7ca3c91749d4d9f4da2114a3a27a6af88b680e`.

Independent reader
`target/validation/pr3-dcr-private-copy-correction-combined-accept-r2038.py`
verified the frozen source, all 55 exact names/execution logs, actual normal reuse,
current and preceding programme/debug archives, ended owned child/PostgreSQL
processes and removal of the dedicated temporary resources after process end.
It also checked the corrected native strict receipt, scoped reuse of 131 unchanged
Auth passes and 33 freshly executed architecture cases. These counts overlap with
earlier packets and are not added into a fictitious full-suite total.

The producer and independent reader both exited 0; both final notifications were
actually received and accepted, and both Screen sessions ended. Independent
acceptance is retained at
`/Users/ollama/brassclaw-target/validation/pr3-dcr-private-copy-correction-linux-r2035/accepted.json`.
Hosted CI and public end-to-end flows remain separate gates.

## Remaining boundaries

Historical outputs superseded by later refreshes still need exact historical
closure evidence; the current account receipt cannot stand for those outputs.
Registration management authority and unknown issuer obligations retain their
separate cleanup/reconciliation contract. General bounded Auth/physical-secret
inventory, public tenant uninstall wiring, final Auth settlement and actual
public reinstall/reauthorization remain open. Controlled issuer replies and SQL
projection replacement establish neither live external DCR service support nor
public route qualification. Hosted CI for this source remains a separate check.
