# PR 3: Provider Admin fixture follows installation and deactivation

The existing read-facade test assumed that first use of a genuinely new tenant
returns an empty provider inventory. V140 intentionally initializes canonical
provider definitions once. The fixture now creates and deactivates one real
operator provider before its first administration read. The initializer retains
that managed inventory, and repeated reads must not resurrect its tombstone.
Reactivation, alias lookup and authoritative database-only reads remain tested.

Deleting a provider also atomically clears selections naming its canonical ID or
aliases. The alias-collision case now requires that cleared selection and verifies
that the surviving provider is still discoverable but unselected. An explicit
operator write selects its canonical ID before the original status assertion.
Corrupt identity, malformed definition and unavailable configuration-table checks
remain. Production initialization, deactivation and read code are unchanged.

The native R1065 run uses the actual isolated PostgreSQL implementation and
current optimized test profile: one test passed, none failed or ignored (2.327
seconds), strict integration Clippy and actual formatting check passed. The full
selected source stayed unchanged throughout that run. Its private PostgreSQL
instance and process group settled; the final notification was accepted and
actually received, and the Screen socket ended.

Fixture SHA-256:
`6070b5adeab0007657e8b78200526490d11803c993a8df435c3eda890ef7bac3`.
Native test program SHA-256:
`485dc0d7d129079e114a3bf0db5a078635b08b6e2309b6ca7835f6aab83e64da`.
Receipt: `target/validation/pr3-provider-admin-native-r1065/`.

R1058 and the provider portion of R1062 remain failed historical runs: the first
correction exposed the second stale deactivation expectation. Their original test
programs and diagnostics are retained. The corrected Linux R1064 qualification
passes the same exact fixture: one test passed, none failed or ignored (4.092
seconds), with strict affected integration Clippy. All private PostgreSQL/process
resources settle; final notification is accepted and actually received, and the
Screen socket ends. [Run 49315666212](https://github.com/chtugha/brassclaw/actions/runs/49315666212)
uses program SHA-256
`05ddc4c5c6ee70e43d79865d8abbff84b44640b27fa384227748eeed003215a2`.
The verified report is retained at
`target/validation/pr3-provider-admin-linux-r1064/verified-remote-result.json`.
