# PR 3: current Skill catalogue and instance Tool policy

## Change and scope

The feature matrix still exercised the removed ClawHub installation surface and
per-operation approval cards. The current supported UI presents installed Skills
and global Tool allow/block policy with result limits. The existing scenario files
now exercise those actual product APIs and React pages. No matrix group is removed,
no case is skipped, and no legacy runtime or permission grant is restored.

`test_skills.py` checks the real installed class-1/2/3 catalogue, excludes protected
class-10 and historical class-50 rows, exercises keyboard expansion and navigation,
and checks original detail bytes after collapse/reload without HTTP mutations.
It does not claim registry installation or the intentionally hidden search toolbar.

`test_tool_approval.py` checks persisted allow/block revisions, reload, restored
reply dispatch, stale-write rejection, invalid API/UI limits, exact unsigned
64-bit limit text, clearing a limit, and three ordinary chat inputs (`yes`, `no`,
`always`). Those words reach the model and correlated durable chat; they do not
grant permission. Each policy fixture restores its original policy and limits.
Historical browser-injected operation gates are replaced by these current
contracts, rather than represented as supported approval-card behavior.

## Observed acceptance — 2026-12-13

Normal repository Pytest fixtures ran Chromium against a real dedicated product
and temporary PostgreSQL, with the synthetic model configured through operator
APIs. Product SHA-256 was
`e75b57440995f56b593f7ee0cd07f74aa83b5f94390ce4c79abe35a65e1f029b`;
its actual companion worker was
`8e15a6eec2fa4591cf617ca635ac28a818d70160b34cecaa74d76c3f276f797a`.

| Evidence under `target/validation/` | Actual result | Log SHA-256 |
| --- | --- | --- |
| `pr3-current-e2e-r788` | All three Skill cases passed | `72b48413cb1565b5fbe93526a09a27579a9d7b3f39eef9f710c0ae391cabcc55` |
| `pr3-current-e2e-r791` | Five Tool-policy cases passed; the API case failed on an incorrect expected HTTP status | `7113fd209074ccdc138a4be4f526eb7a89f7c1407e81a546e16ddaa39286de05` |
| `pr3-current-e2e-r793` | The corrected API case passed, including stale CAS and all four invalid limits | `9ab44b26e8498855df04d2f2af5b3dedc32fb97f75d1817dcfa89a97b19706c7` |

The sole R791 correction expects Axum's actual typed-body rejection, HTTP 422,
instead of HTTP 400; the request and runtime did not change. The five unaffected
passes remain applicable. This establishes six distinct Tool-policy cases, not
six passes in the originally failed whole-file run. Normal shutdown left no
owned process group or PostgreSQL postmaster in these receipts.

Actual kernel denial without model replay is separately covered by R790's native
`global_no_match_reply_obeys_live_tool_policy_without_model_replay`, with the newly
compiled serialization graph and worker. Browser evidence above uses the earlier
product and does not certify the serialization update, unrelated Extension/OAuth
matrix entries, external model quality, or the complete v3 cutover.
