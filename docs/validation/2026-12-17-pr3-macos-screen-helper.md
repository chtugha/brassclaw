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
