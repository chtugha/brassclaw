# Held-ACK shutdown aggregate oracle — scoped acceptance

Tested base: `1a4fa1ebd9fc1baa393b4c532bcb78f3d24bc27e` with the exact
held-ACK assertion, changelog and parent27 delta captured by R489. The test now
requires the exact aggregate `InvalidArgument` reason
`global_monty_shutdown_failed`, matching the current shutdown owner. It no longer
expects the obsolete inner reconciliation text. No production cleanup changes.

The original test still holds the actual PostgreSQL BEGIN and COMMIT responses,
closes the native owner, joins the failed producer and verifies ended backends,
unchanged original custody/counts and no fabricated success or replay. It does
not accept arbitrary errors or hide an additional cleanup failure.

| Check | Actual result |
| --- | --- |
| R488 local all-target Composition Clippy, `postgres,skills-db,test-support`, locked, `-D warnings` | Pass; 99.644871208 seconds; log SHA-256 `d214ee23c641f805c251a35c158f0e8f51c0f79d04aa44da781dafbe01677b71` |
| R489 Modal actual-feature Apple libtest and ordinary worker build | Pass; return 0; verified artifact collection; 2169.595281314 seconds |
| R490 complete native held-ACK test | 1 passed, 0 failed, 0 ignored; 63.932472375 seconds; both BEGIN and COMMIT observed |
| Source/artifact verification | Complete admitted source and actual artifact hashes verified before and after R490 |
| Owned native resources | No remaining postmasters or matching test processes |
| Screen completion | R488/R489/R490 final messages received and accepted; all three sessions ended in their recorded socket directory |

R489 job: `dab47cae-9b83-4c0e-95db-d0d30576f167`.
Admitted manifest: `e77757b17c9ef50549085ec6da3e44654517d390463cedb68096b581220df24b`.
Image: `im-qm70mVr4NTtFZgxk748qWZ`, Rust 1.98.1,
`aarch64-apple-darwin`. Local lint uses the configured local toolchain.

| Artifact | Bytes | SHA-256 |
| --- | ---: | --- |
| Composition libtest | 405308656 | `56e40f13864fa837d690464c67b6d7113e321649a27da6aeaed59a7b1aad2a8e` |
| Ordinary `monty_worker` | 70096752 | `1d17b1e4eaf416b3e1a3c8aa115caab99d77129cb09a96ea6967ce4e7aea762e` |
| Embedded pgvector archive | 73918 | `6ddd1e53b324ac961d63e930329e959ee99ea89ad1018f68f6b2fb43b4ad0280` |

R490 native log SHA-256:
`310a8dd3cf7ba712bbcb1c843a342bb3abadadb071a1b7aa7ec31e7243131813`.
Raw receipts and logs are retained under `target/validation/` for R488/R490 and
the canonical target's `modal-build/jobs/` for R489. R492 additionally retains
the exact admitted source as a read-only execution snapshot. R493 uses that
snapshot for the separately required full Composition CI gate; its result is
not inferred from this focused pass.

This closes the held-ACK fixture correction only. Parent27's broader CI gate,
the complete Catalogue profile/phase lifecycle in subplans20/19, remaining B1,
B2 and B3, hosted CI and Main integration remain open.
