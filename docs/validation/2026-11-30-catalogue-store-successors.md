# Catalogue store successors and complete administrative delivery — 2026-11-30

The verified per-method audit is in
[the completed store subplan](../plans/subplan_step6_of_bob1.md). The old full-row
DTO/29-column decoder, unused scoped lists, raw status/tag mutation and unbound
Catalogue insert/queue APIs are retired. They had no product caller requiring a
new implementation: the actual replacements are the existing Settings service,
accepted Engine/Prefix delivery and `queued_review_submission::create` ->
`create_and_submit_review`. No error stub, fake caller or warning suppression
replaces them. Complete constructor fields and serialized definitions survive;
the real original-writer and insertion bodies remain byte-identical. Its
API/imports use the same `skills-db` gate as its
actual caller. The module-wide dead-code allowance is removed.

The two canonical seed callers now use an exact four-part-scope/name UUID
projection. Nil identities fail explicitly. Existing child append retains its
deterministic/idempotent union; an actual missing/foreign target now returns an
error using the affected-row count. No immutable revision, SQL column, historical
subject or operator metadata is removed/reinterpreted. Full administrative
detail still uses `to_jsonb(t)`, including pending/private/rejected inspection.

The actual shared Settings list also had a hidden `LIMIT 500` and a decoder that
silently dropped bad rows or fabricated empty tags. It now returns all eligible
non-rejected rows with UUID tie-breaking and explicit decode failures. The summary
UID preserves the stored signed BIGINT instead of wrapping negatives into unsigned
values. Positive HTTP numbers are unchanged; the one actual Rust constructor
and frontend field use were inspected. This is metadata, not approval authority.

| Real native acceptance | Result |
| --- | --- |
| Original-bound Catalogue creation, full metadata, >500 ordered rows, pending/private inspection, same-tenant operator visibility, tenant exclusion, signed wire UID, decode failure, forged provenance rejection | 1 passed |
| Real queue-trigger rejection, independently counted trigger hit, full rollback, retry and idempotent same-original recovery | 1 passed |
| Actual private packaged constructor, scoped identity, deterministic repeated append, missing/foreign/nil refusal and no invented approval/review | 1 passed |
| Still-live Recipe/PythonCode pending-system-label regression | 1 passed |
| Existing Settings recipe/PythonCode/detail/list/error/tenant cases | 5 passed |
| Actual class-23 private Work/global Monty/confirmation, positive and negative metadata, migrated status-reader caller | 1 passed, 25.67 s |
| Composition/ProductWorkflow default all-target Clippy, `-D warnings` | Passed, 51.35 s |
| Same affected crates, `postgres,skills-db`, all-target Clippy, `-D warnings` | Passed, 160.51 s |
| Selected Rust formatting and whitespace | Passed |

The accepted manifest is
`target/validation/b1-catalogue-store-build-20261130-r3/accepted.json`.
Source SHA256: `9848e5495537ec7c49f6ae7c83126180156b9493e6fec39f3a045f52c3bbc965`
(10,034 captured inputs and actual compiler dependencies). Harness SHA256:
`c9cbe04b63d40b5b249111963b570dccc1e68f2ec7db9e68edcc2434ff302c6e`.
The normal companion worker is separately retained and hashed. Worker/test builds
passed in 0.67/464.62 s. All ten native cases used this source and real owned PG;
the Work case used pinned local offline model/oracle artifacts without a model
service call. Servers stopped normally, own PID files were absent, every final
message arrived and all owned Screen sessions ended.

Failed attempts are retained: the first compile exposed one missed test-only
`Store::get` caller, now migrated to the existing Settings reader; a subsequent
launch and the production half of the first lint wrapper stopped at the disk
guard before Cargo. Default lint had already passed; its exact-source/log result
was preserved and reused, never rerun or relabelled as an entirely passing wrapper.
Production lint then passed separately on the same unchanged source. Cache
cleanup remained under the canonical lock and retained executables, source,
receipts and current normal/test codegen. It removed older finalized sessions,
completed small integration-test caches and selected analysis-only profiles;
individual inventories/results remain under `target/validation`. Disk guards
were never weakened. No source, database, required artifact or foreign process
was deleted/stopped.

Post-acceptance plan/status/receipt edits are unembedded navigation; product,
test, facade and changelog bytes match the accepted input manifest. This closes
only the bounded consumer/store subplans. Complete class required rules,
qualified Q1 phases, authored behavior/human Q2, approval/publication, remaining
legacy Recipe/PythonCode writers and all three Bob plans remain open in their
existing owners. No full-Q1 or activation is inferred from a row label.
