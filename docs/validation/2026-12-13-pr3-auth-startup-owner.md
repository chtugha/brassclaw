# PR #3: retained Auth fixtures use the current gateway process owner

The shared PAT/Google/Notion scenario starter still passed the removed
`--no-onboard` flag, polled removed `/api/health`, discarded all output and
waited 60 seconds after an immediate CLI exit. It now reuses the existing
`start_gateway`, authenticated JSON/process-exit readiness and acknowledged
`stop_gateway` owners. Complete logs remain outside temporary fixture homes.
The existing model/Prefix fixture qualifies the synthetic provider through
actual operator APIs. No legacy Skill-directory loader or removed chat/gate
endpoint is restored or certified by this lifecycle correction.

The existing protected Manual-token reference case now uses this repaired
starter. It must create a real setup original, submit the synthetic PAT,
receive a non-nil opaque credential reference, continue the same original,
and reject raw secret fields on reference-only continuation. A new actual-CLI
regression passes an invalid host and requires exit code 2, the original CLI
parse error and complete log paths within ten seconds. No PostgreSQL marker
may be created by that rejected invocation. Neither test substitutes a child
script or fabricated response for the product.

R869 ran both cases: **2 passed, no failures or skips, 35.18 seconds**.
Test log SHA-256: `5e55307b6f860b58f7ce875050b4f5e9f2134b5570b4d929dd3cad3b7cc4bd50`.
The nine existing gateway-process custody unit cases also passed (1.091s).

The run retained reviewed head `3895cd480ae031c08b8dba032889eb14f31e3761`
plus the two reviewed Python edits. It reused accepted R821 Modal product job
`1e2a4d92-4ef6-4a25-b5d5-3814c4df1c0b`, executable SHA-256
`dbd8cc6a55bed9a361302e3de6294d53cfea452e5cb449bb6c6b2c9713ec711f`.
Eighteen exact source differences were retained; later Rust corrections are
not claimed compiled into this product. Relevant current CLI/Auth handlers
match the reused program. Source membership/bytes/modes and artifact identities
matched before and after the invocation. No remaining invocation-group process
or postmaster was found after orderly fixture shutdown. The final notification
was accepted and received and the Screen socket ended. Runner and acceptance
are under `target/validation/pr3-auth-startup-owner-r869`.
