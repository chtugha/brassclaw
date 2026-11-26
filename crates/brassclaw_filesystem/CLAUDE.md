# brassclaw_filesystem guardrails

`brassclaw_filesystem` is the **universal storage dispatch fabric** for BrassClaw.
There is one trait (`RootFilesystem`), one entry type (`Entry`), one mount
table (`CompositeRootFilesystem`). Every persistence concern in the workspace
(secrets, leases, processes, memory documents, project files, event logs,
engine state, settings, …) lives behind a single set of ops: `put` / `get` /
`delete` / `list_dir` / `query` / `get_metadata` / `query_metadata` /
`ensure_index` / `stat` / `begin` /
`append` / `tail`.

This supersedes the earlier "bytes mount; structured records stay typed"
boundary recorded in
`docs/reborn/2026-04-25-storage-catalog-and-placement.md`. The override is
codified in `docs/reborn/2026-05-14-universal-fs-dispatch.md` (the new ADR).

## What this crate owns

- `RootFilesystem` (`src/root.rs`) — the one trait every backend and the
  composite dispatcher implement.
- `Entry` / `VersionedEntry` / `RecordKind` / `RecordVersion` / `SeqNo` /
  `CasExpectation` / `ContentType` (`src/record.rs`) — the universal stored
  thing and its associated primitives.
- `IndexSpec` / `IndexName` / `IndexKey` / `IndexValue` / `IndexKind` /
  `Filter` / `Page` (`src/index.rs`) — declarative index/query primitives.
  No SQL strings cross this boundary.
- `BackendCapabilities` / `IndexCapability` / `TxnCapability`
  (`src/types.rs`) — declared up front; mount-time validation refuses a
  backend that cannot serve what a consumer demands.
- `StorageTxn` / `EventRecord` (`src/backend.rs`) — supporting handle types.
- `CompositeRootFilesystem` / `MountDescriptor` / `FilesystemCatalog`
  (`src/catalog.rs`) — the longest-prefix mount table.
- `ScopedFilesystem` (`src/scoped.rs`) — the invocation-scoped view that
  higher-level stores accept in their constructor. Performs the permission
  check against `MountView` before any backend dispatch.
- Backends: `LocalFilesystem`, `PostgresRootFilesystem`,
  `InMemoryBackend`, `HsmBackend`. All implement
  `RootFilesystem`.
- Backend containment checks (symlink traversal, mount escape, raw-host
  path prevention).

## What this crate does NOT do

- Define a separate "backend trait" parallel to `RootFilesystem`. There is
  one trait. `CompositeRootFilesystem` is itself a `RootFilesystem` that
  dispatches by mount; there is no two-tier `Backend` / `Dispatcher`
  split. Adding a parallel trait is exactly the duplication this rework
  removed.
- Own product-shaped paths or schemas. Path conventions (`/secrets/...`,
  `/memory/...`, `/engine/threads/...`) live in the consumer crates.
- Hold raw host paths in public types. `HostPath` stays backend-internal
  and is not serializable.
- Depend on `brassclaw_*` system-service or runtime crates other than
  `brassclaw_host_api` and `brassclaw_safety`, except the optional PostgreSQL
  backend's `brassclaw_pg::wire_capacity` dependency for shared protocol
  representation checks. This exception supplies no pool owner or workflow.

## Invariants new code must preserve

1. **One trait, one Entry, one dispatch fabric.** Adding a parallel
   trait/type to handle a special case is a sign to either widen `Entry`
   or extend `RootFilesystem`. Don't fork.
2. **CAS is the floor.** Every multi-step store operation (claim, consume,
   transition) is implemented with `put(_, _, CasExpectation::Version)` +
   retry on `FilesystemError::VersionMismatch`. Consumers must never assume
   `begin`/`StorageTxn` is available; backends that don't expose it return
   `Unsupported` and that must be a working path.
3. **Capabilities are declared, not discovered.** A backend that cannot
   serve an `IndexKind::Vector` or a `Filter::Range` declares so up front
   via `BackendCapabilities`; mount-time validation refuses the attachment.
   Runtime `Unsupported` errors are a fallback, not the primary signal.
