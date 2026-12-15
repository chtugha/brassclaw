# PR3: independent Monty lockfiles

The Common/HostRuntime/Resources timezone migration updated the root lockfile but
left the independent `monty_control` and `monty_v1_upgrade` workspaces stale.
On PR head `dc02f787b9d3acc529d16c0ca0d600db2b90f503`, the original Linux
and macOS control jobs and the upstream upgrade gate rejected `--locked`
before executing their tests. These are actual lockfile failures.

The correction changes only those two dependency graphs to match the reviewed
timezone dependencies. Existing unrelated package objects and the pinned Monty
source/allocator selections remain unchanged. No manifests, test selectors,
profiles, assertions or public CI gates change. Both offline locked metadata
resolutions pass locally. The separate production-panic scan correction marks
two existing queue helpers `#[cfg(test)]`; their test bodies remain unchanged.

## Actual Linux qualification

[Run 49412929654](https://github.com/chtugha/brassclaw/actions/runs/49412929654)
tested private candidate `07c9c929ff681ec8636b4545220a4dfdced4aeac`, based on
published `dc02f787b9d3acc529d16c0ca0d600db2b90f503`. Its temporary workflow
reuses the original public upgrade/control commands and their Rust 1.96.0,
features and profiles; the temporary workflow/helper are not PR changes.

- Upgrade/allocator gate: **24 tests passed**, and **1 legacy interpreter
  benchmark passed**, with zero failures or ignored tests. Both harnesses pass
  strict all-target Clippy.
- Linux control gate: **168 tests passed** across the original 12 control,
  scheduler, child/global/process/actor/flow/service/utility and actual
  PostgreSQL component/association targets. **19 retained IBS/input/Tool tests**,
  **1 stable Tool-policy test** and **1 actual retained built-in live-policy
  test** passed. All have zero failures or ignored tests. The original control
  and Engine strict all-target Clippy gates also pass.
- The unchanged production-panic scanner passes against the actual PR base.
  Final source identities match the admitted candidate.

The exact lock SHA-256 values are
`bf31c73ba603dadf64a32dcd128decdb8877ac8dbae374ad29f609c9f01ce7f8`
(control) and
`78bd0dfb2acadc8e503ee68dda5dbf364d150f2620e05881e50d788f348f783b`
(upgrade). The actual executables and their hashes remain in Actions artifacts
[16819831952](https://github.com/chtugha/brassclaw/actions/runs/49412929654/artifacts/16819831952)
and [16820415792](https://github.com/chtugha/brassclaw/actions/runs/49412929654/artifacts/16820415792).
The local result is `target/validation/pr3-leaf-locks-linux-r1163/verified-remote-result.json`.
Screen exited 0; its final notification was accepted and received, and its
session ended in the recorded socket directory.

This establishes the corrected independent Linux workspaces. It does not
establish macOS execution, a full green PR matrix, the unrelated pending
finish/shutdown change or removal of the remaining Chrono advisory.

## Trigger and Threads successor: both original control platforms

PR head `b039c84d34c59156bea3f42527c2d6447855fa6e` exposed another stale
`monty_control` lock after the checked Trigger Croner and Threads Timestamp-edge
changes. Both original control jobs rejected `--locked` before running tests.
The correction updates only that independent lock: Croner 5.0.1 and its Jiff
1.1.1 family, Trigger's existing nom edge, and removal of Threads' normal Chrono
edge. Existing unrelated package identities, checksums and resolved edges remain
unchanged; existing Jiff selections are explicitly disambiguated. The separate
upgrade workspace does not have these changed dependency edges.

[Run 49454373440](https://github.com/chtugha/brassclaw/actions/runs/49454373440)
qualified private candidate `c2a271e572f49b296cc0fef7258e438246b9bc89`, based on
`b039c84d34c59156bea3f42527c2d6447855fa6e`. Both the
[Linux job](https://github.com/chtugha/brassclaw/actions/runs/49454373440/job/152235552580)
and the [macOS job](https://github.com/chtugha/brassclaw/actions/runs/49454373440/job/152235552128)
passed the complete original control gate: **189 actual tests per platform**,
zero failures or ignored tests, including 168 control cases, 19 retained
PostgreSQL IBS/input/Tool cases and two kernel/live-policy cases. Both original
strict Control and Engine all-target Clippy gates passed. The ordinary Rust
1.96.0 commands, features and profiles were retained. Linux-only package
installation was correctly skipped on macOS.

The qualified lock SHA-256 is
`41c6ea5ffdc050a66f04c3f5acfdb74a55e687c04062733886a46ade0f75c8cf`.
Native offline locked metadata also passed. Actual job logs and platform
results remain in `target/validation/pr3-control-lock-platforms-r1196/`.
Inputs matched before and after the remote checks. Screen exited 0, the final
notification was accepted and received, and the recorded session ended.
Only the lock and this receipt enter the PR; its public workflows are unchanged.
This resolves these lock errors, without claiming the complete PR CI is green
or the remaining Chrono advisory is removed.
