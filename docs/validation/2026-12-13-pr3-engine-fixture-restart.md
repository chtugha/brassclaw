# PR 3: retained Engine fixture configuration

At published head `4472b2d53`, three later Engine scenarios fail during provider
setup with HTTP 409. The same fixture starts successfully in isolation, both
natively (R1110) and with the exact published Linux product artifact (R1111).
A bounded native reproduction starts the original fixture, closes it, then
starts it again on its own retained home. The second provider POST fails with
409 in R1112; both native process groups and PostgreSQL instances settle.

The fixture retained its home but discarded its successful configuration
original. It generated a new provider mutation with no expected existing
provider revision. The provider owner's revision check correctly refuses that
new edit. This is separate from the scenario bodies' retired API failures.

The fixture now retains its original request, mutation identity, provider
revision, authenticated publication reference and qualified Prefix identity.
On restart it resolves that exact provider mutation through the existing API,
checks the original revision and both desired/effective publications, then
resolves the original Prefix activation. It neither creates a replacement
mutation nor regenerates or requalifies the Prefix. Mismatched originals fail
the fixture. Other callers' first-start behavior is unchanged.

R1113 passes both complete native fixture startups in 65.275 seconds using the
immutable accepted R909 product. Its unchanged provider owners qualify this
Python fixture change, not newer whole-product Rust. The source and executables
remain unchanged during the run, all private resources settle, the final Screen
message is received and its socket ends. All 19 scenario bodies in the affected
module remain AST-identical to the published head. No original assertion or
deadline is removed or relaxed.

The independent Linux restart check uses the exact published `4472b2d53` product
from artifact `16791182288`, with archive SHA-256
`c29272dc75edef9f27010d09f549a2de730257ae201b0ebc0c624f7c4b23b40b`.
[R1114](https://github.com/chtugha/brassclaw/actions/runs/49364350020) passes
both complete starts in 37.866 seconds, preserving source and executable
identities and settling every own process group and PostgreSQL instance. The
actual product SHA-256 is
`88b49ef113a323aa158bb41aeee51209a76cf50a3354984157077997533cefce`;
its worker SHA-256 is
`abf7b7235180da5c08ca93f0d63924be7f4aa7f83f106f101eb1b8cedc75fd32`.
The final Screen message is received and the socket ends. The private observer
workflow and temporary bounded probe do not enter the PR. This receipt does not
establish guided Auth retry, legacy Skill installation or complete Engine
acceptance.
