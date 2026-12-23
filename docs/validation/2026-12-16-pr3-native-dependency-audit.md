# Native dependency audit after the Docker Hub startup failure

The original `ea903fac9cc9f236f3480eaf5eaa9c7290109aab` Code Style run
[`49897391791`](https://github.com/chtugha/brassclaw/actions/runs/49897391791),
job `153775142866`, failed while building the cargo-deny Docker action.
Docker Hub returned HTTP 429 before checkout or the audit ran. Its exact original
log is retained in `pr3-ci-watch-r1450/deny-ea903-raw.log.gz`; raw SHA-256:
`c391fe09a25b3a553095f20e12e0851a9f00d2f0e545562768495d9f77991789`.
This job does not establish a dependency-audit result for that head.

The workflow now uses the repository's existing pinned
[`taiki-e/install-action`](https://github.com/taiki-e/install-action/blob/3f74d7c16a4242f1c95561e98edc25d36adb4375/action.yml)
to install `cargo-deny@0.20.2`, with checksums enabled and fallback disabled.
Version `0.20.2` is the same version selected by the replaced
[pinned Dockerfile](https://github.com/EmbarkStudios/cargo-deny-action/blob/b66acf5e9fe20f8aba065be86778a8a4c846f902/Dockerfile).
The native command retains the previous action's log level, root manifest,
all-feature scope and `check` command. Job conditions, other jobs and `deny.toml`
are unchanged. No advisory waiver or lower audit version was introduced.

Validation on 2026-12-16:

- `actionlint 1.7.12` accepted the changed workflow; `git diff --check` passed.
- Screen `pr3-native-deny-parallel-20261216-r1453` ran the actual native audit
  concurrently on macOS and the authorized Linux test host. Each audit exited
  **1**, reporting only **RUSTSEC-2026-0543** for Chrono. Both reported
  `advisories FAILED, bans ok, licenses ok, sources ok`.
- macOS used the installed `cargo-deny 0.20.2`. Linux downloaded the actual
  `0.20.2` release binary, verified its archive against the pinned installer's
  manifest checksum, and executed it against the retained source. Root manifests,
  lockfiles and audit policy were verified against `ea903fac9`; the retained
  source map predates that commit and includes its separately qualified Control
  lock correction. The workflow edit does not alter those dependency inputs.
- Neither audit changed the checked manifests, lockfiles or policy. Both owned
  process groups ended. The final Screen failure notification was received,
  RPC acceptance was checked separately, and its actual socket disappeared.

The independent receipt is
`/Users/ollama/brassclaw-target/validation/pr3-native-deny-parallel-r1453/accepted.json`.
That directory retains both actual audit logs and their hashes. The Linux
release archive SHA-256 is
`9f12ed4c49936e09b48bf862b595cde2fe64fcbd9d74dfacac6131ca824c8d5f`.
The reviewed pinned action defaults and release-manifest evidence are retained
in `target/validation/pr3-native-deny-upstream-r1453.json`.

This removes the Docker Hub dependency from audit startup. Execution of the
installer and revised workflow on a GitHub runner remains a separate CI check.
The actual Chrono advisory is still unresolved; these results do not establish
green CI or a completed Chrono migration.
