# Complete original CI for a603: Composition passes; other gates remain open

This receipt applies to published PR #3 head `a60302494d7257f098b86c4ff3e85ec49305ff36`, branch `codex/b1-catalogue-qualified-phase`, original workflow attempt 1. It does not certify later uncommitted changes or complete public uninstall, private Auth-original settlement, dependency migration or the v3 cutover.

## Observed result

All eight original Composition partitions in [Tests (Reborn), run 49966387053](https://github.com/chtugha/brassclaw/actions/runs/49966387053) completed successfully: **1,898 scheduled and actually executed case names; 1,891 passed, zero failed, seven existing ignored**. The execution inventory preserves all preceding 1,888 names plus exactly five managed-refresh cases, four captured-account-writer cases and one actual metadata COMMIT-acknowledgement deadline case. The seven ignored names are identical to the preceding complete matrix; no case was removed or newly ignored.

The preceding sole Composition startup failure, `runtime::tests::qualified_source_review_tests::native_qualified_pure_source_rejects_swapped_subject_base_and_dependency`, is included and passes in this complete run. The repair separates full retained executable/source verification from the unchanged persistence deadline; the original failure remains recorded in the [preceding CI receipt](2026-12-17-pr3-complete-ci-startup-failure.md). No job retry, case suppression or timeout increase was used to obtain this result. The [focused account/startup receipt](2026-12-17-pr3-captured-account-and-startup-deadline.md) retains the separate local and remote artifact checks.

| Partition | Passed | Existing ignored | Job | Original log SHA-256 |
| --- | ---: | ---: | --- | --- |
| 0/8 | 237 | 1 | [original job](https://github.com/chtugha/brassclaw/actions/runs/49966387053/job/154014235666) | `b55249f5ef34a5a536e586e8ac989f61a9480a0846942c4d13b798039bc9e863` |
| 1/8 | 236 | 2 | [original job](https://github.com/chtugha/brassclaw/actions/runs/49966387053/job/154014235732) | `95571131f28073d11ebdbb44e8e719b649d1f721a4ea1592c49060ad0fafd1e6` |
| 2/8 | 236 | 1 | [original job](https://github.com/chtugha/brassclaw/actions/runs/49966387053/job/154014235837) | `d4b2eaf8d73d7b187e99ea173d35d288913090e4fc73dfa41563a808f9ed9fb3` |
| 3/8 | 237 | 0 | [original job](https://github.com/chtugha/brassclaw/actions/runs/49966387053/job/154014235756) | `080ca8155a9f5e1014445864b72baf16f9b49e05ad241cbc08bca60670aeac03` |
| 4/8 | 234 | 3 | [original job](https://github.com/chtugha/brassclaw/actions/runs/49966387053/job/154014235809) | `34c5fa56c6e99c873696c2acfbef2a7db582262d1dda1e7a1c586fd0a49729bc` |
| 5/8 | 237 | 0 | [original job](https://github.com/chtugha/brassclaw/actions/runs/49966387053/job/154014235733) | `8defd42ba4ae67d360ea1a2da19291993d3dadd5c973d7aa271c9d80fb79a4b2` |
| 6/8 | 237 | 0 | [original job](https://github.com/chtugha/brassclaw/actions/runs/49966387053/job/154014235816) | `90f48f49a3bf83b15a4782a01760e1c5040548ec67ebced4ef2e86ec108e78dd` |
| 7/8 | 237 | 0 | [original job](https://github.com/chtugha/brassclaw/actions/runs/49966387053/job/154014235780) | `fe6fb4a0c863d2b4211e79800b50eedfff4c9b0228c798be7c90aac276737b01` |

## Remaining CI outcomes

All six original workflows and all **78 checks** are terminal: **65 success, nine failure and four skipped**. Overall CI remains red. The nine failed checks comprise the following original failures and their aggregate gates:

- Code Style: the no-panics scanner classifies 26 helper calls in two child modules already gated by test-only parents; direct inner test guards are locally prepared and checked, but absent from the published head covered here. The unchanged scanner's actual original failure is preserved. The all-feature cargo-deny audit fails solely on Chrono/RUSTSEC-2026-0543; bans, licenses and sources pass. Its aggregate gate also fails.
- Reborn E2E: Features has six failures/11 passes, Auth 22 failures/26 passes/seven existing skips, Engine 29 failures/21 passes. Their exact 57 failed-node sets match the preceding head. The three original suite failures and their aggregate gate remain failures; they require connected product/scenario repair.
- Tests: Intel-macOS native Composition fails during the pinned Rust 1.96.0 download because `static.rust-lang.org` DNS resolution fails, before compilation or any test execution. This is separate from the successful eight-partition Composition matrix. The original Intel failure and Tests aggregate failure remain red. No current Intel test count is claimed.

## Evidence and supervision

The existing collector captured each closed partition log once, then the independent acceptor verified the raw SHA-256, exact scheduler selection, every actual execution name, all harness totals and the retained ignored-name set. It also checked the complete predecessor inventory and the ten additions against the emitted qualified library. Earlier in-progress diagnostic probes remain explicitly partial and are not used as final job evidence.

Local retained evidence is in `/Users/ollama/brassclaw-target/validation/pr3-ci-watch-r1524/`: `part0-raw.log.gz` through `part7-raw.log.gz`, their `part*-completed.json` records, `composition-complete.json` and `checked-summary-current.json`. The qualified library lists 1,626 names; the complete matrix also executes 272 other target case names.

The CI watcher ended with exit 1, correctly reflecting failed workflows; the inventory collector ended with exit 0, establishing collection rather than green CI. Both final notifications were accepted and actually received, and both Screen sessions ended. Their unchanged original workflow/job outcomes remain available on GitHub.
