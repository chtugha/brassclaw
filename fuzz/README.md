# Root fuzz target status

The root manifest refers to `fuzz_targets/fuzz_tool_params.rs`, which is absent.
Do not run or claim coverage from that stale target. See the existing
[README.md](../crates/brassclaw_safety/fuzz/README.md) for the Safety-owned targets.
Their coverage does not establish general Tool-parameter fuzz coverage.
