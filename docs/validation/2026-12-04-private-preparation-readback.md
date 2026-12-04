# Coherent private preparation and exact original readback

The historical private-prefix fixture now preserves RepeatableRead approval
isolation while resolving a refused pre-COMMIT preparation against its complete
retained original. This accepts [support49](../plans/subplan_step49_of_bob1.md),
based on `c0fdf48b76c9a3c23f9b3ded090d58728e917b7e`. The change is cfg(test)
only. Production preparation, approval, COMMIT custody and ordinary installed
validation transfer do not change. Parent27, complete Q1 and Bob plans stay open.

R455 identifies the actual concurrent-insert serialization failure. The first
ReadCommitted candidate passes R466 lint/R467 compilation but fails both native
cases R468/R469: bootstrap approval requires a coherent view, and the ACK test
never reaches its intended commit cut. Those failures remain failures. The
coherent guard and native assertions were preserved, rather than weakened.

The corrected helper drops its failed Transaction and custody-aware client
before readback, detaching the nonrecyclable connection and releasing its pool
slot. The existing reader opens a fresh coherent read-only snapshot and checks
exact request, captured preparation/program/input, domain, retained root and
complete Work/Ready/claim/terminal disposition. The existing acknowledged I/O
deadline bounds this read. Only an authenticated complete original resolves the
refusal; otherwise the preparation and readback diagnostics remain explicit.
No transaction or native task is retried. COMMIT is outside this resolution
branch: a lost COMMIT ACK stays unknown, even when committed rows exist.

| Actual check | Result | Log SHA256 |
| --- | --- | --- |
| R472 strict Composition all-target Clippy, postgres/skills-db/test-support, locked, `-D warnings` | pass, 88.4068s | `be2255ac24c2c007ab478a2e2a8db56b44ac60e65cb89a1e2523d5790a93fc4d` |
| R474 complete concurrent preparation/claim/Chat-ID collision | 1/0/0, 43.4673s | `5556b1f4a1d561d02aba616440886f821032fca3d7bc33678c8e2a73f5246259` |
| R475 complete lost-COMMIT-ACK reservation | 1/0/0, 42.4985s | `5596f68b995a98789e6448921beed78fde8e1845932da3041599342c13194d94` |

R473 job `1e810897-c94d-4395-a3cb-f7cfa7c34718` compiles in621.2843s and collection
verifies. Actual Apple image `im-qm70mVr4NTtFZgxk748qWZ`, Rust1.98.1,
aarch64-apple-darwin, test features default/postgres/root-llm-provider/skills-db/
test-support, opt1/debug1. Manifest:
`396f2c1df49c1fed3a5c473cbcc899096b847891faf832867f5da2b3bc998fba`.
Test binary405262176B SHA256:
`e2fc87e3f904f7e383047b22435c0d59e5688815333ce831a49290ba70253f7d`.
Normal worker70096752B SHA256:
`1d17b1e4eaf416b3e1a3c8aa115caab99d77129cb09a96ea6967ce4e7aea762e`.
Embedded pgvector73918B SHA256:
`6ddd1e53b324ac961d63e930329e959ee99ea89ad1018f68f6b2fb43b4ad0280`.

The native runners verify source/artifacts before and after execution. Each has
its own dedicated PostgreSQL instance and ordinary worker; actual1/0/0 summaries,
no remaining own postmaster/process, received/accepted final messages and ended
Screens are independently confirmed. Formatting and whitespace checks pass.
The failed RC candidate is not committed or presented as native acceptance.

Capacity: R470 retires exactly audited older R433/R449 libtests and optional
Clippy metadata, retaining original receipts, workers, runtime packages, libraries
and locks. Its optional1GiB reserve is not met (short25421415B); R471 separately
confirms the unchanged90%/15GiB guards plus the established600MiB collection
reserve, without further deletion or policy relaxation. R476 later retires only
the rejected R467 libtest and two optional metadata generations after R472
passes. The current accepted R459 test and current lint graph remain; actual
free space becomes25436160000B before collection. All raw failures/audits remain.

Next is the distinct custom-driver missing delivery pool, including an early
published precondition failure before host dispatch. Explicit development
qualification fixtures and held-ACK shutdown expectations follow. No full CI,
Main integration, complete class Q1 or complete Bob claim is made here.
