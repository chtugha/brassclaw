# PR #3: current rejection of an unadvertised model Tool proposal

The legacy max-iterations case started the removed CodeAct CLI and could pass
on a canned sentence mentioning an iteration limit even when no Tool loop ran.
It now exercises the current model gateway's explicit advertised-surface guard
in `brassclaw_reborn/src/model_gateway.rs`. The unchanged mock's exact
`issue 1780 loop forever` trigger proposes raw Echo when the request includes
Tools. The test verifies that actual request has a nonempty advertisement
excluding Echo, and that exactly one provider request leads to a correlated
failed run with only the original user message persisted.

A distinct qualified literal-reply run then completes on the same thread.
Its exact finalized assistant message and correlated completed projection must
appear without another model request. The earlier failed original stays intact
and receives no assistant reply. There is no raw Tool execution, automatic
permission grant, replay or fabricated success sentence. This is advertised
capability rejection and failed-run custody, not acceptance of an old 30-round
cap or all current resource-budget boundaries.

The module also retains the previously accepted typed intent-text case's body
unchanged. Both cases now use the existing independent managed gateway fixture.
R878 ran the full module: **2 passed, no failures or skips, 70.16 seconds**,
under the unchanged 120-second per-case CI deadline. Reviewed HEAD was
`6689a2b9a6eb857a068f028cb98ca4ffc387ab02` plus the module edit;
its SHA-256 is
`a0362b4c6f18b7737c373e9d02ccb0a1f1bb09a08ba87d47369f592a748a4ec6`.

Fresh R873 product job `b713a9c4-e83b-447f-801d-ddd8b94ffe8b`
was reused with executable SHA-256
`fd08a6c5275a517c1f4518aecfce25a8270818d4dbf3698816bbb33d0f01f84a`.
All compiled inputs match its capture; six exact noncompiled test/prose
differences are recorded. Sources and artifacts match before/after execution.
Orderly shutdown left no invocation-group process or postmaster. R878 exited
zero without signal/error; its final notification was accepted and received,
and the Screen socket ended. Runner, complete log and its SHA-256 are retained
in `target/validation/pr3-current-model-rejection-r878/result.json`.

No production owner, component, guard or CI selection changed. The required
Engine matrix still selects the module. Other historical Auth/Engine cases,
the full Composition run and temporal advisories remain separate open work.
