# PR #3: current thread/run visibility and original deep links

The two Engine-group visibility cases started the removed CLI and expected
v1 engine-thread synthesis APIs. Current WebChat v2 persists an explicit
SessionThreadRecord; completed execution run IDs remain attached to that thread.
The current listing service scopes records to the authenticated caller, and the
actual React `/chat/:threadId` route reads that thread's persisted timeline.

The first migrated case completes two distinct qualified literal-reply runs on
one new chat thread. A complete bounded cursor listing must add exactly that
thread to the baseline and contain neither run ID. The second completes two
separate original threads, verifies each exact finalized assistant message and
run reference through the protected timeline, then opens both real Chromium
deep links. Each must render exactly its own original assistant text and exclude
the other thread's marker. Empty histories, an unrelated thread or substituted
DOM/API cannot pass. These cases do not restore or certify retired engine-thread
creation, v1 transcript synthesis, background missions or cross-user authority.

R871 ran the entire module: **2 passed, no failures or skips, 37.59 seconds**,
including the actual Chromium deep-link case. Log SHA-256: `4fce8189dc9aaa40b84598b8ee0b2cbd4b6803f07a216c99253e09c13987c7c0`.
R870 was rejected by the source preflight because an incorrect full commit hash
was passed to the runner; no product or test process ran in that failed packet.
Its original diagnostic is retained, and the retry used the actual Git HEAD.

R871 retained reviewed head `4c08d530ca01fe9d2d75da71df0d36ea8e890e4b`
plus the visibility-module edit. It reused accepted R821 Modal product job
`1e2a4d92-4ef6-4a25-b5d5-3814c4df1c0b` with executable SHA-256
`dbd8cc6a55bed9a361302e3de6294d53cfea452e5cb449bb6c6b2c9713ec711f`.
Nineteen exact source differences were retained; later Rust corrections are
not claimed compiled into this product. Relevant thread/list/timeline/React
owners match the reused program. Source membership/bytes/modes and artifact
identities matched before and after the invocation. No remaining invocation
group process or postmaster was found after orderly fixture shutdown. The final
notification was accepted and received, and the Screen socket ended. Runner and
acceptance remain under `target/validation/pr3-current-thread-visibility-r871`.
