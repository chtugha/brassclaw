# Reborn harness and implementation map

Start with [the implementation/ownership index](../implementation-status.md)
and [development policy](../development-policy.md). Implemented boundaries and
recorded acceptance are distinct from target architecture and deployment.

Component authoring follows [recipe.md](../../recipe.md), [skills.md](../../skills.md),
[tools.md](../../tools.md) and [toolskills.md](../../toolskills.md).
[simplified_v3.md](../../simplified_v3.md) governs the authorization target.
Older boundary contracts describe compatibility callers where not superseded.

| Concern | Existing owner / entrypoint |
| --- | --- |
| Runtime and global Monty wiring | [Composition](../../crates/brassclaw_reborn_composition/CLAUDE.md) |
| CLI and installation | [Standalone binary](../reborn-binary.md), [operator guide](../operator-guide.md) |
| Native product adapters | [Product adapters](../../crates/brassclaw_product_adapters/CLAUDE.md) |
| Tool/extension integration | [Building a tool](../extensions/building-a-tool.md) |
| Existing boundary vocabulary | [Contract guide](contracts/AGENTS.md) |
| Browser/E2E harness | [E2E guide](../../tests/e2e/README.md) |
| Trace fixture support and its substitutions | [Trace fixture guide](../../tests/fixtures/llm_traces/README.md) |

PostgreSQL is the supported persistence backend. Historical libSQL parity and
`reborn-integration` branch observations are not new implementation requirements.
Use actual Cargo targets/features and caller-specific evidence; neither fixture
existence nor a source-only check establishes full runtime or deployed support.
