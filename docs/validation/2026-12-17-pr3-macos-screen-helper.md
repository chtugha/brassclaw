# PR #3: pinned macOS GNU Screen setup

The published Intel installer job timed out while Homebrew built GNU Screen's
source prerequisites; the helper cases had not executed. The job now builds the
official GNU Screen 5.0.3 release, whose generated configure script avoids that
bootstrap chain. The existing job timeout and all nineteen helper cases remain.

The archive is pinned to SHA-256
`941c98ffecdca4bff4bbd1cd6f08fbd18967353affc46521040a999dafbd39a2`.
The script enables PAM, builds with two jobs and installs only the owned
executable with mode 0755. It does not run upstream system/setuid/terminfo
installation or modify system settings.

The actual script and actual resulting GNU executable passed **all 19 unchanged
helper cases on Darwin ARM** in r1848. Programme SHA-256:
`955bbe39413476c91850ab9c7e157628605ad1dae87826df0532384ebcadd1ab`.
Source/archive hashes, actual version, case execution and child-group ending are
retained in
`/Users/ollama/brassclaw-target/validation/pr3-installer-screen-native-r1848/result.json`.
These inputs are unchanged in the final refresh source snapshot. Completion,
notification receipt/acceptance and Screen ending were separately verified.

Hosted Intel uptake remains unverified until the next CI run. This local result
does not reinterpret the preceding Intel timeout as hosted ARM capacity loss.

## Hosted Intel follow-up

The first original run at `0695f638b3c5400daa1f2d063a535bd00fbe7f4a`
now confirms [the Intel installer job](https://github.com/chtugha/brassclaw/actions/runs/50164750224/job/154696852596).
It builds the pinned GNU Screen 5.0.3 release and actually passes all nineteen
unchanged helper cases, with zero failed or skipped cases. The original decoded
log and independently checked names are retained under the canonical target in
`validation/pr3-ci-watch-r1919/installer-intel-checked-r1929.json`.
This establishes hosted Intel uptake of the correction, superseding only the
pending observation above. It does not claim that the full new CI is complete.

The subsequently completed full run is recorded in the
[original CI receipt](2026-12-18-pr3-complete-ci-0695f638b.md); its E2E and Style
failures remain distinct from the successful nineteen-case Intel helper result.
