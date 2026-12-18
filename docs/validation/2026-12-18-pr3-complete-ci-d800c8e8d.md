# Complete original PR #3 CI at d800c8e8d — 2026-12-18

The complete original matrix for published head `d800c8e8dceae9ec10016b01189a43364b0f65ac` has ended: **68 successful checks, six failed checks and four skipped checks**. All 78 preceding check names remain present. Every one of the six workflows ran on its original pull-request attempt 1; none was rerun or cancelled. This is a complete observation of failing CI, not a green qualification claim.

The tested integration checkout was `a5e3744b28484f9fef6ce6911c9d88cef0f0730b`, with parents `86ee91b341ae1f735510bc73bd4f12c0cd0313c8` and the published head. Its tree `af22dc57939ed0c1fd591804c4c6bc604ef3dd0f` is identical to the published head. This evidence does not cover later local Secret-inventory or Gmail-policy changes.

## Actual executed inventory

| Original suite | Verified result |
| --- | --- |
| Composition, all eight partitions | 2,010 distinct scheduled and executed names: 2,003 passed, zero failed, seven existing ignored |
| Native Linux | 47 distinct actual passes, zero failures/ignored; four harnesses with 10/5/8/24 passes |
| Native Intel | The same 47 distinct actual passes, zero failures/ignored; the same four harnesses |
| Intel Screen installer | 19 distinct actual passes, including the corrected helper-heartbeat case |
| Features E2E | 11 passed, six failed |
| Auth E2E | 26 passed, 22 failed, seven existing skipped |
| Engine E2E | 21 passed, 29 failed |
| Style | Formatting, all-feature Clippy, CLI smoke, platform boundaries and production panic guard passed; cargo-deny failed for RUSTSEC-2026-0543 |

The Composition schedule preserves the complete preceding 1,995-name set and adds exactly the fifteen qualified native/Manual retirement-page cases. It includes all 1,738 library names and 272 integration names. Each partition's actual execution names and harness totals were independently compared with its original scheduler marker. The seven ignored names are unchanged. No failed partition or missing Rust case was converted into a pass.

Every named Features/Auth/Engine outcome matches the preceding complete head. The six failed checks are those three E2E children, the E2E aggregate, cargo-deny and the Style aggregate. Tests (Reborn), Regression, Scope and Classification succeeded. The original Intel installer failure and consequent Tests aggregate failure from the preceding head have recovered. Other E2E children retain their successful results.

Original workflow links: [Tests](https://github.com/chtugha/brassclaw/actions/runs/50229992246), [E2E](https://github.com/chtugha/brassclaw/actions/runs/50229992183), [Style](https://github.com/chtugha/brassclaw/actions/runs/50229992249), [Regression](https://github.com/chtugha/brassclaw/actions/runs/50229992342), [Scope](https://github.com/chtugha/brassclaw/actions/runs/50229992156), [Classification](https://github.com/chtugha/brassclaw/actions/runs/50229992149).

## Retained proof and limits

Canonical evidence is retained under `/Users/ollama/brassclaw-target/validation/pr3-ci-watch-r2124`: all eight original `partN-raw.log.gz` files and parsed schedules/results, `checked-summary-current.json`, the integration-tree receipt and all-six-workflow attempt metadata. Original job logs were downloaded once and reused by the independent reader. The Native Linux/Intel, installer, three failing E2E children and aggregate receipts bind exact named cases to their original job, head and checkout.

Native Linux raw-log SHA-256: `ede44ae2450d03f44aa7e8a1d23dc513d05b9cc2d8efc36327ed17a9a54d24d2`. Native Intel: `46cb5a531143bd4a64f1985378e7256252702e44ae1180891823dc5b49e1b34a`. Intel installer: `ba17a37ab6bd7780808c48e73ead0bb8604658700c8cc02c38407bc2e61bc2a0`. Tests aggregate: `835580df9152a86d85f3cecf9c54d8ba93cab687e67fbd8c7548b75e96bc3ab6`.

Both original Screen completion messages were actually received, their final notifications were accepted and their sessions ended. Independent reader `pr3-ci-complete-accept-r2127.py` completed successfully in Screen r2180 after those facts were checked. Its final message was received/accepted and that session ended too. The watcher itself correctly exited 1 because E2E and Style failed; the inventory reader's exit 0 establishes complete capture and verification only.

Remaining E2E migration, the connected Chrono/retained-worker migration, public uninstall and broader v3 gates remain open. No live external Google qualification, installed component activation or full v3 completion follows from these results. See the [preceding complete receipt](2026-12-18-pr3-complete-ci-7129534e0.md) for historical results.
