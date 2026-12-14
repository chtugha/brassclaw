# PR #3: wait for the original Run completion before the next smoke message

The [gateway smoke job on 68b17831d](https://github.com/chtugha/brassclaw/actions/runs/49196437611/job/151345653008)
passed its Chromium shell case, then failed the HTTP sequence: the first actual
model reply was finalized, but its Run still reported Running when the second
message arrived. The gateway correctly returned `deferred_busy`; the test's
submission helper requires `submitted`. The complete failed log remains at
`target/validation/pr3-ci-68b-gateway-smoke-failure.log`.

The scenario now awaits the correlated completed Run projection through the
current authenticated thread SSE endpoint after each exact reply. It uses the
existing SSE/parser helpers and their existing budgets. It does not retry or
resubmit a busy message, accept deferred submission as success, change ingress
behavior or relax the 120-second CI case limit. The actual provider-request,
literal Tool reply and exactly-one finalized response assertions remain.

R900 runs only the failed scenario on the designated Linux test host:
**1 passed in 23.67 seconds**. Its immutable source export is published commit
`68b17831d4cfdf1c3d1175ecfedb622661e14b02` plus the single reviewed Python overlay,
module SHA-256
`41c39dcf696342e18371c306aaf7c6709d42502c90ba4e70f7d7bcbc10f55ad8`.
Source archive SHA-256:
`9c3fbad6cc0e2c67e737219f26a95c297c58a280854b4f26b4e225cbb2fcd87e`.
Pending V231 sources are excluded; this is not migration acceptance.

The run reuses the actual R879 Linux CI program/worker and the unchanged,
read-only R880 Python environment in [the Linux receipt](2026-12-13-pr3-current-linux-e2e.md).
Product, worker and complete exported-source hashes match before/after. It uses
its own unprivileged HOME and temporary PostgreSQL; no owned process or
postmaster remains. The test log SHA-256 is
`180f26dcbe82ea8bb469da6d74ca7574e629f85807ccb644d3d3de7daf3de17c`.
Evidence remains under `target/validation/pr3-gateway-smoke-terminal-linux-r900`
and the dedicated remote export of the same name. SSH and Screen exit 0 without
signal/error; the notification was accepted and received and the socket ended.
The already passing browser case is unchanged and was not rerun.
