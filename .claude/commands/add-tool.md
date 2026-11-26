---
description: Scaffold a new first-party tool or MCP integration with all boilerplate wired up
allowed-tools: Read, Edit, Write, Glob, Grep, Bash(cargo fmt:*), Bash(cargo clippy:*), Bash(cargo test:*), Bash(ls:*), Bash(mkdir:*)
argument-hint: <tool_name> [description]
model: opus
---

# Add a supported Tool usage

Start with a Recipe design and inspect existing PythonCode, Skills, ToolSkills
and registered primitives. Read [recipe.md](../../recipe.md), [skills.md](../../skills.md),
[tools.md](../../tools.md) and [toolskills.md](../../toolskills.md) before choosing an implementation.

1. Identify the existing workflow owner, typed inputs/results and effect boundary.
   Reuse a compatible approved usage and its retained export before adding a component.
2. If support is missing, identify the actual owning layer. Rust may supply a missing
   primitive or necessary runtime, persistence, binding, lifecycle or kernel support.
   Keep task sequencing in Recipes/PythonCode.
3. For first-party dispatch, inspect
   [first_party.rs](../../crates/brassclaw_host_runtime/src/first_party.rs) and the actual handler,
   schema and manifest in [building-a-tool.md](../../docs/extensions/building-a-tool.md). Follow that
   existing interface; do not copy a hypothetical handler signature or assume registration.
4. For an external MCP integration, inspect [lib.rs](../../crates/brassclaw_mcp/src/lib.rs).
   Its external runtime adapter accepts HTTP/SSE and rejects external stdio.
   Check the actual provider endpoint and host egress/credential contract.
   This client integration is separate from publishing an existing approved Skill
   through a qualified MCP-call Recipe and ordinary chat ingress.
5. Pin the supported definitions/associations/artifacts and preserve old task selections.
   Binding grants no permission; check current global Tool policy before dispatch.
6. Review the connected registration/binding/caller changes. Choose applicable checks
   using [development-policy.md](../../docs/development-policy.md) and [testing.md](../rules/testing.md).
   Report unavailable or skipped acceptance honestly; prose edits alone need diff/link
   checks, while changed embedded content follows its seed/integrity/execution owner.

The request's authorization governs the work; this entrypoint adds no extra
confirmation round or approval exemption. Catalogue drafts and successful compilation
are not qualified availability or activation.
