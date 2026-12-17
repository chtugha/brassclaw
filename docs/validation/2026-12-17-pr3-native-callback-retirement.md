# PR #3: private native callback retirement prerequisite

The existing Auth owner can retire one applied native OAuth callback after the
installation owner has claimed the exact removal and tenant account cleanup has
confirmed the callback's exact output generations. The trusted facade delegates
to that owner; this does not connect the public uninstall route.

The transaction locks the retained removal, flow, account and canonical secret
set in the native writer order. It verifies the actual removal incarnation and
initiator, completed account phase, full callback scope, ExtensionOwned
publication, current revoked account, existing confirmed cleanup receipt and
authenticated encrypted publication. Plaintext labels or a missing secret are
not closure evidence. Shared, UserReusable and System accounts are not eligible.

Only then does it close the five private Originals (input, preparation, final
request, actual response and publication value), together with the two known
retained read copies when present. Original references and authenticated metadata
remain available for historical publication recovery. A suppressed later write
rolls the whole transaction back. A lost commit acknowledgement remains an error;
retry verifies the same closed generations and does not issue another HTTP call.
Submitted, Unknown, unusable or superseded outcomes are not treated as settled.

## Validation scope

The frozen preparation manifest is retained at
`/Users/ollama/brassclaw-target/validation/pr3-callback-retirement-preparation-r1925/source.json`,
SHA-256 `e381ab979a219c897bf473d23028615eea4b36d7bae04cf7c3f3abab3928c41e`.
Its base is `b1b052f20902d9bf4b64539e5e1ac4cc8f535bd5` with the five callback
retirement source files recorded in the manifest. The two test-only guards
already in that commit are also new relative to the preceding Linux snapshot.

Native r1926 independently verifies fresh strict Auth/Composition linting for
all targets and features, format and production-panic checks. The unchanged Auth
source and retained programmes support reuse of 131 actual earlier Auth passes;
no new callback retirement runtime case is attributed to the native lint run.
Architecture r1928 independently verifies 33 fresh cases for the same snapshot.

Linux r1927 is the actual PostgreSQL/loopback HTTP runtime batch: seven new cases
and 31 affected callback, refresh and default-worker cases. All **38 distinct
selected cases actually pass**, with zero failures or ignored selections, followed
by strict Auth/Composition Clippy for all targets and features. Both the normal
library and actual test programme were freshly compiled; the complete library
inventory has 1,706 cases, exactly the previous 1,699 plus these seven new cases.

Independent r1932 acceptance verifies the exact named starts/results, raw logs,
source manifest, programme and split-debug archives, original preceding archives,
dedicated PostgreSQL and child-process ending, and temporary-resource removal.
Actual final chat receipt, RPC acceptance and Screen ending were checked separately.
The accepted receipt is retained at
`/Users/ollama/brassclaw-target/validation/pr3-callback-retirement-linux-r1927/accepted.json`.
Actual programme SHA-256:
`732b31484ad8b07064e6d7f24ee8ca05ade8a156637b1c92f3320645115b67ae`;
strict log SHA-256:
`17630fe5582ff986a3d14fb5bf96fa5f7a77b4acd94e42f274f50bc538516fc4`.

The seven new cases cover successful closure and rebuilt historical readback,
scope/progress/phase refusal, reusable and unresolved-outcome preservation,
missing/forged/unconfirmed output evidence, authenticated publication tampering,
whole-transaction rollback and a real lost-commit-acknowledgement retry. A case
with several fixture subcases is counted once.

## Remaining boundaries

This is a known-callback prerequisite, not general private Auth settlement or a
completed tenant uninstall hook. It neither advances AuthOriginalsSettled nor
infers completion from an inventory cursor. Tests that directly advance the
storage phase establish phase refusal/idempotence only.

Retirement still requires the current revoked account and its cleanup receipt;
historical retirement retry after account replacement is not established.
Callback publication readback remains original-first. DCR client copies outside
the exact account cleanup receipt fail closed. General inventory, unresolved
issuer obligations, refresh/private-original retirement, quarantine and public
generation-bound retry/reinstall wiring remain open. No live external issuer,
installed component activation or unoptimized public lifecycle acceptance is
claimed for this snapshot.
