# Explicit native originals before read-only restoration

Accepted supporting subplan 27 correction. Ordinary startup transfers shipped
validation. Two private Structure/Pure tests incorrectly assumed it had created
native installation observations. Their purported readback therefore created a
fresh parser intent and correctly failed the complete unchanged-audit assertion.
R161 reproduces this failure with the unchanged R156 executable: 53.401s, actual
native PostgreSQL, clean owned resources. The only new audit evidence is an
incomplete `kind=q1`, `succeeded=false` intent; no grant is inferred from it.

The tests now explicitly prepare real native installation originals before
capturing invocation counts or reducing acknowledged settings. Preparation and
readback share the same existing observer, with no alternate implementation.
The original complete audit, pool-one restoration, terminal pruning and zero
additional native invocation assertions remain unchanged. Production installation
continues to transfer validation; the new helper and call are test-only.

## Actual acceptance

R165: Composition all-target strict Clippy, features postgres,skills-db,test-support,
--locked and -D warnings passes in 28.898s. Log SHA-256:
`6c88bbb103e4bc941640319c42af328c148b1b9bc0294b1dafa1378f573ad55e`.

R166: Modal job `6da3537a-b3fc-471b-847f-74b47fd39f2e`, existing image
`im-qm70mVr4NTtFZgxk748qWZ`, Rust 1.98.1, eight CPUs/32 GiB, provider limit
5400s, no automatic retries. Apple Composition libtest build and verified
collection pass. The initial R164 invocation was refused locally for its missing
explicit target; no remote job ran for that invocation. R167 preserves the exact
admitted source, manifest `5b4ac41ef59bff61f396cd1792d6b1a421138ab2b2c96dd21015bf621ec1d5db`.

R168 runs the actual collected program on macOS, with its normal worker and
complete immutable source checked before/after. Both exact private caller tests
pass one case, zero failed/ignored:

- `native_private_structure_recipe_joins_original_inventory_definitions_contracts_and_sealed_observer`:
  76.073s; log `5907edd5bbdeba3b4cf8f0f0ae4217e2d60014ecf916fa63ba89169c809f59ed`.
- `native_private_pure_structure_recipe_checks_all_exports_and_hidden_host_calls`:
  64.924s; log `0e780276213dad0725658f4e9521ba7d5f2aed71d38ea6bc1497ea5f88e5da98`.

Executable: `fcc306363c160ae50c38878ccabcd647a8e36bdb5c978f8817574b32f57c2b8a`.
Worker: `80a285ddb7b291ef12af850b00a6dcd6981f3312966bf8532312a15e119f0d4d`.
Owned PostgreSQL fixtures stop orderly; no owned processes or postmaster files
remain. Completion notifications were received and their Screen sessions ended.
Evidence: target/validation/ci-structure-original-strict-20261203-r165/,
ci-structure-original-snapshot-20261203-r167/ and ci-structure-original-native-20261203-r168/.

Full hosted CI, complete candidate Q1/approval and all Bob plans remain open.
The independent large queue authoring timeout is not repaired by this fixture.
Ledger edits alone establish no installed uptake.
