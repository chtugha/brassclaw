# Native application originals and selected consumers — 2026-12-23

Status: scoped local checks accepted. Final Root-fixture checks and required hosted
PR CI remain separate. The [companion receipt](2026-12-23-pr3-native-application-and-consumers.json)
records actual programme, source, execution and archive identities. Published
commit 0a2db49b20d6888159d6066cca47a7d7e4103f8a is the base context, not a claim
that these uncommitted migration checks ran against that published tree.

| Existing target | Applicable retained passes | Fresh corrected passes | Covered cases |
| --- | ---: | ---: | ---: |
| HostRuntime native image | 7 | 1 | 8 |
| Composition native Source/startup | 2 | 1 | 3 |
| CLI trace commands | 22 | 0 | 22 |
| Architecture | 32 | 1 | 33 |
| Total | 63 | 3 | 66 |

The original r2585 batch ran 66 named cases: 63 passed and three failed, with
zero ignored or unavailable cases. Those failed records remain failures. The
reviewed r2587 correction changed exactly three paths; r2588 re-executed exactly
the three failing names successfully. Independent readback checked all retained
programme gzip hashes, actual named outcomes, the exact source boundary and normal
ending of observed owned processes. The table does not claim 66 fresh executions.

## Actual retained behavior

The installation owner archives the actual loaded native application, using its
captured descriptor and existing verification mutex, beside the exact packaged
worker before worker-dependent catalogue publication. Size is checked before
hashing or archive creation; invalid limits and an unbound worker cannot create
an archive. Existing copies are checked and preserved. The actual loaded-image
case verifies exact normal/idempotent retention, refusal of corruption even when
a valid original already exists, and survival after the private source/owner ends.

The real temporary-PostgreSQL Source caller verifies both exact images, normal
Source registration and live policy/resource limits. The existing unusable worker
archive refusal remains qualified. The corrected native-corruption case verifies
the actual Build(InvalidConfig) startup error, untouched corrupt bytes and zero
published boot catalogues. Neither a name nor a successful copy substitutes a
different native handler or worker. Startup transfers the exact shipped package;
it does not rerun installed component behavioral qualification.

The architecture failure was two file reads inside the native test module under
a combined platform/test condition. Separating its equivalent platform and
canonical test gates lets the unchanged production scanner recognize those real
test-only reads. No production reader exception or lint suppression was added.

## Checks and boundaries

Fresh all-target/all-feature strict Clippy passes for HostRuntime, Composition,
Architecture, CLI, Ingress and TUI. Workspace formatting passes. Native test
programmes use opt-level 1, debug info 1, assertions and overflow checks; execution
is serial with the documented 16-MiB Rust stack. Dedicated PostgreSQL fixtures,
observed descendants and Screen sessions ended normally. Final RPC acceptance
and actual incoming notification were checked separately from build success.

The 181 TUI and 138 Ingress cases retain their earlier actual results only for
unchanged timestamp/product behavior. They are separate from the 66-case table;
changed native startup is covered by its own cases here. No whole-product or
all-platform completion is inferred from this local selection.

The [published original-application continuation](2026-12-23-pr3-original-application-continuation.md)
separately verifies real Linux pending and settled Source work using its actual
old application/worker pair and one global owner. Follow the
[operator procedure](../operations/retained-application-generations.md).
New-application native compatibility, authored catalogue base upgrades, fatal
server crash checkpoints and unresolved effects retain their separate requirements.
Root fixture migration and final-head required hosted checks are not certified by
this native receipt.
