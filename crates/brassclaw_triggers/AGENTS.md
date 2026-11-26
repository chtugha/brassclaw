> **Current scope / source correction — 2026-11-26 (F160):** The referenced trigger implementation plan is a historical journal, not an active PR queue. Trigger domain/claims, trusted submit, CLI poller and source tests exist; WebUI handlers include CRUD/state/fire/runs beyond the old read-only milestone. These sources do not prove current browser/provider or external delivery acceptance. Route candidates, target validation, attempts/receipts and actual adapter delivery remain separate owners; do not restart the old branch/PR sequence. See [implementation-status.md](../../docs/implementation-status.md) for current scope.

# Agent Map - brassclaw_triggers

## Start Here

- Read `Cargo.toml` for backend feature shape.
- Read `src/lib.rs` for trigger domain contracts and repository traits.
- Use `docs/reborn/contracts/triggers.md` as the source of truth before changing behavior.

## What This Crate Owns

- Trigger records, schedule validation, source-provider evaluation, deterministic fire identity, and repository contracts.
- In-memory test behavior and durable trigger repository backends.
- Deterministic poller tick logic behind trigger-owned repository/materializer/submitter/state-lookup ports.
- Cron validation, including rejection of schedules that can fire more often than once per minute.
- Backend-specific trigger repositories accept typed, already-open PostgreSQL handles; inspect actual constructors.
- This crate must not own database URL/path/env parsing, bootstrap config, or generic database accessors.

## Do Not Move In Here

- Poller lifecycle, background worker startup/shutdown, routine bridges, or composition wiring.
- First-party trigger capabilities such as create/list/remove.
- Trusted inbound turn wiring, product adapter behavior, or outbound delivery resolution.
- PostgreSQL handle construction, connection-string validation, production substrate selection, or shared Reborn database bootstrap.
- Composition/bootstrap owns those boundaries and passes typed handles into repository constructors.

## Validation

- Fast local check: `cargo test -p brassclaw_triggers`
- Backend check: `cargo test -p brassclaw_triggers` (no `libsql` feature exists; live PostgreSQL coverage needs the actual DB harness)
- Lint check: `cargo clippy -p brassclaw_triggers --all-targets --all-features -- -D warnings`
- Boundary check after dependency changes: `cargo test -p brassclaw_architecture reborn_crate_dependency_boundaries_hold`

## Agent Notes

- Fire identity is deterministic from `(tenant_id, trigger_id, fire_slot)`; do not add a separate fire-id ledger for replay/idempotency.
- `TriggerRepository` and `TriggerSourceProvider` are the extension points; use them instead of cross-crate shortcuts.
- Preserve tenant/trigger scoping in every repository operation, including global due queries.
- Validate records at repository boundaries and keep focused tests for schedule, identity, round-trip, due-query, and scoped remove behavior.
