# B1 supporting coherent fresh Source retention handoff

Status: implementation in progress; connected continuation of subplan 31 under
subplan 27. V223's real upgrade, Prefix terminals, private preparation ACK loss
and cold-process original read pass. L01 still fails at its unchanged deadline.
R223 proves its definition INSERT now completes, followed by another subject
SHA check and policy-carrier read in verify_source_submission_checked. The
existing memory-failure fixture reproduces its exact earlier hosted RowCount
failure; investigate its missing technical-failure record separately.

1. Trace the fresh Source authoring transaction through subject, selection,
   qualified programme, input capture, private definition and Ready seal. Its
   final historical verifier currently rereads/reparses the same immutable
   subject/selection/definition and reconstructs input that this transaction just
   verified and retained. Preserve every check's responsibility and all historical
   readers; a fresh operation is not permission to accept caller assertions.
2. Extend the existing Skills selection-retention owner with a checked returned
   preparation: derive the original policy, require the same request/subject,
   validate the complete exact selection/graph, INSERT and compare actual stored
   bytes/checksum, then return that verified value. Keep the existing unit-return
   API and its semantics. Reuse the new handoff in Source and the existing Q1
   preparation caller, which otherwise each write and immediately fully reread.
   The returned value is transactional metadata, not commit or approval proof.
3. Keep the fresh Source qualification token tied to the exact borrowed RR
   transaction and owner. Reuse its authenticated immutable subject/selection and
   freshly constructed typed capture through retention. Verify the actual stored
   Work/Ready state, exact request/checksum/context, selected checksum and sealed
   definition binding after write. All original INSERT/immutability/deferred
   constraints, complete exact definition readback and acknowledged COMMIT remain
   required. Preserve the full restore verifier for retries, unknown ACKs and all
   historical/cold callers; never replace it with a caller-provided fast flag.
4. Review missing/mismatched IDs, altered byte retention, stale requests, different
   transaction/owner, worker/selection/preparation mismatch, cancellation and
   provisional rollback. Add real negative coverage where existing fixtures do
   not exercise the handoff. No new service, wire format, policy quota or deadline.
5. Run affected strict lint and one immutable test build. Run unchanged L01 and
   connected original/atomic authoring/forgery/ACK/restoration cases. Reuse V223's
   unchanged SQL acceptance where applicable; diagnose its separate preexisting
   technical-failure fixture rather than weakening it. Count actual selected tests
   and confirm orderly owned cleanup. Record failures and scope honestly.
6. Only after connected acceptance update the existing receipts/changelog/ledger,
   commit/push and return to subplan 27. Complete Q1 and all Bob plans remain open.
