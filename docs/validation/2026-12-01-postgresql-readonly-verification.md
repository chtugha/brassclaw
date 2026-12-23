# Read-only archive verification

2026-12-01, B1 supporting subplan 22 item 18. The existing public
`download::verify_archive` API remains available. Caller search finds no ordinary
startup/build caller; this is a bounded compatibility-helper repair, not another
runtime download route. The existing build/extraction owners retain their own
mandatory integrity paths.

The helper streams a regular archive into SHA-256 using one transfer buffer,
reports metadata/open/read failures, and returns the same typed mismatch. It no
longer erases caller-selected files or ignores an unlink error. Retirement or
quarantine belongs to the actual cache owner. A transfer buffer is not an archive
size limit or task memory budget. Callers retain normal custody of their path.

`target/validation/b1-pg-build-custody-20261201-r78/` records actual test
compilation and strict all-target lint for embedded PG/authorization with their
upgrade/consumer integration features, plus formatting: all pass.
`target/validation/b1-pg-installation-pure-20261201-r79/` records three actual
cases: the real compile-time bundled archive, preserved writable mismatched bytes,
and refused directory input with its contents preserved. Three pass, zero ignored.
No PG server or model is started. Log SHA-256:
`ff26b559f364891f8c5185f08153bae9a66aef5bbe75173415414f1c8c2792d8`.

R79 Screen `b1-pg-readonly-verifier-tests-20261201-r79` ended with zero exit;
its accepted notification was actually received, and no socket remains in
`/private/tmp/screen-sockets-501`. State root:
`/var/folders/x5/7_xq13_x5y5cdj1b_plpjt9c0000gn/T/screen-build-b1-pg-readonly-verifier-tests-20261201-r79-_wcu2fzs`.
Source/artifact attribution is retained in the evidence directory; subsequent
prose edits are not claimed as compiler execution inputs.

The unchanged ordinary lifecycle/upgrade/Ubuntu evidence in the GNU receipt
remains applicable by caller tracing. Full hosted gates, other-target package
work, complete Q1 and remaining Bob steps remain open.
