# Exact standalone Pure own-approval reference resolution

Parent: `56a116516f98e2b23b5b11e7f14d06aee9fe8321` on
`codex/b1-catalogue-qualified-phase`. Extends the
[transaction-bound original facts](2026-12-12-pure-own-verified-reference.md).

B1 resolves a passive B2 `OwnApprovalReference` by exact approval ID. The same
strict original reader authenticates full native Q1, the exact human view and
decision, and the canonical own record. Complete root revision, approval
ID/checksum and original subject checksum must match before the transaction-bound
opaque facts are returned. Non-Pure roots, missing records and mismatches fail
closed. Approved GET uses this resolver and reuses its already loaded original
and proof; rejection keeps the shared strict original core. Resolution performs
no current-head lookup, requalification, execution, write or fallback.

Skills exposes a structurally checked single-entry parser using the same closed
`/3` metadata contract. It supplies no approval authority. No SQL format,
migration, service, queue or second evidence verifier is introduced. Historical
`/1` and shipped qualification guards retain their meaning.

## Evidence

- R715 Skills `db-store` and Composition `postgres,skills-db,test-support`
  all-target Clippy `-D warnings` pass in 5.473464833/35.930113750 seconds.
  Log SHA-256 values are
  `ad782df4a3efb03eb8bcf897cdad57f55936b7c2186de4d75b42023b9f09ef0e` and
  `c99e0dd57de08ccb980c0413554f3943f0713638360fd7867ba1d29dc4f2f5a7`.
  Architecture has 33 actual passes (4+29); log
  `f9bee0114ad36cffbf997052e2862408147bbe51c26ca23f502115e111f7aa42`.
- R715's incorrect Skills filter selected **zero tests** and is not acceptance.
  Corrected R718 runs 15 actual retained contract cases, zero failed/ignored,
  including the new closed-shape/passive-reference regression. Duration is
  0.797668625 seconds; log
  `410cbddb3470d0d6bbb81081aa98c87b8f0c73c0ad1ef4139ad3ba18094d2d84`.
- R716 build and collection are verified: job
  `fcad41e5-dc36-4af3-aefa-0d2da49dcb23`, App `ap-8V5DKW2xxROtVqObq8T7XA`,
  image `im-qm70mVr4NTtFZgxk748qWZ`, source manifest
  `9c949c2db52955111da6dd48e27c5f812d38a4acd3bbd8b3e62f1be8810dc334`.
  Remote duration is 905.867826499 seconds. Rebuilt libtest is 434,005,264 bytes,
  SHA-256 `119f103634264a8311b7a1f85aa9e8e1875d42e361c87187b5a3b11f2074917b`.
  Worker and pgvector hashes remain the exact values from the previous receipt;
  all three artifacts and full source were independently verified.
- R717 passes the complete actual native decision fixture: one selected test,
  zero failed/ignored, 91.914779416 seconds; log
  `c1beae72fe2b601ceea54ac7352f3d186c2e93d460b9dada1b38ff44c487f35c`.
  Genuine Source/plan/Cases/Factory/Q1/human decisions retain their real COMMIT
  acknowledgement cuts and rollback checks. ID-only resolution supplies no
  preloaded subject/proof. Seven structurally valid wrong root UUID/version/
  class/checksum, approval ID/checksum and subject checksum entries are refused
  before and after restart. A genuinely allocated newer immutable revision
  leaves exact old approval readback and original decision retry valid; Case/Q1
  execution counts remain unchanged.

Commands, manifests, logs and independent accepted records are retained under
`target/validation/b1-pure-own-resolver-{strict-20261212-r715,contract-20261212-r718,native-20261212-r717}`.
The five reviewed source hashes are in
`target/validation/b1-pure-own-resolver-reviewed-source-20261212.json`.
Full source/artifact identities were checked before/after native execution.
Preflight free space was 27,879,886,848 bytes against the 24,510,719,591-byte floor
plus 3 GB fixture headroom; the observed in-test free space remained above that
floor. Own PostgreSQL/postmaster/worker/process end checks are empty. R715, R716
and R717 final messages were accepted and actually received; all owned Screen
sockets ended. Build result and message delivery were verified separately.

## Remaining work

B2 selected occurrence/export/interface, compatibility of the actual selected
dependency graph, bounded batch consumption, retained carriage and coherent
publication remain open. Original reviewed context is provenance, not a grant
for a future selected graph. The fixture has empty external context. Newer
allocation is history/freshness coverage, not genuine installed successor
authoring/approval. Other classes/joint approval, B3 presentation and whole
Bob/hosted gates remain open. No catalogue activation, Tool permission, native
Linux/CI result or installed uptake follows from this packet. Controlled test
notes do not claim a real human performed semantic review.
