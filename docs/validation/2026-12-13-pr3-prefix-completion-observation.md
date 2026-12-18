# PR 3: bounded original Prefix completion observation

The preceding complete PR CI at `4b0ab0964` failed the Catalogue/Prefix
completion wait and private delivery's Factory-settlement wait. Both actual
original cases subsequently pass separately on the accepted Source candidate;
the native delivery case also passes. These observations are not an
intermittency repair or a complete passing CI partition.

[Linux run 49351917663](https://github.com/chtugha/brassclaw/actions/runs/49351917663)
executes five unchanged cases in one Rust process, in their original relative
order: native generation qualification, authored Catalogue activation,
preparation COMMIT acknowledgement loss, missing-selection reconciliation and
delivery COMMIT acknowledgement loss. All five pass, with zero skips, in
446.340 seconds. Original 10/30-second completion waits remain unchanged.

This run reuses the actual default-profile R1090 library and companion worker;
it does not rebuild or substitute their implementations. Library SHA-256:
`6e34c85d3f307aaff4947fb969f7eee640fe0e7b63cace45304db72b345c3766`;
worker SHA-256:
`5709bb11f6a9293a66608d1c515c84af9dae3b184d6879d2f55bccb166559eb1`.
The source identity is the accepted structural-capture/retry candidate described
in [its receipt](2026-12-13-pr3-source-json-capture.md).

A fixed read-only observer records scoped Work/admission/backend metadata from
positively identified private PostgreSQL instances. It changes no query,
deadline, assertion or runtime policy. Nineteen observations complete without
observer errors; all five private instances and every own process settle.
Artifact `prefix-completion-sequence-49351917663` retains case and metadata logs.
The local Screen collector exits zero, its final notification is received, and
its socket is confirmed absent.

This narrows the shared-process investigation. Other intervening cases, complete
partition state and hosted-runner variation remain outside this bounded
sequence. The new exact published-head full CI is still required.
