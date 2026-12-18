# PR #3: current global Tool-policy dispatch and restart

Seven legacy Engine approval cases expected the removed CodeAct startup,
per-operation approval API and chat-word permission grants. Their replacements
reuse the existing policy API helpers and restoration fixture from
`test_tool_approval.py`; each runs an independent real managed gateway/PG owner.
No production policy, permission, component, timeout or SSE limit was changed.

The current cases connect public policy persistence to actual execution:

- Reply Deny blocks two separate threads. Each ordinary No-Match makes exactly
  one observed model request, then emits a correlated failed projection with
  only its original user message persisted.
- Bare `yes`, `no` and `always` remain ordinary model inputs and cannot grant
  the blocked Tool or change its exact saved policy revision.
- A stale Allow write returns 409; invalid result limits return 422 and cannot
  clear Deny. Subsequent actual dispatch remains blocked.
- An acknowledged whole-gateway restart retains Deny, the exact revision and
  result limit `9007199254740993`. A distinct new process then enforces Deny.
- Explicitly restoring Allow permits a distinct qualified literal-reply run.
  Its finalized original and completed projection are retained without a model
  call; the failed run is not replayed or supplied an assistant reply.

The existing completed-projection parser now delegates to the same parser with
an explicit terminal status. Real failed and completed frames exercise that
shared decoder; frame termination, cursor and run correlation remain required.
Cancelled/killed values are accepted decoder selectors, not newly executed
acceptance claims. The tests preserve the 120-second per-case CI deadline.

R877 ran the full migrated module: **7 passed, no failures or skips, 281.57
seconds**. Log SHA-256:
`e21f6fc541ba7352ab8c3ba385d6e743faffa3579f672e45e38a20341fe03b30`.
Reviewed HEAD was `843e9d68a74d696b85f45aa596de30b93fa33658` plus
the helper/module edits. The module SHA-256 is
`ae8da15cdc76f6784af0a4206939e953e6ad41224f800a21083a9372968ff124`;
helper SHA-256 is
`9dc33f9c80d6eff2128f2e564294ca55bbeedc65fbec30ed48ca6d7c66730e1c`.
Fresh R873 product job `b713a9c4-e83b-447f-801d-ddd8b94ffe8b`
was reused with executable SHA-256
`fd08a6c5275a517c1f4518aecfce25a8270818d4dbf3698816bbb33d0f01f84a`.
All compiled inputs match its capture; five exact noncompiled test/prose
differences are recorded. Sources and artifacts match before/after execution.

The earlier R876 probe failed after actual Deny enforcement because its helper
was incorrectly given the expected reply instead of the original user prompt.
That failed packet remains unchanged. R877 corrects the argument and additionally
executes the completed-projection branch and full policy/restart cases.

R877 exited zero without signal/error. Orderly shutdown left no invocation-group
process or postmaster. The final notification was accepted and received, and its
Screen socket ended. Runner and receipt remain under
`target/validation/pr3-current-policy-lifecycle-r877`. This is current global
policy acceptance, not operation-approval cards, arbitrary Tool execution,
tenant-wide uninstall authority or completion of the full Engine CI group.
