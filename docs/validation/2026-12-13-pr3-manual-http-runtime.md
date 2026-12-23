# PR 3: manual original HTTP uses the acknowledged runtime

Published `4472b2d53` Composition partition 0 executes
`native_manual_http_original_setup_and_reference_use_the_actual_factory_owner`
and receives HTTP 503 at its first original-setup request. The test only builds
`RebornServices`. The actual PostgreSQL factory deliberately supplies an unbound
`AcknowledgedPrimitiveSettings`; the complete runtime installs the bootstrap
snapshot and binds the live acknowledged owner before ingress. Manual setup
reads that owner for its expiry and backend deadline, so the service-only
fixture cannot establish a ready HTTP caller. No fallback policy is added.

The test now builds the actual runtime with its original native PostgreSQL,
encrypted Secret owner and authenticated tenant/agent/project, takes product
Auth from `build_webui_services`, and retains the original protected Router.
All original assertions remain: original identity/expiry, repeated setup,
conflicting flow, absent account before submission, secret publication,
changed-secret rejection, raw-value rejection on continuation, reference-only
completion and revoked-account preservation. It explicitly drops its Router
and completes runtime shutdown before the private PostgreSQL owner is dropped.
No model request is needed for these management calls.

Native R1119 freshly compiles the HTTP integration target and passes all 44
actual cases in 20.183 seconds, with zero failures or ignores. Strict target
Clippy and formatting pass. Its own process group and private PostgreSQL
instances settle; source and executable identities remain unchanged. The final
Screen message is received and its socket ends. The default test-profile
executable has optimization level 1, assertions and overflow checks enabled;
its SHA-256 is
`8f8c0c828a1e8577bf76f81fab9d0b03acbce10df06dca8f092d100383fd44f6`.
Commands, the source manifest and actual results are retained in
`target/validation/pr3-manual-runtime-native-r1119/`.

[Linux R1120](https://github.com/chtugha/brassclaw/actions/runs/49372716723)
independently builds the same one-file correction on checked Root
`7621617abd089e1d10f44ab1deff12933ad71efe`, runs the complete 44-case target,
and applies strict target Clippy. All 44 cases pass in 19.308 seconds, with zero
failures or ignores; strict target Clippy passes. Source and program identities
remain unchanged and every own process group/PostgreSQL instance settles. The
final Screen message is received and its socket ends. The freshly compiled
default-profile executable SHA-256 is
`5307eafad7ea792c6eb4611b4de5b2990338409cf71cb62be6549cec31921a8a`;
its actual companion worker SHA-256 is
`5709bb11f6a9293a66608d1c515c84af9dae3b184d6879d2f55bccb166559eb1`.
The runner result and workflow steps are retained in
`target/validation/pr3-manual-runtime-linux-r1120/`. Private dispatch workflow/
helper files are qualification tooling and are excluded from the PR.

The separate validator preparation race has its own
[receipt](2026-12-13-pr3-validator-preparation-race.md); complete PR acceptance
remains open.
