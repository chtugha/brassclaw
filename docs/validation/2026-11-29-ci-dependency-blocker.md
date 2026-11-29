# Existing dependency gate exposed by resumed B1 integration

Main commit: `66cc40fff51b3e00c8def54086666a402ded5251`.
Workflow: [Code Style](https://github.com/chtugha/brassclaw/actions/runs/46265406946).
Failed job: [cargo-deny, 141354214216](https://github.com/chtugha/brassclaw/actions/runs/46265406946/job/141354214216).

The actual command is `cargo deny check --all-features` through the existing
pinned action. Its report says advisories FAILED; bans, licenses and sources OK.
The failure is not in the newly changed B1 code. No dependency was upgraded or
policy suppressed while the private-preparation build held its source freeze.

Verified against the original job log and primary RustSec pages:

| Dependency in the lockfile | Report | Actual remediation requirement |
| --- | --- | --- |
| chrono 0.4.45 | RUSTSEC-2026-0543, unmaintained, all versions | Migrate direct and transitive consumers; no patched version |
| chrono-tz 0.10.4 | RUSTSEC-2026-0555, unmaintained, all versions | Migrate timezone consumers/data contract; no patched version |
| url 2.5.8 | RUSTSEC-2026-0592, nested blob origin stack overflow | Verified patched release >=2.5.9 |

Primary sources and the exact ordered work are retained in the
[required dependency subplan](../plans/subplan_step_b1_ci_dependency_health_of_bob1.md).
The broader migration includes native PostgreSQL codecs, cron, serde features,
standalone manifests and the vendored Monty datetime implementation; a lockfile-only
or direct-import-only change cannot establish completion.

GitHub accepted the direct Main push but explicitly reported a bypass of two
pending required checks. That is recorded as a publication result, not successful
CI. Future integration must use the existing required-check PR/merge path;
do not change protection rules, add admin flags or call a failed gate green.

The completed Code Style run also reports successful Formatting, Reborn CLI
smoke tests, production panic checks, gateway boundaries and both default and
all-features Clippy. Its aggregate remains failed because cargo-deny failed.
The separate Tests (Reborn) run `46265406987` was still running at inspection;
do not infer its result from these completed jobs.

The source/lockfile inventory is retained at
`target/validation/b1-ci-dependency-inventory-20261129/inventory.json`:
51 manifests with relevant declarations and nine tracked lockfiles were read.
The root lockfile has 47 direct reverse edges to Chrono; this source inspection
does not establish which optional edges are enabled. Cargo feature resolution
must wait until the current serialized acceptance build has ended.
