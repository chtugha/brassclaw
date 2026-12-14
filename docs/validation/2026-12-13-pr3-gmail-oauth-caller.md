# PR 3: native Gmail OAuth usage setup caller

The preceding integration fixture creates one generic Google account with an
unbacked secret handle, then expects Gmail setup and activation to be complete.
The current packaged Gmail definition has three distinct OAuth requirements.
A generic configured account does not select or complete these usages.

The replacement positive case lives in the owning crate's default native tests,
under `runtime/tests/gmail_oauth_setup.rs`. This keeps its controlled issuer
transport private, following the existing Auth caller-fixture boundary. No
public test-only secret/provider configuration API is introduced.

The case builds the actual PostgreSQL runtime and WebUI facade, installs the
canonical Gmail package, and reads all three projected requirements. A real
stored generic account with all three scopes initially satisfies none of them.
For each exact requirement, the authenticated setup route creates an original
OAuth flow with an explicit new-account target. The test follows its actual
state/PKCE authorization URL through the public Google callback. Only issuer
HTTP replies are controlled; native flow, account, encrypted secret and usage
selection owners remain the runtime's existing ports. The provider client reads
the same acknowledged primitive settings source. All three requirements become
provided, activation succeeds, and exactly three token exchanges occur.

This establishes controlled native setup/activation, not a live Google issuer,
Gmail dispatch, token refresh, guided chat Auth retry or uninstall cleanup.

## Native result

R1103 passes the original positive case with zero skips in 34.982 seconds.
Strict affected library Clippy and formatting pass. Its own processes and
temporary PostgreSQL instance settle. The source remains unchanged during the
batch; its final Screen notification is received and its socket ends.

Actual default test-profile library SHA-256:
`f620e19d361632a490edeeacad075b3561e76870c907db7def063c5f8e01d103`.
Actual companion worker SHA-256:
`8e15a6eec2fa4591cf617ca635ac28a818d70160b34cecaa74d76c3f276f797a`.
This executable uses the preceding startup owner. The subsequent catalogue
startup allocation repair requires its own normal-production-linked evidence.

[Linux R1104](https://github.com/chtugha/brassclaw/actions/runs/49357526967)
freshly builds and passes the same positive case in 26.173 seconds, with zero
skips, strict affected library Clippy and unchanged source/program identities.
Its actual default-profile library SHA-256 is
`2379356e3d6be62d19954a5c9718d5f01f3f11a6a15bafe804e524bfebca19f0`;
its companion worker SHA-256 is
`5709bb11f6a9293a66608d1c515c84af9dae3b184d6879d2f55bccb166559eb1`.
All own process groups and PostgreSQL instances settle. The completed workflow
and actual result are retained separately in
`target/validation/pr3-gmail-oauth-linux-r1104/`. Screen completion is accepted,
actually received and its socket ends. Like R1103, this case uses the preceding
startup owner; it does not claim whole-library or subsequent-owner acceptance.

R1117 subsequently passes this unchanged case on the combined boxed startup
owner and current Source codec, reusing R1115's actual native executable without
a rebuild. Its 30.140-second pass, exact identities and settled private resources
are recorded in [the canonical document receipt](2026-12-13-pr3-source-canonical-document.md).

## Preserved failures and public caller handoff

R1101 stops before compilation because the private qualification tree lacks its
published base in Git ancestry. A normal merge commit connects the already
reviewed base without changing the tree. R1100 compiles and passes Clippy/fmt,
but its actual case fails because the direct Router request omits host-provided
`ConnectInfo` required by per-IP rate limiting. R1103 supplies that same trusted
peer extension used by the real server; limits and assertions are unchanged.
The superseded Linux R1102 is cancelled once during compilation, before tests,
so the corrected private qualification can proceed. It is not a Linux pass.

After the native positive case passes, its obsolete public integration copy,
fake-account helper and now-unused imports are removed. Positive coverage moves
into the default library inventory rather than being skipped: that inventory
gains one case and the public target retains its other two cases.

The complete public target exposes a native stack-overflow abort during runtime
construction in R1105. Boxing only the caller futures still aborts in R1107.
Both leftover, positively identified private PostgreSQL instances are stopped
with `pg_ctl -m fast -w`; process and PID-file absence are confirmed. Their
initial failed settlement reports and follow-up shutdown receipts remain
separate. No assertion, deadline, thread-stack setting or production policy is
relaxed. The subsequent production allocation repair passes the complete two-case
public target, strict affected integration Clippy and formatting in R1108, with
all private processes settled. Its normal-production-linked executable and
measured stack-frame reduction are recorded in
[the separate startup receipt](2026-12-13-pr3-catalogue-startup-allocation.md).
