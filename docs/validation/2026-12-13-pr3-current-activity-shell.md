# PR #3: current shell navigation and actual Automations list

The Engine group's two shell cases used a retired approval fixture, legacy DOM
tabs/global SSE state and `/api/engine/missions/summary`. Current React routes
deliberately hide Missions and Routines because their page adapters lack current
backend contracts. Automations is visible and calls the existing protected
`GET /api/webchat/v2/automations?limit=50` handler.

The two cases now verify that shipped shell contract through actual Chromium:
hidden Missions/Routines links and visible Chat/Automations navigation; then
navigation to Automations, a successful real bounded list response equal to a
direct authenticated backend read, the true empty-state render on the dedicated
instance, and absence of the retired activity strip. No route interception,
fabricated DOM or substitute backend is used. No schedule is created or fired.
This establishes navigation/readback, not background mission execution, legacy
operation approval, job endpoints or scheduler execution. Those unsupported
capabilities are not made complete by this correction.

R867 ran the entire two-case module with **2 passes, zero failures or skips,
35.74 seconds**. Actual test log SHA-256:
`ddcefd213d20be93e17a83dc0846216623170a02da9d1ae54bee269005238de8`.
Execution retained reviewed head `398eb70b3` plus this Python edit, reusing
accepted R821 Modal product job `1e2a4d92-4ef6-4a25-b5d5-3814c4df1c0b`:
program SHA-256 `dbd8cc6a55bed9a361302e3de6294d53cfea452e5cb449bb6c6b2c9713ec711f`.
The relevant React assets, scoped Automations owner and current gateway fixture
match that program. Seventeen exact source differences were recorded; later
Rust observation/activation corrections and unrelated tests/prose/CI are not
claimed compiled into the reused executable.

Source membership/bytes/modes and product/worker identities matched before and
after execution. AST parsing and whitespace checks passed. Actual runner and
acceptance are under `target/validation/pr3-current-activity-shell-r867`. No
postmasters or invocation-group processes remained after orderly cleanup. The
final notification was accepted and received, and the Screen socket ended.
