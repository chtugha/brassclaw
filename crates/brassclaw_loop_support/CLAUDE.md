# brassclaw_loop_support

Owns reusable host-side adapters for neutral loop ports.

## Main entry points

- `src/lib.rs` exposes loop support adapters and shared host-port helpers.
- `skill_context.rs` and `identity_context.rs` build prompt-safe instruction
  and identity context.
- `capability_port.rs`, `capability_surface_filter.rs`, and
  `capability_allow_set.rs` adapt host runtime capability surfaces and enforce
  profile-scoped narrowing.
- `input_queue.rs` and `input_port.rs` adapt steering/followup queues.
- `cancellation_port.rs` adapts run cancellation observations.

## Boundaries

- This crate implements neutral `brassclaw_turns` loop ports using host-owned
  services. It is adapter glue, not the executor, runner, product workflow, or
  low-level runtime.
- It may depend on host service contracts needed to adapt a port, but should not
  own provider clients, dispatcher internals, product binding, DB migrations, or
  driver registration.
- Prompt context builders may produce safe summaries and refs; full prompt
  materialization is still owned by the prompt port contract.

## Adding code

- Add one file per host adapter or context source.
- Add decorators, such as profile filters, as named types with a single policy
  responsibility.
- Put new capability-surface filtering policy in `capability_surface_filter.rs`.
  Put profile-to-allow-set construction and validation in
  `capability_allow_set.rs`.
- Add traits here only when they are host-owned inputs to an existing loop port.

## Temporal metadata

Checkpoint creation, child submission and budget approval gates obtain checked
canonical host timestamps before their writes. Gate expiry uses checked duration
arithmetic and fails without persisting an invented deadline. The PostgreSQL
checkpoint adapter retains its existing database/default and host-observation
bases; opaque checkpoint payload bytes are never re-encoded by this migration.
An optional transition-event time may be absent after a confirmed transition.

Cancellation is different host metadata: its run-local signal is not serialized
and retains the original SystemTime observation directly. Even an observation
outside the civil-calendar range must still publish and wake the same stable
first cancellation signal.

## Common mistakes

- Do not bypass `CapabilityHost` or dispatcher authority paths.
- Do not make adapters perform runner state transitions.
- Do not fold unrelated ports into `lib.rs`.
- Do not use this crate as a dumping ground for Reborn runtime composition.
