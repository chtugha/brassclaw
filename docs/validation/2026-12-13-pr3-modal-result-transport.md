# PR #3: retain the original Modal build after a result-read transport fault

R907 lost the SDK connection while reading the result of original FunctionCall
`fc-01M9S7TRGVYRJ6NSZFDZ5Y4GBX`, job
`a30deefd-c06a-4b8d-afc1-636d466d13db`. Its ConnectionError escaped the result
polling loop and App context. The initial result lookup remained unresolved;
its zero shell exit was not compiler success. R911 later reconciled the exact
original through the existing owner: provider App stopped, zero tasks and
containers, retained request matched, and no worker completion receipt existed.
Compiler outcome remains unknown. No duplicate job was submitted while that
original was unresolved.

The controller now keeps the same admitted FunctionCall inside the existing App
context after an SDK result-read ConnectionError. It records the original
job/call identity, observes the original work, backs off five seconds and reads
that same result again. It does not submit another build. Empty result polls
remain empty; provider FunctionTimeoutError and RemoteError remain terminal.
Actual failed compiler receipts are returned unchanged. Provider lifetime,
resources, worker/image identity and collection integrity checks are unchanged.

Three focused tests using the actual installed Modal 1.6.3 exception types pass:
transport fault → same call → empty poll → original completion; terminal provider
errors; and empty poll → unchanged failed compiler receipt. The 27 existing worker
checks, complete scope classifier and actionlint also pass. The installer matrix
now runs these SDK-only regressions on Linux and macOS with Python 3.12 and
Modal 1.6.3 in a private runner-temporary virtual environment. Those tests create
no cloud job and use no account credentials. Hosted execution of that new step
remains pending.

After physical reconciliation of R907, R914 completed a fresh actual product
build and verified collection using the revised polling loop, with no transport
error recorded. Its job is `22cedf35-794d-433a-aa7b-29183f9cacd2`, manifest
`3e380a8275b099bdf567ca673fe8fb22680080b8c56eadee2a2985d86d803dd2`.
The resulting CLI/worker passed five current product consumers in R909
(173.23 seconds). This is actual build/consumer evidence; the read-fault branch
is covered by the focused SDK exception tests, not by an invented live outage.
Both Screens ended with zero exit, accepted and received notifications, and no
owned product process or PostgreSQL postmaster remained after R909.

The first hosted run of this change exposed the older 80-case controller
fixture's incomplete SDK exception namespace: it omitted ConnectionError, so
three ordinary empty-poll cases errored before reaching their assertions. The
fixture now includes that exception and uses private local/Modal lock files for
all fake status operations. Its first local rerun exposed a real-build lock
collision, retained as R928; no production lock was bypassed or changed.
R929 passes all 80 controller tests (1.261s), alongside the three actual-SDK
poll regressions and 27 worker tests. This is test-fixture correction, not new
cloud recovery or compiler acceptance. Hosted confirmation remains required.
