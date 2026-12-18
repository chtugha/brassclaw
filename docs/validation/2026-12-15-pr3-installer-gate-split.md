# Independent installer and Modal polling CI budgets

The published `e6ca3f3f9` macOS Intel Installer job
[152733053292](https://github.com/chtugha/brassclaw/actions/runs/49597879032/job/152733053292)
acquires a runner and passes the installer/uninstaller/helper operations. It then
exceeds its five-minute job budget while installing the pinned Modal 1.6.3 SDK;
the actual original-result polling tests have not executed. This is a deadline
failure, not another runner-acquisition failure.

The decoded log shows `cbor2 6.3.0` building a wheel from 17:09:48 to 17:11:22
UTC. The released package is implemented in Rust and publishes a Python 3.12
macOS ARM64 wheel but no matching Intel wheel; source installation therefore
requires compilation. [Primary package metadata](https://pypi.org/project/cbor2/6.3.0/).
The SDK version and its dependencies remain unchanged.

Move the existing Python setup, SDK installation and polling command into an
independent `modal-polling` matrix job. Installer and Modal polling each retain
a five-minute budget and both original Linux/Intel-macOS platforms. The aggregate
requires both matrix jobs before any docs-only or no-Reborn fast-path exit.
No command, action pin, platform, SDK version or existing test assertion is removed.
The polling cases use the actual SDK types with controlled result-read faults;
they do not start a cloud job.

Static validation passes actionlint. Reconstructing the old parsed workflow by
joining the moved steps and removing only the new required aggregate dependency
produces exactly the published workflow. Every other parsed field is unchanged.
The evidence is `target/validation/pr3-installer-gate-split-r1252.json`.

Actual hosted execution passes on published head
`3749e8a707b5b906246bcb6fca03ed8fb733ab65`: both
[Linux Installer](https://github.com/chtugha/brassclaw/actions/runs/49620899659/job/152815575875)
and [Intel macOS Installer](https://github.com/chtugha/brassclaw/actions/runs/49620899659/job/152815575826),
and both [Linux Modal polling](https://github.com/chtugha/brassclaw/actions/runs/49620899659/job/152815575098)
and [Intel macOS Modal polling](https://github.com/chtugha/brassclaw/actions/runs/49620899659/job/152815576208)
conclude successfully. The original complete 78-check result and independent
collection remain in native target `validation/pr3-ci-watch-r1259/`.
This establishes the four split gates, not full CI success or a cloud execution.
