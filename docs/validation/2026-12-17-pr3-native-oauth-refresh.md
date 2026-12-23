# PR #3: native OAuth refresh originals

Refresh through the shared `CredentialAccountService` now retains the actual
native PostgreSQL/host-HTTP original. This includes the factory service used by
GSuite, rather than a facade-only refresh path. The provider view and durable Auth
owner are connected explicitly; an existing or uncertain original never falls
back to another issuer submission.

Admission retains the exact account/token/client generations and encrypted input.
Prepared and acknowledged final requests precede issuer I/O. The complete actual
return is retained before joint token/client/account/action publication. Google
client succession and DCR ordinary-client copies require authenticated original
lineage. No database transaction spans issuer I/O. Lost returns remain
unconfirmed; removal fences new outputs while retaining attributable late replies.

The refresh-specific account reader permits only a different invocation ID.
Tenant, user, agent, project, thread, session, surface, provider and requester
authorization remain checked. Original identity and captured account snapshots
remain exact. Ordinary account and recovery ports retain their existing scope
contract; refresh recovery projects the authenticated account's retained location.

## Qualified execution

The final scope contains **97 distinct Composition cases**: **15 fresh passes**
after fixture correction plus **82 unchanged successful cases reused** from the
preceding complete batch. There are no ignored cases in this selected scope.
The production library's actual hashes are unchanged across the test-only
correction and Cargo reuses that library. The test programme is freshly rebuilt.

- All **18 new refresh cases** are qualified: three DCR cases, fourteen Google
  cases and one configured static-client case. They cover rotation and omission,
  original retry without current configuration, client/source replacement,
  concurrency, malformed/lost returns, rollback, occupied outputs, removal,
  revocation, tampered metadata and both real COMMIT acknowledgement cuts.
- The other 79 cases comprise the actual default-Tokio-worker callback guard,
  twelve affected native callback cases and 66 affected existing callers.
- The complete preceding batch actually ran all 97 cases: **88 passed, nine
  failed**. Seven failures were fixture account reads/status mutation using the
  request invocation instead of the retained location. Two ACK-cut cases had
  configured but not armed their rules. These failures remain retained. The final
  run corrects only that nested test fixture and executes all fifteen affected
  Google/static cases, including all nine failures. Both cuts must actually fire
  once; issuer counts and original recovery remain asserted.
- Auth retains **131 actual passes** across four harnesses: 6 unit, 102 product
  contract, 14 DCR registration and 9 OAuth setup cases. This includes two new
  invocation/ownership contracts. Their source, Cargo/profile inputs, programmes
  and archives remain unchanged by the final Composition fixture correction.
- **33 architecture cases** ran against the production implementation and remain
  applicable to the final test-only correction. Formatting, production panic
  checks and strict Auth/Composition all-target/all-feature linting pass. Native
  strict evidence covers the unchanged production implementation; final fixture
  code receives the fresh Linux strict check with zero warning/error diagnostics.

The actual Linux library inventory contains **1,699 names**. This scoped selection
does not claim that every library/integration case ran locally. The actual tests
use dedicated temporary PostgreSQL and the real host HTTP pipeline with a
controlled loopback issuer. The profile remains opt-level 1, debug information,
unpacked split debug, assertions, overflow checks and unwinding; Cargo is locked,
offline and uses two jobs. No larger Tokio/Rust stack, extra skip or relaxed
timeout is introduced.

## Evidence identity

Validated base: `e2aecb1d6220b458b490d54392274ce6d18fec8b` plus the retained
working-source snapshots. These are pre-commit execution records, not a claim
that the subsequently created commit was already exercised by hosted CI.

- Final source manifest SHA-256:
  `09ab92d66ff0a96558cae9e1d1e90fe6ca0633aad88a3fea48ac014e2bf341a7`.
- Final actual Linux test programme:
  `8a2cf51d1333eca9f0cec49d1f889b031febe8ff426cfd9cbc4e665322d38c4c`.
- Final Linux strict log:
  `f436a33217cb86497a3c67c60b2cf423817cebdc7f29fffa3277a6e7a74d7790`.
- Preceding complete-batch programme:
  `5d5fc8a88ceb27298086dc7418fdbe196cad24c359c207bc9b8d5f11c6d5ca25`.

Independent receipts are retained under
`/Users/ollama/brassclaw-target/validation/pr3-native-refresh-linux-r1913/accepted.json`
and `pr3-native-refresh-linux-r1906/failed-execution-review.json`. Native evidence
is retained in `pr3-native-refresh-native-r1905/accepted.json`, with the unchanged
Auth runtime evidence from r1893. Exact named execution, raw logs, source manifests,
actual programme/split-debug archives, dedicated PostgreSQL/process shutdown and
temporary-resource removal are independently verified. Final notification receipt,
RPC acceptance and Screen ending are checked separately from test results.

## Limits

The callback stack guard passes on an actual default Tokio worker in the optimized
test programme; the public future is 16,992 bytes. Boxing the owning callback and
recovery boundaries is a candidate correction for the published product stack
overflow. **Unoptimized product E2E confirmation remains open.**

This packet does not complete private Auth settlement or the public uninstall
hook for all ExtensionOwned accounts in the authenticated tenant. It does not
establish live external issuer acceptance, installed component activation or full
v3 completion. The published-head CI failures and remaining temporal/dependency
gate keep their meaning; see the separate complete-CI receipt.

## First hosted follow-up and test-module correction

The first hosted run at `0695f638b3c5400daa1f2d063a535bd00fbe7f4a`
rejects 67 fixture assertions through the unchanged production-panic scanner.
The two newly extracted refresh test files lacked their own inner test guard;
their parent modules were already test-only. The earlier local panic check did
not establish coverage of these newly untracked helper files. Its passing claim
above must be read with this correction.

Both helpers now explicitly declare `#![cfg(test)]`. The compiler condition
adds no production code and leaves all test bodies unchanged. The actual
full-PR merge-base panic scan and its eleven self-tests pass after this change;
the scanner, exceptions and assertion checks are unchanged. Rustfmt and whitespace
checks pass. The qualified behavioral results remain applicable; no duplicate
PostgreSQL/issuer executions are attributed to this test-only declaration.

## Published unoptimized callback follow-up

The original [Auth E2E job at 0695f638b](https://github.com/chtugha/brassclaw/actions/runs/50164750091/job/154701835605)
actually recovers all eight additional failures from e2aecb1d. The exact
55-name inventory now has **22 failed, 26 passed and seven existing skipped**,
with no teardown error. Every recovered name is explicitly recorded as passed;
the failed and skipped name sets match d0de, and Python E2E source is unchanged.
The original process artifact contains 62 logs with no stack overflow, fatal
runtime error or panic. Its verified ZIP SHA-256 is
`e01d9e0d58930ad078188f66883b2b5e53f2d3097fe41fb5d22727c280375c99`.
The suite uses the original unoptimized product artifact from that run, archive
digest `c08832e2b37947024c2610bfa24ef7f462e584c46f86aa3e753ed296903b19d3`.

This confirms the callback regression correction for that published source,
superseding the pending product observation above. It does not certify a later
working snapshot, resolve the remaining 22 scenarios, or complete the full CI.
The original decoded log, exact-name comparison and process artifact are retained
under the canonical target in `validation/pr3-ci-watch-r1919/`.

The [complete original CI result](2026-12-18-pr3-complete-ci-0695f638b.md)
is now independently checked: 1,964 Composition passes, zero failures and the
same seven ignored cases. The remaining E2E and Style failures retain their
separate meaning; this follow-up does not turn the full CI green.
