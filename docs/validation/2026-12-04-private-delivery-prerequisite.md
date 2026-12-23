# Private delivery prerequisite and restored original execution

[Support50](../plans/subplan_step50_of_bob1.md) is scoped accepted against base
`bc9e89e95e07f01a2b5c17d85e752e532b9f2e07`. The R452 missing-pool failure is
preserved. Production already wires its admission pool; the custom restored-
catalogue fixture now does so too. The common private driver refuses an absent
pool before constructing a host or driving the VM, through its normal producer
publication so existing waiters receive the same failure. The post-settlement
durable delivery check remains mandatory.

The full existing same-ID capture/restoration case exercises the real claimed
original with a deliberately absent pool. Both driver and waiter return exactly
`private_delivery_pool_unavailable`. Work stays claimed, with one claim attempt,
one native admission, no terminal and no Tool invocation. After the failed waiter
leaves, the fixture explicitly stops that addressed producer, attaches its real
pool and drives the same retained claim. Original program/input/Ready bytes,
actual native completion and the live Worker's missed-wake fallback assertions
all pass. This supervised pre-dispatch configuration correction neither retries
an unknown executed task nor resets its claim count.

| Actual check | Result | Log SHA256 |
| --- | --- | --- |
| R477 Composition all-target Clippy, postgres/skills-db/test-support, locked, `-D warnings` | pass, 88.6144s | `5c22fb3c24e419f18d02ad4f1cb54e41fafb653ca27484dc9087a070fad3a79d` |
| R479 complete same-ID capture/restoration/Worker fallback | 1/0/0, 86.4162s | `323729cfd179c0c12ca8caf7698162b4ba286566bd875ce67f602cf05e057de2` |

R478 job `5aa08f6d-e9dd-49dc-9618-5406d39ad30e` compiles in681.5457s and
collection verifies. Actual Apple image `im-qm70mVr4NTtFZgxk748qWZ`, Rust1.98.1,
aarch64-apple-darwin, test features default/postgres/root-llm-provider/skills-db/
test-support, opt1/debug1. Manifest:
`6e2b229c9f235752cb9c69793adb7ae3802347798575c6aa0c82dc5e1182c66b`.
Test binary405307264B SHA256:
`93e110f8b086a1c5301bdc3c41ba57c9b2557753a93c146ef5e94452a3640edd`.
Normal worker70096752B SHA256:
`1d17b1e4eaf416b3e1a3c8aa115caab99d77129cb09a96ea6967ce4e7aea762e`.
Embedded pgvector73918B SHA256:
`6ddd1e53b324ac961d63e930329e959ee99ea89ad1018f68f6b2fb43b4ad0280`.

The runner authenticates source/artifacts before and after the full native case.
Its dedicated temporary PostgreSQL has no remaining postmaster/process. Final
messages were received/accepted and all Screens ended. Formatting/whitespace
checks pass. No production policy, approval, effect journal or original reader
was weakened, and no completion was synthesized from a SQL row.

R480 retires only the superseded accepted R459 development test executable and
two optional Clippy metadata generations under the Cargo lock after R477 passes.
The newer accepted R473 test, current lint graph, all normal workers/runtime
packages, source, libraries, locks and original receipts/logs remain. Actual free
space becomes25393242112B; unchanged90%/15GiB guards plus600MiB reserve pass.

Next: explicit development qualification fixtures and the held-ACK shutdown
oracle, then complete profile20/phase19 and B1/B2/B3. This is not a full CI,
Main integration, component approval or complete Bob acceptance.
