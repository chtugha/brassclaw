# B1 validation support: acknowledge a confirmed stopped Modal build

Status: implemented and accepted for the stopped original. Existing scripts/modal_build.py controller
owns this repair; no worker/image/protocol replacement or guard bypass.

1. R268 was deliberately stopped before any observed Cargo process after a
   source-review correction. Its App is confirmed stopped with zero tasks; the
   Function has no worker completion receipt and the local job remains unresolved.
   R270 correctly refuses a new admission. Preserve that failed start and its
   original request; do not overwrite state manually or replay an unknown build.
2. Add an explicit controller reconciliation action for this exact original.
   Under the existing Modal lock, authenticate state/request job, App, environment
   and immutable input identity. Query the actual provider App and containers;
   require exactly the stopped App and no tasks/containers. A timeout, missing App,
   duplicate/conflicting ID, still-running container or lookup/transport failure
   cannot release custody. This action never stops an App or starts work.
3. Read the original worker completion from its original volume/job path. If
   present, use the existing complete collection/verifier. Only confirmed missing
   completion plus confirmed permanent provider termination may settle the failed
   controller job, explicitly retaining unknown compilation outcome and the
   provider observations. Never manufacture a Cargo exit code, artifact or success.
4. Preserve cancelled/unresolved history and all existing admission, activation,
   image/worker identity, resource and no-automatic-retry rules. No change to
   modal_source_sync.py or immutable worker means no new image is required.
5. Add focused boundary tests in the existing Modal test owner, run its actual
   tests, then reconcile the genuine stopped R268 App through the new command.
   Confirm guard/readback outcome and no new container. Admit a distinct corrected
   source request only afterwards. Resume subplan 39 native acceptance, 38 and Bob.

Acceptance, 2026-12-03: 80 controller/settings tests, six source-sync tests and
27 worker tests pass; these transport fixtures do not qualify a compiler build.
The genuine `reconcile-stopped 0fba2799-5af4-4af6-9293-84d478c632c7` reads the
exact original worker request, matches its original local source-manifest hash,
confirms App ap-LaPm06QafBMQ7KCUAn4o3j stopped with zero tasks and containers,
and confirms the completion file is missing. `provider-stopped.json` retains
that actual evidence; controller state is failed/provider_stopped with unknown
compilation outcome and no invented return code or artifact. A second actual
provider container query returns an empty list. The unchanged admission guard
now accepts the settled controller state. No worker/image/source-sync changes.
An App without its original worker request still cannot use this action; a
missing request is not proof of no effects. Existing completion evidence cannot
be downgraded by a missing remote file. Present completions use the existing
artifact verifier and preserve its collection failures.
