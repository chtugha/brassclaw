# Local-Dev Facade fixture uses its explicit runtime policy

The completed `edbf5146b` hosted Composition partition 2 reached the previously
blocked integration targets and exposed
`local_dev_builds_facades_without_production_claim` in `tests/facade_factory.rs`.
It failed with `retained capability requires explicit runtime and trust policies`.
The production refusal is correct; the fixture omitted its runtime policy.

The fixture now uses the existing public `local_dev_runtime_policy()` constructor,
as the current Local-Dev factory consumers already do. Its real Facade, product
Auth and `DevOnly` readiness assertions remain unchanged. No factory, policy,
authority, PostgreSQL fixture or production default changes.

R935 ran the exact failed integration case through `scripts/local_build.py`,
with `postgres,skills-db,test-support`: one passed, none failed or ignored.
The source remained unchanged; no owned process or PostgreSQL marker remained.
The Cargo log SHA-256 is
`7e763635cc723eb92939a1a4c12d4266c3f19a87e0194066cf15249ff10d97cf`.
Rustfmt passed. R936 passed strict Linux Clippy for the actual `facade_factory`
target with the same features and Rust 1.98.1, through the existing immutable
Modal build owner. The collected result is verified, return code zero; the
compiler duration was 411.62 seconds. This is compilation/lint evidence, not
execution of the Linux test case. Job
`9c595ee0-13d9-4d87-b937-b824eb99634d`, image
`im-PJ0tjsCK5ZGKv10Ya4klY7`, source manifest
`c926a0b9a9e74940b5d7f82249fe5c2c3d597b2b77465b3a04c1569a668a4b29`.
The Cargo log SHA-256 is
`0f18b883d214be4bc93254685e930676e8931d204b977a849d50f2313c8c7efc`.
Both owned Screens ended, with their final notifications accepted and received.

The complete preceding hosted run remains failed: 56 checks passed, 11 failed
and four existing checks were skipped. Its library inventory is 1,547 passed,
five failed and seven existing ignored cases (1,559 total). This fixture repair
does not certify those five library failures, the remaining Auth/Engine/Features
flows, dependency health or complete v3 support.
