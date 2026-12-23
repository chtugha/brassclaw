# Modal test self-dev features — local refusal before paid execution

The successful [Catalogue test-package acceptance](2026-12-01-catalogue-rollback-qualification-seam.md)
identified an earlier collector refusal: Cargo's self dev-dependency enabled
`test-support`, but the original request did not declare it. The controller now
reads the actual selected manifest and refuses missing self-dev features before
source synchronization, SDK admission or paid execution. It also checks renamed
self dependencies and their defaults. It never silently changes the requested
command, implements another general dependency resolver or accepts unexpected
artifact features. The immutable worker and its activated image remain unchanged.

All 72 existing/controller and new preflight regressions passed in 1.074 seconds.
The 27 reused immutable-worker parser/collector regressions also passed in
0.856 seconds; their synthetic transport boundaries are not native acceptance.
The new pure manifest cases cover explicit/missing features, renamed self
dependencies, self defaults under `--no-default-features`, disabled self defaults,
all features, absence of a self dependency and the actual Composition manifest.
An existing activation test now reads its own temporary image/activation files,
not the operator's newly activated real test mode. The stale-image case supplies
valid feature input so it continues testing the actual image gate.

The actual CLI was additionally invoked with the original incomplete
`postgres,skills-db` declaration. It returned the explicit local refusal with
`--features=test-support`; the original job inventory remained unchanged. This
used no Modal compute. Result and full error output are retained in
`target/validation/modal-test-self-dev-preflight-20261201-r40/`.
Controller test output is `/private/tmp/brassclaw-build-preflight-r40.log`.
The real test activation was read back ACTIVE after the source change.

No Cargo run, image rebuild or repeated native acceptance is required for this
local controller check. The earlier real worker/package/PG evidence retains its
original scope. General native timeout shutdown, SDK result exceptions and
dependency-maintenance failures are not claimed repaired by this change.
