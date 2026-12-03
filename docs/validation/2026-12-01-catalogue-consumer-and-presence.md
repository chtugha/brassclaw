# Catalogue administration originals and Class-23 presence correction

2026-12-01. Accepted supporting work under B1-04/subplans 20 and 25. This is
checking qualification, not complete candidate Q1 or an authored approval.

## Accepted behavior

Ordinary Settings inspection and contained qualification use the same actual
list/detail SQL and decoder. The latter can inspect its uncommitted original in
the owning transaction, without a second checkout or a copied query. Complete
pending/private metadata remains visible to its tenant's administrative reader;
foreign-tenant detail remains absent and its list remains empty. No status,
consumer tag or approval is changed by inspection.

New `catalogue-rollback-original-observation/2` carriers retain those actual
consumer results. Historical `/1` carriers round-trip unchanged and keep their
smaller scope. A version label without the corresponding observations is refused.
The genuine minimal original retains an empty description, empty consumer tags
and nullable optional metadata, as supported by V053 and the authoring owner.

The shallow Class-23 presence function now requires name and overview presence.
Its separate mandatory Catalogue structure function still checks description's
text type and stored length; empty text is valid, null and boolean values are not.
Other classes' presence bodies and generated descriptions are unchanged. Stable
component identities are preserved; changed canonical definitions use the existing
successor/installation transfer owner. Installation runs no native fixtures.

## Actual evidence

- R117 passed eight codec/native administrative cases, including the actual
  rollback authoring transaction, complete list/detail, more than the historical
  row ceiling, and tenant refusal. Its final qualifier exposed the old presence
  inconsistency. Preserve that failure; it is not a successful qualifier receipt.
- R122 passed all three actual Class-23 utility-worker cases: valid metadata,
  empty description with valid overview, and absent overview. Its subsequent
  qualifier completed the enlarged native case set but stopped at the stale
  test expectation `22` instead of `25`. The independent count and the three
  exact new case identities were corrected together; no oracle was relaxed.
- R126 compiled and collected the full Composition test program and normal
  worker through Modal, with `postgres,skills-db,test-support` and the explicit
  `aarch64-apple-darwin` target. Remote completion took 809.447 seconds. Collection
  and the final Screen completion both succeeded.
- R129 passed three-package all-target Clippy with
  `postgres,skills-db,test-support,root-llm-provider` and `-D warnings` in 174.623
  seconds. R121's earlier affected-package gate also passed.
- R127 passed the actual native checking/original-restoration case: one passed,
  zero failed/ignored, 459.601 seconds. It verifies independently qualified roots,
  original inputs/receipts, complete fixture membership, negative substitutions,
  retained restoration and preservation of the newer authored allocation head.
  No remaining owned process or `postmaster.pid` was found after orderly cleanup.

R126 job: `2bd80e12-e2f7-4eba-98a4-2bc033e070f0`.
Source manifest: `7d2fc96670b65a672f3d916da9bb1b612c1043d4a7eaff759ae8ea334acb85cd`.
Test executable: `5a812a10c544150f450a4b94ceb59a3c209c3da3458fe95a984163689dcb55e0`.
Normal worker: `80a285ddb7b291ef12af850b00a6dcd6981f3312966bf8532312a15e119f0d4d`.
R127 native log: `1c06f3d5f483d4df7db977f01cd917211168aab2e42950a284fc1c6319f663fa`.

Commands, per-case results and failed logs remain in their corresponding
`target/validation/b1-catalogue-*-20261201-r117`, `r122` and `r127` directories
and recorded Screen state directories. R132 copied all 10,528 admitted source
entries (234,863,466 bytes), checked their bytes/modes and original membership
before/after copying, and made that copy read-only. R127 used that exact copy for
runtime resources and reverified it and every collected artifact before/after
execution. Subsequent checkout edits do not enter this acceptance scope.

## Limits and continuation

The new Engine/public-exclusion `/3` follow-up is separate work and is not
accepted by this `/2` receipt. Continue its actual public-consumer observations,
the complete supported class profile, base/edit coverage, immutable positive
phase binding and distinct Work/settlement/queue lifecycle. Behavior, exact-view
human Q2, general authored approval, historical worker migration and the complete
Bob plans remain open. No green hosted CI or all-platform execution is claimed.
This ledger was updated after the frozen inputs; installed uptake of changed
embedded ledger prose is not part of this receipt.
