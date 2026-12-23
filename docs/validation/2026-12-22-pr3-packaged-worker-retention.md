# Exact packaged worker files: bounded retention prerequisite

Date: 2026-12-22. Base HEAD: `683225f5f353b5a44e4e8ebe873e9406eb02e627` plus the exact [reviewed source hashes](2026-12-22-pr3-packaged-worker-retention.json).
Status: the file-storage/startup slice below is independently accepted on Darwin and Linux. B2-06/B2-07 worker/native dispatch restoration and the temporal dependency gate remain open.

## Change and ownership

The existing HostRuntime `PackagedExecutableImage` now retains its exact captured bytes in an installation-supplied archive, addressed by the complete checksum. A staged bounded copy is authenticated, synchronized and published without replacing an existing entry. Existing collisions/corruption fail. On Unix the archive directory must be a real private directory, a newly retained file is read/execute only, and file/directory synchronization is checked. Restoration verifies the requested checksum and creates another private executable copy; an absent or corrupt original never selects the current worker instead.

Ordinary Composition startup binds this existing image owner to `storage_root/native-executable-originals` before publishing worker-dependent definitions or starting/admitting global execution. A regular file occupying that directory causes explicit startup failure. Same-image review copies preserve the archive binding. The architecture filesystem guard permits only the three inspected archive/captured-image/directory-sync opens in the existing image child; counterexamples continue to reject unrelated reads.

No new artifact service, registry, permission grant, migration, task replay or second global VM is introduced. Existing private-task and Pure worker-checksum refusals remain intact. The running native-host image/vtable is a separate owner; this work does not load an old Rust vtable in a new application.

## Actual validation

Both hosts use actual freshly compiled all-feature test executables with opt-level 1, debug information level 1, debug assertions and overflow checks. Six distinct cases pass on each host, with zero failed or ignored:

- Three new image-owner cases: exact old bytes survive owner/source replacement; corruption/collisions cannot be substituted; invalid bounds/unbound identities and another archive are refused.
- One unchanged bounded/private packaged-copy case.
- The existing actual PostgreSQL source-inspection caller, extended to observe startup retention, restore the actual worker from its archive and run its real nonexecuting parser. It preserves current policy/live-limit assertions and the identity of the already running global service.
- A new actual PostgreSQL startup-refusal case for an unusable archive.

Strict all-target/all-feature Clippy with `-D warnings` passes for HostRuntime and Composition on both hosts. The actual native architecture batch passes 33 cases, including the narrowed filesystem exception and its unrelated-read counterexamples. Workspace formatting and patch whitespace checks pass. No unaffected whole-suite rerun is attributed to these scoped checks.

The native storage cases passed in r2267; native strict/architecture passed in r2281. The positive native caller actually passed in r2294, but its supervisor then rejected macOS PostgreSQL process-title spellings. Independent r2295 reading preserves that successful harness and the captured owned-process end. Its monitor kept each PID's latest row, so earlier path/parent observations can be lost after reparenting/title changes; provenance relies on the reviewed ownership filter and real isolated fixture, not a reconstructed complete ancestry history. The corrected refusal-only r2296 monitor retains those observations and passes. The already successful positive case was not repeated for this monitor correction.

Linux r2292 successfully built and archived both real test programs and the Composition split-debug files. The supervisor stopped before any test/PG start because an unrelated historical Python/model-oracle venv had expired after host recovery. These six cases invoke no Python/model oracle. Corrected r2305 verifies and reuses the successful build, executes all six cases, confirms orderly dedicated PostgreSQL/owned-process ending, removes only its stopped own fixture, then passes strict Clippy. It does not rebuild or fabricate an oracle. Existing model/oracle qualifications are not expanded by this result.

## Retained evidence

The independent reader is `target/validation/pr3-worker-retention-combined-read-r2299.py`; its accepted result is `/Users/ollama/brassclaw-target/validation/pr3-worker-retention-combined-r2299.json`. The qualified source manifest SHA-256 is `1c0f10c92ba5eb4ab918c290ed06cc98c91425501541fe7cb5b33936d7ef2836` (coalesced source payload r2290, same runtime bytes as r2275). Native storage evidence from the earlier r2268 source remains applicable because its image-owner source bytes are unchanged.

| Actual artifact | SHA-256 |
| --- | --- |
| Darwin Composition test program | `8864ef46d2ccd394947b43e9ced82535407dcae59b9e3f66d53bcdad2b9727e3` |
| Darwin actual worker | `08cd5e8592d0068752777ba89c2713ef9c45b6010f5acdff7feed33f277c5196` |
| Linux Composition test program | `a9a13b6ee1654519ffec4beac4c0302fe8a4b1949aebb4d405f39a5d51788dda` |
| Linux HostRuntime test program | `5f9813d4de49884ff391838a48223efc8531e16efed818ecfa25652c833d6b1d` |
| Linux actual unchanged worker | `6abbc36cf90bc9dcc97323dd274aee2dca36fbcaa8525cc6c2e2b1e0e7512ea4` |
| Linux closed execution/strict evidence archive | `16c931981f870d44432d65a8272e0d9444c0036c4e20332588cdbbd72f4fb7c6` |

Linux artifacts remain under `/root/.cache/codex/pr3-trigger-cron-r1185-lkck3nhw/evidence-r2292`; r2305 case/strict evidence is adjacent. The completed Composition test codegen cache was retired only after actual program and all its recorded split-debug bytes were authenticated in retained archives and no process used that unit. HostRuntime codegen/debug bytes remain in place; its archive of freshly emitted debug files is not claimed to be a complete dependency-debug closure.

Final Screen notifications for r2296 and r2305 actually arrived, were accepted and their sessions ended in the recorded socket directory. The r2292 failed supervisor remains recorded separately from its successful compilation. PostgreSQL was dedicated to these fixtures and stopped normally; no existing development/production database, system setting or foreign process was changed.

## Remaining gate

These results establish exact file retention/restoration, the actual nonexecuting utility caller and startup refusal. They do not establish old-task/global-VM restoration, compatible native dispatch across application replacement, Windows crash durability, a supported upgrade/drain contract, the maintained temporal migration, component activation or green dependency CI. Continue the existing [B2 artifact/continuation owner](../../Repair_bob_2_v3_at_k3.md) and [connected dependency-health plan](../plans/subplan_step_b1_ci_dependency_health_of_bob1.md); keep checksum refusals and required checks effective. There is no Main merge/release or advisory waiver in this acceptance.
