# Unclassified native Secret generation correlation

Unclassified trusted PostgreSQL inventory candidates now carry an optional opaque
`encrypted_reference_hint`. It identifies the physical encrypted generation using
the existing record-reference calculation before owner/target authentication.
It establishes no scope, Auth provenance, closure, runtime eligibility or right to
backfill an index. Invalid physical handles have no such hint. The existing
quarantine reference and classification remain unchanged.

This permits a later owning workflow to correlate an unresolved candidate with an
authenticated original or its exact retired-original reference. That workflow
still needs its own domain and generation proofs. No Auth settlement writer,
general inventory reconciliation, public uninstall completion, persisted format,
encryption/AAD, mutation or lease behavior is introduced here.

Source snapshot `d8ce0d8d97bfce3b0430a6748620fa7167ee7af850df9a3a5bb6504006762fb0`
was based on `8b61397723597683ef6e983bea7c11c7619cb83c` plus the two Secrets
files. Both hosts freshly passed all ten native PostgreSQL owner-inventory cases,
including the two new cases for exact backfill/retirement correlation, wrong-owner
refusal, copied physical-store envelopes and invalid handles. There were no failed
or ignored cases. Each host used its own temporary PostgreSQL instances and
confirmed their processes ended before cleanup.

Strict Secrets checks passed with all targets/features on both hosts. Native
formatting and all 33 current architecture cases passed for the same source.
Linux lacked `cargo-fmt`; its initial r2086 runner stopped before compilation or
runtime tests. The r2088 continuation reused the identical native-formatted bytes.
The failed tooling record is retained; no toolchain was changed.

Independent reader r2090 checked both actual final notifications, accepted
delivery and ended Screen sessions, complete named results, source identity,
strict diagnostics and the actual programmes and compressed originals:

- Native programme: `e0069c584a2ce89a09419a5e71ce61a017a2c7ec0b3077ad23b5625045306ca9`.
- Linux programme: `e17e9d497b3b6d29431d5335e84e319604807fc9d5556e010286fa79110b2c92`.
- Native strict log: `cdfa812ed053e7a4fa0e7cc1f3d45686b984653163c50e3c50e8e2610e5c8394`.
- Linux strict log: `39598eeb48dc7305227110eec3d700c09c4e403169e1d7156f08cce41ebc782a`.

Actual sources, logs and acceptance are retained under the existing target's
`validation/pr3-secret-generation-hint-*` records. These local native checks are
separate from hosted PR CI and establish no installed activation.
