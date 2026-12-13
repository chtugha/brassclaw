# PR #3: current HTTP acceptance on the designated Linux test host

R880 executed **18 cases, all passed, no failures or skips, 423.60 seconds** on
the operator-designated `brassclaw2` Linux x86_64 test machine. Selection: all six
current Recipe lifecycle cases, all seven global Tool-policy cases, both current
model-output/intent cases, the Auth startup diagnostic and protected Manual-token
reference case, and the actual Extension activation/restart case. The unchanged
120-second CI per-case deadline remained in force. Browser cases were not selected.

The exact executable/worker pair came from authenticated GitHub Actions artifact
`16694570425` (`brassclaw-reborn-e2e-binary`), produced by
[build job 151215376682](https://github.com/chtugha/brassclaw/actions/runs/49156522495/job/151215376682).
The downloaded ZIP matches GitHub's SHA-256
`669b6a7ea51e2f0365e0f5afe76461edeea780112f125872b7f6749577020f71`.
Build logs show merge commit `16482d5f3334d5265246827ff911ea8a525afa26`,
whose GitHub Git tree `4fb2c3d16d91ec0c47708662a5878bd7450ab219` exactly
matches published head `398eb70b3fddb77a454560d22ad379c3929f6576`.
The executed product is the root `brassclaw` compatibility entrypoint over the
same current CLI library; it was built with `brassclaw/libsql`, not rebuilt or
replaced with the macOS program.

| Retained input | Bytes | SHA-256 |
| --- | ---: | --- |
| `brassclaw` | 438757168 | `93fd37e6f442d8a57bb56b11ca181da2f9ab32ddf7743fe4b452e23848083ea5` |
| `monty_worker` | 85066544 | `1e24564a3ffce5a025e57c9df97ab8228ca4dfbc18446288b6d5c649007065d4` |

Tests ran from an immutable Git export of reviewed head
`a1c525b375958db892e290ab51e611e7f126c49c`, archive SHA-256
`2c68a482967cd5a255b98e092d4c5c4765aed45a942655268884f5f9693e59f1`.
The source difference from the compiled head contains only the reviewed E2E and
unembedded validation/scope prose. All captured source-file bytes and both
artifact hashes were verified before and after execution. Subsequent local
README and OAuth callback edits were not part of this exported selection.
Python 3.13.5 was used with the same seven pinned direct E2E dependency versions
as the macOS acceptance environment; complete observed dependencies are retained.

The existing remote checkout and services were left in place. A new private
export at `/var/tmp/brassclaw-pr3-linux-current-r880` used the existing unprivileged
`dietpi` account, cleared inherited environment, private HOME/TMP and dedicated
temporary PostgreSQL clusters with separately allocated loopback ports. No
system/account setting, existing database, model server or deployed product was
changed. Only the controlled loopback model transport was used. Resource checks
retained the disk floor and PostgreSQL reserve.

Orderly fixture shutdown left no process associated with that export and no
postmaster marker. SSH and test exits were zero. Full logs and the independently
checked evidence archive were read back locally; test-log SHA-256 is
`a867f8244403ec3e6b1df4212d41fc7fd010de358838d9db43625aaef0cb5b52`.
The Screen notification was accepted and received, and its socket ended.
Evidence remains under `target/validation/pr3-linux-current-r880`; the dedicated
remote export is retained for comparison. This acceptance does not turn the old
hosted Auth/Engine group results green or establish successful external OAuth,
raw Echo/Time exposure, arbitrary Tool execution or the full Composition suite.

## Mounted OAuth callback boundary (R884)

The three subsequent current callback cases also ran against that exact GitHub
executable/worker pair on `brassclaw2`: **3 passed in 22.69 seconds**, no errors
or skips, with the unchanged 120-second per-case deadline. They cover foreign
state followed by legitimate denial/replay rejection, unknown original versus
unavailable provider preparation, and original PKCE retention across foreign
user/invocation/session callbacks. See the [scoped callback evidence](2026-12-13-pr3-current-oauth-provider-denial.md)
for the contract and the earlier macOS observations.

The new immutable export captures reviewed head
`bfaa7a002dae7cce699be308865206e6fda9da9a`; source-archive SHA-256:
`85f4af5c006f6042594aa82333b85c63a1799eb5512a87cc2e7768ed8b176d0e`.
Only reviewed E2E and unembedded prose differ from compiled head `398eb70b3`.
The existing R880 Python environment was reused read-only; its complete package
freeze matched the original receipt before and after execution. No dependency
installation or remote checkout mutation was needed.

The new private export `/var/tmp/brassclaw-pr3-linux-oauth-scope-r884` ran all
product/test/PostgreSQL children as the same unprivileged user with cleared
environment and private HOME/TMP. Source bytes and program/worker checksums
matched before/after. Orderly shutdown left no export-associated process or
postmaster marker; test and SSH exits were zero. Existing service PIDs 878 and
903 were still present after the run. The accepted completion notification was
received and its Screen socket ended.

Test-log SHA-256:
`9d148d6c8afea4a0b1ce5475e440800952b1478f541a26adf198af9da4e44e85`.
Read-back evidence-archive SHA-256:
`4ce07ab71295a74612266cca1daa6d6ba8bc85960435d741c35c8c078a55a748`.
Complete evidence remains under `target/validation/pr3-linux-oauth-scope-r884`;
the remote export is retained. These are three additional selected cases,
not a repeated full matrix or successful external token-issuer acceptance.
