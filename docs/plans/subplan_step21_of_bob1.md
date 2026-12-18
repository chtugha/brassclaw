# B1 integration prerequisite — exact regression-test change detection

Status: implementation and scoped local acceptance complete; hosted CI pending.
This repairs PR #3's actual failed
`Regression test enforcement` gate before continuing subplan 20/19. It does not
change component qualification or treat a CI heuristic as behavioral evidence.

## Observed defect

Run `46668434326`, job `142716672227`, rejected actual edits to existing Catalogue
qualification assertions in a file gated by `#![cfg(test)]`. The workflow relies
on added attribute strings, Git whole-function context and the first test module
line. These do not identify the actual test scope, and the final fallback also
misclassifies later production code as tests. The local commit hook duplicates
part of this logic and lacks that fallback entirely.

## Ordered repair

1. Reuse `scripts/check_no_panics.py::line_test_contexts`, including its Rust
   lexer and cfg semantics. Add one shared regression-change helper. Read actual
   committed PR endpoints, or the Git index for the existing hook. Do not rely
   on the mutable working tree, `_tests` filename guesses or literal attribute
   strings in comments. Preserve the existing root `tests/` fixture policy.
2. Compare added lines with their real complete-file test scope. Resolve refs to
   commits and use the actual merge base for PRs. Keep Git arguments separate;
   disable external diff/text conversion. Errors fail closed, not as success.
   Pure deletions and production code after a test block are not added tests.
3. Replace only the duplicated detection sections in the workflow and hook with
   that helper. Preserve their existing fix/risk/exemption/explicit-skip policy;
   use no skip marker, label or weaker policy to pass this PR.
4. Add meaningful grammar/scope and real temporary-Git regressions: edits inside
   existing tests/file-level test gates, compound cfg, lookalike attributes,
   production tails, staged versus unstaged content, committed endpoints,
   renames/spaces, and absence of test additions. Run these and the reused
   scanner regressions. Reproduce the actual PR comparison locally.
5. Inspect the complete staged diff, document scope and commit/push the repair
   through the existing PR. Verify actual CI outcomes separately. Do not rerun
   Cargo solely for these development scripts. Resume the complete Catalogue
   profile/phase work; this gate does not close B1, B2 or B3.

## Executed result

The shared helper is connected to both actual callers. Eighteen regressions pass,
including the real hook in dedicated temporary Git repositories; all eleven
reused scanner regressions pass. The exact previously failed PR comparison now
finds its changed test code. YAML and all shell bodies parse. No skip marker,
label, filename-only Rust exemption or changed risk policy was introduced.
See [the scoped receipt](../validation/2026-12-01-regression-test-scope.md).
