# Native refresh private retirement — bounded validation packet

This packet extends the existing native PostgreSQL Auth owner with retirement
of one known, applied, returned `ExtensionOwned` refresh. The trusted lifecycle
facade takes the retained removal original and exact refresh original. It does
not expose a route, invoke the issuer or acknowledge `AuthOriginalsSettled`.

The retained removal must match the logical tenant, installation, generation,
extension and original initiator, with account cleanup complete. First-time
retirement also requires an open Auth phase, the current revoked account and its
confirmed cleanup receipt for the exact published account timestamp, handles
and output generations. JSON confirmation fields alone are insufficient:
closure metadata is authenticated against the actual encrypted secret records.

The established removal → account → refresh journal → canonical secret lock
order is retained. The receipt's target identities join the same canonical
secret lock set. No database transaction spans HTTP. Five private Originals
(input, preparation, request, response and publication) and their known retained
read children close in one transaction. Parent client/source records are not
closed by this operation. An ordinary DCR client copy lacking the exact account
cleanup proof fails closed.

After complete retirement, authenticated historical Original/child metadata
and the sealed publication reconstruct the original result before consulting a
mutable current account projection or cleanup receipt. This path changes no
secret generation. Partial retirement still needs the current cleanup evidence.
An unknown commit reply remains an error; retry reads the committed original
instead of repeating the issuer operation.

## Frozen source and selection

Preparation `pr3-refresh-retirement-preparation-r1969` records HEAD
`e4b771482372a38f8916cf7546c4635afc54dc87` plus five Composition source changes.
Its complete source manifest SHA-256 is
`64cd57cc63fa95db242ce0074db1b161e15bb72c1cc78692312d5e41e4a6a8ae`.

The runtime selection contains eight new cases and all eighteen existing shared
native refresh cases, including three retained DCR refresh cases. The new cases
exercise actual refresh and tenant cleanup, rotated/no-rotation source handling,
reusable and unknown-result refusal, exact scope and phase checks, forged
capsule/output proof rejection, atomic rollback after a suppressed later close,
lost commit acknowledgement with a successor account projection and refusal to
bypass cleanup evidence after only partial retirement. Case variants inside one
test do not count as separate cases.

The issuer location and timing are controlled. Actual shared service calls,
PostgreSQL transactions, encrypted secret store and Original HTTP pipeline are
used. Controlled SQL replacement of a current account projection does not
qualify the public reinstall or reauthorization route.

## Current results

The first Linux batch compiled fresh normal and test libraries, listed all
1,716 library cases and executed the selected 26 names against dedicated
PostgreSQL instances: 23 passed and three failed. The failures were new test
assertions comparing the whole historical refresh report after cleanup. The
actual shared service deliberately returns the current account/recovery
projection together with the unchanged Original receipt. Each failure printed
an identical Original receipt on both sides. The correct contract is equal
Original receipts, the actual current account projection, `refreshed == false`
and no additional issuer operation. These failed results remain retained in
`pr3-refresh-retirement-linux-r1971`; they are not reported as passing tests.
Its strict all-target/all-feature Auth/Composition Clippy run passed with no
warning or error. Its own PostgreSQL processes and child groups ended, and its
temporary resources were removed after those checks. Strict log SHA-256:
`339355312825ec23a72f28bf756a76f09ef1bb55d2ce3943748bee5045b00d85`.

Correction preparation `pr3-refresh-retirement-correction-preparation-r1986`
changes only the inner `cfg(test)` file: one assertion helper and three calls.
The complete corrected source manifest SHA-256 is
`9ca4b50ac80e4c1686ffc42a74f0faf3a558236c89d831311da77defa7c1fa8f`.
The producer verifies that exact text transformation before allowing evidence
reuse. The three affected cases are selected for fresh execution; all 23
successful independent preceding names must retain their exact successful
logs, programme/archive proof and unchanged production inputs. The corrected
build additionally requires the cached normal production library and identical
before/after hashes; only the test programme may change.

For this corrected source, 33 architecture cases passed freshly using unchanged,
hash-verified architecture programmes. The independent architecture reader
verified names, logs, programmes/archives, process completion and received final
notification. Native strict Auth/Composition compilation passed again with all
targets/features and `-D warnings`; format and production panic checks passed.
Its independent reader verified all 41 strict artifact hashes and reused the
131 actual Auth contract passes only after checking unchanged Auth inputs and
actual programmes/archives. Corrected native strict log SHA-256:
`f157c2280c1d5ce13882e451300fe203e9feba21b522317222e4da10126f2fa2`.

The corrected Linux packet completed successfully. Its three selected cases
passed freshly, with no failed or ignored selected case. The independent reader
`pr3-refresh-retirement-correction-combined-accept-r1996.py`, executed in Screen
`pr3-refresh-retirement-correction-combined-accept-20261218-r2001`, verified
26 distinct qualified cases: those three fresh passes plus the exact 23
unchanged preceding successes. All eight new retirement cases and all eighteen
shared refresh cases are covered once. The original three failed assertions
remain retained; this is not a claim that the first batch passed.

The reader verified the exact test-only transformation, unchanged production
source inputs and identical cached normal-library hashes, all 1,716 compiled
case names, actual execution logs, both retained test programmes and their
debug archives. Corrected test programme SHA-256:
`64c694c71643daaa114ab0318eb7513a4158be42b73c254bfdf88cbf1fca9fab`.
Corrected Linux strict all-target/all-feature Auth/Composition Clippy completed
without warnings or errors; strict log SHA-256:
`e2d91ad09642da905de1227742a4908a952a9595e56b53c316fae81bd931204d`.
Dedicated PostgreSQL processes and child groups ended before temporary resource
removal. Final notifications were actually received and accepted, and both
producer and independent-reader Screen sessions ended. Accepted evidence is
`/Users/ollama/brassclaw-target/validation/pr3-refresh-retirement-correction-linux-r1988/accepted.json`.
The 33 architecture cases and 131 reused Auth cases are separate scopes, not
additional fresh refresh-retirement executions. Hosted CI for this source is a
separate publication check.

## Remaining boundaries

Public tenant uninstall wiring, general bounded Auth/physical-secret inventory,
unknown issuer reconciliation, DCR ordinary-client closure provenance and final
Auth settlement remain open. Shared, reusable and System accounts/source values
remain outside the requested extension-owned account cleanup. No live external
issuer, browser, deployed support or complete E2E behavior is established here.
