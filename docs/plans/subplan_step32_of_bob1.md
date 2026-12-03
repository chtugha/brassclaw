# B1 supporting native model-consumer prerequisites

Status: investigation/implementation pending, after subplan 31 acceptance.
Existing owner: subplan 27's provider/bootstrap/embedding CI cluster and the
ordinary task model-selection/Prefix owners. No new runtime authority or fallback.

1. Retain the exact R217 failures and R218/R219 narrowing evidence. R220 proves
   the first fixture's original task binding is provider-binding/2 with an empty
   prefix_bindings array and zero actual active target bindings for its tenant.
   It reaches No-Match and one host model attempt, then settles failed without
   reaching the local provider. TaskPrefixSource/original_prefix requires an exact
   selected binding; do not remove that requirement or invent a default Prefix.
2. Audit the existing native Prefix design/artifact/construction/acceptance tests
   and production prepare/approve/activate APIs before changing a fixture. Reuse
   actual contained encoding, original artifacts, worked cases and reviewed exact
   generation contracts for the controlled test endpoint. Retain the actual
   provider revision/model/namespace/worker/limits. Never insert fake positive
   qualification rows or use a stub gateway to bypass the ordinary path. These
   controlled endpoint fixtures do not establish external model quality.
3. Connect the inflight model-selection and task-embedding fixtures to those
   prerequisites through the existing test owner, with each required distinct
   provider/model/profile qualified and activated before new task capture.
   Preserve original bindings while provider/model successors activate, actual
   wire requests, exact retained inflight targets, embedding-space isolation and
   explicit missing/invalid-space refusal. No larger endpoint wait or guard
   suppression may substitute for a working fixture.
4. Diagnose the separate model-free provider-bootstrap failure through its actual
   original internal job/admission/terminal report. Do not infer the same cause
   from its Failed status or accidentally require a model Prefix for model-free
   setup. Preserve atomic provider mutation, captured specification, lost-ACK
   custody, original jobs and manual setup edits. Repair its actual connected
   producer/consumer if needed; do not turn failed work into synthetic success.
5. Improve failing assertions with the existing sanitized original metadata where
   needed, without logging credentials, arbitrary candidate source or full prompt
   bodies. Review all callers/feature gates, run affected strict lint and one
   required immutable test build. Run the exact three real native cases, relevant
   missing/stale binding refusals and owned cleanup. Reuse unrelated valid
   evidence; preserve failed receipts and report only actual selected cases.
6. Record scoped acceptance, update changelog/subplan 27, commit/push and continue
   its remaining CI clusters. No full Q1, authored approval, full CI or Bob-plan
   completion follows from these fixture repairs.
