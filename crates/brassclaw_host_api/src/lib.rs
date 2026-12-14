//! Shared host API contracts for BrassClaw Reborn.
//!
//! `brassclaw_host_api` is the vocabulary every Reborn system-service crate uses
//! to describe authority: who is acting, which extension/runtime is acting, what
//! filesystem mounts are visible, which capabilities were granted, what resources
//! may be spent, what action is requested, and what decision/obligations the host
//! produced.
//!
//! This crate intentionally contains authority-bearing types, validation, and
//! serialization contracts only. Runtime behavior belongs in system-service
//! crates such as filesystem, resources, extensions, WASM, MCP, auth, network,
//! and kernel.
//!
//! The main contract groups are:
//!
//! - [`ids`]: validated identity, scope, extension, capability, and audit IDs.
//! - [`path`] and [`mount`]: host-internal paths, virtual durable paths, scoped
//!   runtime paths, and mount permissions.
//! - [`scope`]: [`ExecutionContext`], the authority envelope for one invocation.
//! - [`capability`]: capability descriptors and grants; declarations do not grant
//!   authority by themselves.
//! - [`action`], [`decision`], and [`approval`]: normalized requested effects,
//!   host decisions, obligations, and approval scopes.
//! - [`resource`]: budget/resource scopes, estimates, usage, and quota contracts.
//! - [`audit`]: redacted durable audit envelope shapes.
//! - [`trust`]: requested-trust vocabulary and `PackageIdentity` consumed by
//!   the host trust policy engine in `brassclaw_trust`.
//! - [`runtime_policy`]: deployment mode, runtime profile, and effective
//!   runtime policy vocabulary consumed by the resolver in
//!   `brassclaw_runtime_policy` and the host runtime planner.
//! - [`ingress`]: host-owned HTTP ingress descriptors for product/API surfaces.
#![warn(unreachable_pub)]

/// Native registration identity for the sealed single-original Pure operation.
/// A matching binding identifies the seam; current kernel policy still grants
/// or denies the actual dispatch independently.
pub const ORIGINAL_PURE_INVOKE_CAPABILITY_ID: &str = "builtin.pure_review.invoke_original";

pub mod action;
pub mod approval;
pub mod audit;
pub mod capability;
pub mod capability_profile;
pub mod cdylib_abi;
pub mod credential_requirement;
pub mod decision;
pub mod dispatch;
mod dotted_id;
pub mod error;
pub mod host_port;
pub mod http;
pub mod ids;
pub mod ingress;
pub mod json;
pub mod monty_resources;
pub mod mount;
pub mod path;
pub mod resource;
pub mod runtime;
pub mod runtime_policy;
pub mod scope;
pub mod task_preparation;
pub mod trust;

// Flat re-exports are intentional: downstream Reborn service crates consume
// `brassclaw_host_api` as a contract prelude, while module docs remain the
// authoritative grouping for each vocabulary family.
pub use action::*;
pub use approval::*;
pub use audit::*;
pub use capability::*;
pub use capability_profile::*;
pub use cdylib_abi::*;
pub use credential_requirement::*;
pub use decision::*;
pub use dispatch::*;
pub use error::*;
pub use host_port::*;
pub use http::*;
pub use ids::*;
pub use ingress::*;
pub use json::JsonValue;
pub use monty_resources::*;
pub use mount::*;
pub use path::*;
pub use resource::*;
pub use runtime::*;
pub use runtime_policy::*;
pub use scope::*;
pub use trust::*;

/// Canonical timestamp type for host API wire contracts.
mod timestamp_wire_candidate;
pub use timestamp_wire_candidate::Timestamp;
