> **Current scope / source correction — 2026-11-26 (F111):** Frozen prioritization arithmetic erratum: 41/3 = 13.6667, not 8.7. The three ranking scores are 49/2 = 24.5, 44/4 = 11 and 31/8 = 3.875. Preserve the archived SKILL.md original; use these corrected calculations only when explicitly reusing that historical template. Current scope: [implementation-status.md](../../docs/implementation-status.md).

# Historical Bob skills

Archived on 2026-10-31 from `.bob/skills/`. These files are historical development
workflow snapshots. They are not supported skills, current architecture guidance,
validation requirements or entry points for any current BrassClaw version.
Do not install, invoke, synchronize or reuse them as current instructions.

All eleven skill bodies were preserved byte-for-byte, including the GitHub
workflow corrections made before archival. Each former `SKILL.md` is named
`SKILL.historical.md` here so that it is not a discoverable skill entry file.
The active `.bob/skills/` directory was removed at that archival checkpoint.
A later local untracked `.bob/skills/` directory is separate working material,
not evidence that these frozen snapshots were reactivated. Do not delete or
synchronize either set merely because names match. Current entries require their
own source/policy review; this archive remains historical.

Archived workflows:

- `add-sse-event`
- `add-tool`
- `fix-issue`
- `pr-shepherd`
- `respond-pr`
- `review-crate`
- `review-pr`
- `ship`
- `trace`
- `triage-issues`
- `triage-prs`

The independently maintained commands under `.claude/commands/` are outside this
archive. This archive is not their source or mirror; matching names do not imply
that their instructions, interfaces or architecture are interchangeable.

For current development, use the repository-root `AGENTS.md`,
`docs/development-policy.md`, `docs/implementation-status.md` and applicable active
skills/subsystem guides. Do not update these snapshots to track later versions.
