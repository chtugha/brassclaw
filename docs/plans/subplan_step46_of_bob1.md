# B1 supporting exact-model capacity through Prefix and ordinary task capture

Status: scoped implementation and acceptance complete. R371 all-target strict
for five affected crates, twelve JS cases, seven real LLM unit/legacy cases,
R373 actual compiler/collection and R374/R375's ten native cases pass. See
[the exact receipt](../validation/2026-12-03-exact-model-context.md). This completes
subplan32's actual prerequisite and its scoped acceptance, without bypassing
the preserved R361 failures. Continue subplan27, then the existing Bob order.
Owners: existing provider definition/settings/revisions, Prefix model original /
acceptance, and ordinary task model-selection/final-request guards. No new
provider catalogue, qualification service, runtime fallback or workflow Tool.

## Original gate (before correction)

R367 strict and R368 compilation/collection pass. R369's three Source-entry
cases and R362's model-free bootstrap plus independent Prefix guards pass.
R361's two ordinary provider/embedding cases both failed at the existing native
Prefix `prepare` guard, before any provider request, with Conflict. Own PG
cleanup and Screen termination were confirmed; those runs alone did not establish
subplan32 acceptance.

Source inspection identified required per-model prefix/prompt ceilings missing
from both controlled provider definitions. It also showed a separate limitation:
`prefix_model_designs::capture_original` and `prefix_acceptances::prepare` derived
physical context only when the target equals ProviderDefinition.default_model.
The provider regression deliberately selects a different model and later another
model on the same restored provider. Changing those test models to its default
would erase its actual contract. ModelTokenLimits currently owns only two input
ceilings; their sum is not evidence of physical/deployed context.

## Connected steps

1. Audit actual model-capacity resolution through ProviderDefinition, typed
   product settings, current UI editor, immutable provider revisions, Prefix
   specification/acceptance originals, task snapshot capture, final request guard
   and native callers. Read docs/reborn/model-token-limits.md and the actual
   schemas/migrations. Reuse an existing exact-model context owner if present;
   otherwise add explicit model-scoped configuration through these existing
   owners. Verify actual names/types before implementing; do not infer a field
   or borrow another/default model's window.
2. Keep physical context, editable prefix/prompt ceilings, output reservation
   and measured whole-request counts separate. Reject unknown, invalid, stale,
   duplicate/conflicting target data before effects; no guessed model capacity,
   silent clamps, fallback libraries, or labels as qualification.
3. Implement the whole producer/storage/reader path together. Preserve exact
   historical provider definitions, default-only context semantics and Prefix
   specification/acceptance bytes. Introduce a wire successor only where actual
   framing/SQL readers require it, allocate migrations after rechecking current
   V225, and update every affected reader/guard coherently. Old running tasks
   retain their own original model, context, limits, qualification and worker.
   Current live constraints still apply without replacing historical evidence.
4. Expose the actual supported model settings through the existing product/API/
   UI path with revision CAS and preserved omitted values. Provider/model edits,
   restore/restart, qualification and ordinary task capture must consume the
   same exact immutable source, with no second mutable copy of model input caps.
5. Complete R361's genuine fixtures: explicit controlled input ceilings and exact
   configured context for every selected target. Keep the provider default
   different where the test intentionally verifies explicit model selection.
   Reuse real native artifact/design/semantic review/checked binding publication;
   retain negative guards and separate synthetic protocol evidence from model
   quality. Do not construct fake accepted rows or raise endpoint waits.
6. Review all feature/backend variants and lineage/override/current-policy/drop
   paths before one joint strict/build batch. Use meaningful exact boundary,
   historical/current original, stale/missing context, default versus non-default,
   successor/restored provider, in-flight capture, embedding isolation and real
   refusal cases. Confirm selectors and orderly owned resources; preserve R361.
7. Record scoped evidence, finish subplan32 and return to subplan27's next CI
   repair, then B1 profile/phase/behavior/Q2 and B2/B3. The temporal dependency
   migration retains its actual B2-06/B2-07 prerequisite. No Main/green-CI/full-Q1
   claim follows solely from this model-capacity correction.

## Implemented boundary

The existing provider definition owns `model_context_windows[model]`, with
positive u32 values and explicit exact-entry precedence over legacy default-only
metadata. Empty-map serialization preserves old canonical definitions. Typed
API/view, mutation identity, revision CAS, shared UI editor, target enumeration,
startup capture, Prefix original and current final guard consume that same owner.
/1 specifications keep their historical default-only meaning; /2 uses the exact
model resolver. Actual SQL framing/hash constraints need no migration. New
qualification checks original and current constraints without filling Unknown.

Actual caller acceptance includes restored/live non-default model selection,
embedding isolation/missing originals, original provider CAS and mutation reuse,
old/new specification integrity, both model roles' live hard ceilings and context,
and model-free bootstrap/lost ACK. There is no model quality or full Q1 claim.
Failed R372 and second R377 Cargo invocations are disk-preflight refusals; R377's
actual type test passed, and R378 executes its already-built authenticated binary
for six legacy cases. R376/R379 retire only stale/superseded incremental caches,
keeping current graphs, artifacts, source, evidence and permanent locks.
