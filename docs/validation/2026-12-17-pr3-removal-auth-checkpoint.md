# Removal-original Auth progress

The existing PostgreSQL extension-removal original now retains bounded Auth
inventory progress. V239 adds one nullable column to that existing row; it does
not change historical originals or confirmations. No separate cleanup service,
permission field or secret listing Tool is introduced.

The checkpoint has an opaque JSON-text cursor and at most 100 redacted unresolved
references. The existing transaction locks and expected revision protect writes.
Account cleanup must already be confirmed, and Auth confirmation must still be
pending. Unresolved inventory blocks `AuthOriginalsSettled`. Clearing blockers
never supplies that confirmation; the owning Auth service must confirm separately.
Confirmed Auth progress and completed removals cannot reopen the checkpoint.
An uncertain commit result requires readback of the same original.

The native PostgreSQL store and existing Arc forwarding implement the interface.
Backends without durable removal custody keep their explicit unavailable result.
The existing `ExtensionRemovalProgress` variants and their meaning are unchanged.

## Validation

Independent acceptance is complete. The complete existing
`pg_generation_guard_contract` integration target executed on Linux: all 14
cases passed, with no failed or ignored cases. Seven existing generation/removal
cases remain; seven new cases cover:

- durable progress, a reopened store, separate confirmation and reinstall isolation;
- quarantine retention and rejection of clearing blockers together with completion;
- malformed, oversized, duplicate and stale metadata, plus redacted diagnostics;
- competing stores writing the same expected revision;
- a real PostgreSQL trigger suppressing the update and the resulting rollback;
- a committed write whose reply is cut by the existing ACK-cut transport;
- a real tracked V238-to-V239 upgrade, unchanged historical originals and migration
  history, including an old completed removal and a newer pending incarnation.

Input identity is retained in
`/Users/ollama/brassclaw-target/validation/pr3-removal-checkpoint-preparation-r1676/source.json`.
The Linux execution and retained programme are under
`/Users/ollama/brassclaw-target/validation/pr3-removal-checkpoint-linux-r1678`.
Strict all-target/all-feature Clippy checks for Extensions and Composition passed
on Linux and macOS with no warnings or errors. Formatting passed, and 33 existing
architecture cases executed against the current source, without failures or
ignored cases. Final receipts are `accepted.json` under that Linux directory and
`/Users/ollama/brassclaw-target/validation/pr3-removal-checkpoint-native-r1683`.
Source remained identical to the captured inputs throughout both accepted runs.

The retained Linux test programme has SHA-256
`aa8090040c7df2eedb8afb59b29975d5cc2e9f3a22a0b2482ac923d2f2c0ff61`;
its archive and split-debug companions were independently checked after completion.
The dedicated temporary PostgreSQL processes ended before their resources were
removed. Build exit, final notification receipt and Screen-session termination
were checked separately.

An initial Linux compile exposed two unnecessary multithread-runtime test
attributes; both were corrected to the existing runtime, preserving concurrent
database futures. Two native strict attempts were stopped for disk reserve, with
no compiler diagnostics. The final native run followed scoped retirement of
obsolete/incomplete Clippy metadata, preserving emitted artefacts and executables.
These unsuccessful attempts supply no behavioral acceptance.

## Remaining connected work

This establishes removal storage progress only. The actual Auth owners must
classify and reconcile private originals, callback/refresh results and DCR
registrations, preserving Shared, UserReusable and System material. In particular,
the existing DCR cleanup path intentionally protects completed registrations used
for refresh: uninstall needs an authenticated account-lifecycle disposition before
that protection can be released. A terminal flow or exhausted cursor alone cannot
prove settlement.

Public exact-generation uninstall transport, lifecycle/factory wiring and current
public E2E acceptance remain open. No tenant-wide public uninstall or live issuer
cleanup completion is claimed by this report.
