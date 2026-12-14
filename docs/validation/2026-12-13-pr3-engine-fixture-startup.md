# PR 3: owned startup for the remaining Engine fixtures

Five Engine/Gateway/Google fixture constructors still invoked the removed
`--no-onboard` entry point, waited for `/api/health`, left output in unread
pipes and could kill a product before deleting its temporary state. They now
reuse the existing `start_gateway`, authenticated live-status readiness,
operator model/Prefix qualification, complete logs and acknowledged
`stop_gateway` helpers. Their temporary directories use the existing lifecycle
guard. No legacy engine, permissive Tool policy or chat-secret ingress is added.
The two browser fixtures also use the existing React shell/composer readiness
contract rather than the removed global SSE flag. Their contexts now close even
when navigation or readiness fails. Idle current chats need no run SSE stream.

R1070 runs three existing HTTP consumers on the immutable accepted R909 Apple
product and its actual companion worker. All three fixture setups reach the
current gateway and complete synthetic model qualification. The original test
bodies then fail on retired Skill listing, Extension OAuth setup and chat-thread
creation endpoints. The result remains **three failed**, with zero setup errors;
no scenario assertion or timeout is removed or weakened. All own process groups,
processes and PostgreSQL PID files are absent afterward, and selected source and
both executable hashes remain unchanged. The final notification is accepted and
actually received; the Screen socket ends.

Native receipt: `target/validation/pr3-engine-fixtures-native-r1070/result.json`.
Product SHA-256:
`03ae5a19b31fd4cb88d94d78f24ac915cabcbbe2d3c6616a0b5944e94d450396`.
Actual companion SHA-256:
`550ec5fb6d50b1638a4687d06e08562e32df8c1b18ceedbafccae414e8c9c14e`.
This qualifies fixture transport against that supported product; later Rust
changes are not compiled into this reused executable.

[Linux R1072](https://github.com/chtugha/brassclaw/actions/runs/49322995099)
uses the exact `36c5ab918` CI executable and worker. The same three fixture
setups succeed, and the same three unchanged test bodies fail (82.23 seconds).
Acknowledged teardown reports no fixture errors or directory-recovery warnings;
this workflow does not independently collect a post-test process inventory.
The original executable pair remains byte-identical. Product SHA-256:
`505e54e57e3d6dded73d9a6026d1eecf3ff0ff0047b013d8d67b34dbe7cf28e0`.
The Screen command exits one, its final notification is accepted and actually
received, and the socket ends.

R1071 never starts pytest: Ubuntu-latest selects a different runtime ABI and its
package feed has no `libxml2` candidate. The private qualifier is corrected to
the same Ubuntu 24.04 image already used by the retained PostgreSQL gates.
The R1071 failure is retained, not counted as a scenario failure or success.
R1069 likewise stops before tests because the selected historical executable
had already been archived; R1070 selects the verified available R909 product.

R1075 exercises the remaining module-scoped and isolated Skill-install
constructors in actual Chromium against the same immutable R909 Apple product.
Both complete gateway/model qualification and render the authenticated React
shell and composer. The original install and invalid-link test bodies then fail
while reading the retired `/api/skills` route: two failed, zero setup errors,
75.26 seconds. No install request reaches an external registry. A 180-second
outer pytest ceiling is used; neither case reaches it. Original scenario
assertions and their internal deadlines remain unchanged. Both executable
hashes and the complete selected Python source remain unchanged. Own process
groups, processes and PostgreSQL PID files are absent afterward.

[Linux R1076](https://github.com/chtugha/brassclaw/actions/runs/49327226472)
executes the same two Chromium consumers against the original `36c5ab918` CI
executable pair. Both fixture setups and rendered-page readiness succeed; both
unchanged bodies fail at the same retired Skill route (58.68 seconds, zero setup
errors). The executable-pair hash checks pass. Acknowledged teardown reports no
fixture errors or resource-recovery warnings. As in R1072, this qualifier does
not independently collect a post-test process inventory. Both Screen helpers
exit one; their final notifications are accepted and actually received, and
both sockets end.

All five constructors now have native and Linux startup observations. Guided
Auth retry, Skill install/activation, external Google/MCP dispatch and the
complete Engine group remain unaccepted. Startup success does not establish
those workflows or turn these five failed cases green.