4. **Indexed projection is the only queryable surface.** Backends never
   parse `Entry::body` to evaluate filters. Everything queryable lives in
   `Entry::indexed`. This keeps the indexing contract portable across SQL,
   filesystem-sidecar, and HSM backends.
5. **Encryption-at-rest is a backend decorator.** `EncryptedBackend`
   (forthcoming) wraps an inner backend and encrypts `Entry::body` plus any
   `IndexValue::Bytes` projection while letting scalar indexed projections
   (`scope`, `status`, …) pass through unencrypted. In that future design, sensitive stores would write through an
   encryption-decorated mount. Today `FilesystemSecretStore` owns encryption
   through `SecretsCrypto`; do not change it to plaintext writes. Migrate only
   when an actual integrated replacement preserves and validates confidentiality.
6. **No raw host paths leak.** Backends translate `VirtualPath` /
   `ScopedPath` to host paths internally and never carry host paths in
   public types or error display output.
7. **Tenant/user virtual-path scoping is preserved.** Multi-tenant
   deployments rely on the path prefix to route to per-tenant mounts. New
   persistence behavior must keep the scope keys in the path, not
   exclusively in `Entry::indexed`.

## Legacy bytes plane (transitional)

`read_file` / `write_file` / `append_file` / `list_dir` / `stat` /
`delete` / `create_dir_all` remain on `RootFilesystem` during the
migration window. Default impls route reads/writes through `put`/`get` so
existing backends (and existing consumer code) continue to work without
changes. These methods will be removed entirely once
`src/db/` is dissolved (task #17 of the storage rework). Do not add new
consumers of the legacy methods — new code should call `put`/`get`/
`query`/etc. directly.

## When you're editing this crate

- Follow [the development validation policy](../../docs/development-policy.md)
  to select focused checks and reuse applicable evidence. The current crate has
  default and `postgres` feature configurations; it has no `libsql` feature.
  SQL semantics require actual PostgreSQL/caller acceptance alongside applicable
  crate contracts and affected-package lint.
- New `Entry` shapes (record kinds, indexed projections) belong in the
  consumer crate, not here. This crate only owns the trait surface and
  shared primitives.
- New backend implementations live as siblings under `src/` and implement
  `RootFilesystem`. Declare capabilities accurately; the mount table
  enforces them.
- Any change to the trait surface needs an accompanying
  `InMemoryBackend` test demonstrating the new op in
  `src/in_memory.rs::tests`.


## Body-free structural projection

`EntryMetadata` is a read projection containing only canonical path and optional
record kind. It is not another stored Entry or proof of payload validity.
`get_metadata` is exact; `query_metadata` returns live pages of entries at/below
the requested prefix, excluding directories, ordered by UTF-8 path bytes.
Neither reads/clones bodies or indexed values. Consumers retain domain filtering
and complete pagination. There is no default full-body fallback.

The separate appended `Capability::EntryMetadata` advertises both methods.
PostgreSQL and in-memory implement it; CompositeRootFilesystem forwards through
the existing longest matching mount, as ordinary query does. This does not add
cross-mount query federation. Scoped reads require read permission; metadata
queries require both read and list. Byte-only/HSM and legacy memory adapters do
not claim this record projection. A future encryption decorator can forward it
without decrypting payloads. The existing indexed Filter contract is unchanged.

`query_index_metadata(prefix, key, page)` additionally projects one selected
index field as `EntryIndexMetadata { metadata, value }`. Its separate appended
`Capability::EntryIndexMetadata` does not imply permission. Missing fields are
`None`; malformed selected JSON/container data is an error. Unrequested fields
and bodies are not returned or validated. It uses the same page order, selected
mount and read+list gate; there is no materialized-entry fallback.

## Bounded record body projection

`get_record_body_bounded(path, expected_kind, max_bytes)` projects only the
matching record's body and version from one atomic backend read. Missing and
TooLarge are distinct; a wrong kind, directory or corrupt version is an error.
It never fetches indexed metadata/content type or uses a get/stat fallback.
The appended `BoundedRecordBody` support flag is currently implemented by
PostgreSQL and forwarded through the selected Composite mount. Other backends,
including InMemory, use the explicit Unsupported default and do not claim it.
This trusted root operation grants no scoped permission or Tool authority.
