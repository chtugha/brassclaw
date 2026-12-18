# PR3: cancelled completion retains original effects

An accepted `finish_task` callback can race the actual task's cancellation
fence. The Recipe/private-work or completed-turn review owner previously
returned an ordinary port error. The service treats an unclassified finish
error as a broken host contract, containing the global instance instead of
letting that original Work retain its failed terminal.

The correction adds a trusted, typed completion refusal for an actual fence.
It acknowledges no successful receipt and proves no absence of effects. The
service closes cancellation/dispatch and permits only one subsequent failed
finish with the exact `task_cancelled` reason. The actual global Python root
retains that failure without rerunning the Recipe, host operations or writes.
Invalid outcomes, repeated refusal, unclassified errors and panics still
contain the instance. A reason string alone cannot select this recovery path.

The ordinary Recipe and completed-turn review ports retain their actual
receipt/execution/publication checks when unfenced. Completed or unresolved
effects and acknowledged review records are not rewritten as absent effects.
The changed Python is canonical shipped runtime content: package/revision
integrity and its actual execution are checked in development; this is not an
installed-instance human-Q2 request or permission to replace old running pins.

## Actual cancellation and unchanged callers

[Run 49411132537](https://github.com/chtugha/brassclaw/actions/runs/49411132537)
tested private head `033b4b573238e6614840742b42f92b80c8cf2df3`, based on
`b9cd7be9129c486144ea0684be995dedd32cc37c`. Its actual Composition libtest uses
`postgres,skills-db,test-support` plus the default features, the ordinary test
profile (`opt-level=1`, debug/overflow checks enabled), PostgreSQL and the real
native worker. Twelve exact cases passed, with zero failed or ignored cases:

- The new regression pauses only the real accepted finish callback, after
  all five actual native invocations are answered. It cancels the original
  Work, releases the callback and verifies its single failed terminal,
  unchanged invocation rows/program/input bytes and absence of completion or
  replay. A genuinely new Work then completes on the same live service/root.
- Original Sempai startup, same-ID private capture/worker fallback, actual
  cancellation, V207–V209 upgrade, structure/Pure review and atomic-source
  submission/readback callers pass.
- Completed-turn review and lost-write/partial-batch reconciliation cases
  retain their original responses and effects without replay.

Each case's owned process group, temporary PostgreSQL processes and postmaster
files were absent afterwards. Strict Composition lib/test Clippy, Monty-host
all-target Clippy and 33 architecture tests pass. Final sources and actual
program/worker identities are unchanged. The Composition program SHA-256 is
`c810beab1161eba27399c35986025e0cdb7b4687345aeb95f7a6e42b931c9470`;
the worker is
`55a3e2ecd31f1e2c44fee26eb23907726dfc5f554c8c98ffad28034c7a9f8d6f`.
Actual programs/logs remain in
[artifact 16823331313](https://github.com/chtugha/brassclaw/actions/runs/49411132537/artifacts/16823331313).
The local result is `target/validation/pr3-finish-cancellation-linux-r1160/verified-remote-result.json`.

## Unchanged host containment guards

[Run 49411659249](https://github.com/chtugha/brassclaw/actions/runs/49411659249)
tested the same service implementation through six actual native service-host
cases: typed review-storage failure with confirmed file effects, forbidden
success/dispatch after refusal, unclassified finish errors, retained reply and
queued-work fencing, port panic, and panic during owned durable publication.
All six pass, along with strict Monty-host Clippy and architecture checks.
These are real native worker/file-effect guards, without a claim of full
production PostgreSQL or Recipe approval coverage from those six cases alone.
Actual programs remain in
[artifact 16818696571](https://github.com/chtugha/brassclaw/actions/runs/49411659249/artifacts/16818696571).

Both Linux Screens exited 0; their final notifications were accepted and
received, and their sessions ended in the recorded socket directory. The
separate native-host library Clippy command passed, but its overall Screen
R1158 failed the post-run disk reserve check. R1159 reclaimed only confirmed
closed Clippy caches and restored the reserve. That failed envelope remains
failed and does not establish a native Composition runtime pass.

## Orderly shutdown remains distinct from ownership failure

The final candidate additionally publishes the actual owner's
explicit orderly-stop signal before closing ownership checks. An accepted
completion may decline under that signal; a merely closed check is not proof
of cancellation. Actual lease/transport failures retain their owning failure
and settlement paths.

[Run 49413539253](https://github.com/chtugha/brassclaw/actions/runs/49413539253)
qualifies private head `dcc9769f8f605832571fd9d1347734569ce445f2` with this
later delta. All **14 exact native PostgreSQL cases pass**, with zero failures
or ignored cases: the original twelve, an actual paused-finish orderly stop
that joins the original VM, and actual database-session ownership loss that
still fences dispatch without an orderly-stop signal. Every case's owned
process group, temporary PostgreSQL processes and postmaster files are absent
afterwards. Strict Composition lib/test and Monty-host all-target Clippy and
the 33 architecture tests pass. Final source identities match the admitted
candidate and all ten changed runtime/test/README files in this checkout.

The final Composition program SHA-256 is
`edefadb4e6dc6d3e1c2296e59374391eafaa04ed10eefc1f67a95e1b98a0b88f`;
its actual worker remains
`55a3e2ecd31f1e2c44fee26eb23907726dfc5f554c8c98ffad28034c7a9f8d6f`.
Programs/logs remain in
[artifact 16823253657](https://github.com/chtugha/brassclaw/actions/runs/49413539253/artifacts/16823253657).
The local result is `target/validation/pr3-finish-shutdown-linux-r1164/verified-remote-result.json`.
Screen exited 0; its final notification was accepted and received, and its
session ended in the recorded socket directory.

These are targeted Linux qualification branches from the earlier b9 base.
The combined PR matrix remains a separate gate; these results establish
neither a full green matrix nor deployed uptake.
