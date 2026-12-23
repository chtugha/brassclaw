# PR 3: canonical installation seed inventory fixture

The standalone installation fixture expected an obsolete mutable row inventory.
The canonical constructors already seed the retained `file_exists` Tool usage;
its name was missing from the test's exact ordered list. After correcting that
list, fresh native R1027 exposed stale six-table totals. No seeder, component
body, qualification record or installed-instance workflow is changed.

The fixture now expects the actual canonical output of the two unchanged
seeders in an empty scope: Tools 32, ToolSkills 39, PythonCode 132, Skills 182,
Recipes 141 and ExtensionCatalogues 33. Separately retained runtime definitions
are not additional mutable installation rows. This count correction does not
weaken the exact Tool list, idempotency, every system table's validation status,
canonical legacy status repair, operator-edit refusal, authored pending status,
safety-text checks or original authored revision preservation.

[Fresh Linux R1033](https://github.com/chtugha/brassclaw/actions/runs/49290048528)
compiles the actual integration target with default profiles (opt-level 1,
debug assertions and overflow checks enabled). The full affected case passes:
one passed, zero failed, zero ignored, 7.42 seconds. Its two canonical seeder
source hashes are independently guarded before and after the case. Its sibling
migration-rejection case is unchanged and reuses the completed 577aa78f9 CI result.
All child process groups and private PostgreSQL resources settle. The final
Screen notification is accepted and actually received; the session has ended.

R1027 remains a failed intermediate result rather than being relabeled success.
No current full-PR green CI, component authoring approval or installed uptake is
inferred from this integration fixture.

- Qualified private snapshot: `7cb88de3055b8544756e26d139ad545c008bff67`.
- Fixture SHA-256: `cac20c79ac5d43d558f85348dd089b752cb8ef643f358f8d190cc5765fb936e0`.
- Bootstrap constructor SHA-256: `7e5914ebc62e9eace15a6913177355293106e17218ae382db1cab704d2639eed`.
- Host constructor SHA-256: `745803eaaf4733f3a570af4aa69d44a21d0417bfc2cd52f760e0f5c794e77311`.
- Actual test executable SHA-256: `bc4465b06afb18710a89cdd77932aad90bbe0664f420ad807e3ad8266d76a067`.
- Case log SHA-256: `451889135b8b21d6bddcdc97edeb1c55f705bcdbe44c6360f03acfff16162fcc`.
- Artifact 16753932855 ZIP SHA-256: `34b9e3259b95a7f336a2615c04933eec1535940e898f57c639f98963b3fa6b1c`.

The authenticated archive remains on GitHub. Its full metadata and case result
are retained locally in `target/validation/pr3-r1033-remote-artifact.json`.
