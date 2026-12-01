//! Skill component types, validation, and DB-backed storage for BrassClaw.
//!
//! The v1 SKILL.md subsystem (filesystem install/remove, host-FS registry
//! discovery, and the remote catalog) has been removed. Skills are v3
//! components (class codes 1/2/3) stored in `reborn_skills` and injected into
//! the base prompt by the runtime.
//!
//! - **`types`** + **`v2`** — Data structures (`SkillManifest`, `V2SkillMetadata`, etc.)
//! - **`validation`** — Name/content escaping, credential spec validation
//! - **`db_store`** — `reborn_skills` reader/writer (feature `db-store`)
//!
//! # Feature gates
//!
//! - `v1-types` — gates `types`, `component_type`, and their re-exports.
//!   These belong to the v1 SKILL.md filesystem subsystem; only enable for
//!   the v1→v3 migration importer and legacy SKILL.md parsing paths.
//! - `v2-compat` — gates `v2` and its re-exports.
//!   Bridge types for the MemoryDoc-backed v2 skill_tracker path; do not add
//!   new consumers.
//! - `db-store` — gates `db_store` and its re-exports.
//!   The `reborn_skills` CRUD store; required when the engine uses the DB
//!   fast path (`skills-db` feature on `brassclaw_engine`).

/// v3 content escaping and name/path validation — always compiled.
/// Legacy credential-spec validation requires `v1-types`.
pub mod validation;

/// Strict recursive v3 input/result contracts. Validation does not establish
/// component or association approval and never grants Tool authority.
pub mod value_contract;

/// Machine-readable usage and exact-combination evidence declarations. Parsing
/// does not establish trusted evidence, activate components or grant authority.
pub mod association_contract;

/// Independent pure-PythonCode review declarations. Parsing supplies no trusted
/// review provenance, source qualification, component activation or authority.
pub mod pure_component_contract;

/// Immutable revision data and complete exact dependency retention. These types
/// do not establish review provenance, activation or Tool authority.
pub mod component_revision;

/// Strict retained Recipe/variant model-input declarations; no approval or grant.
pub mod recipe_model_input;

/// Strict post-turn proposal decoding; parsing never approves or activates.
pub mod completed_turn_analysis;

/// Private consumer Recipe, canonical usage variants and executable associations.
mod builtin_bootstrap;
pub mod completed_turn_review_components;
/// Private original Pure invocation usage and independent receipt encoder.
pub mod pure_case_components;
/// Pure validator rule aggregation; full class review and approval are separate.
pub mod validator_components;

pub mod bootstrap_answer_workflow;
/// Packaged typed reply/history drafts and exact source-integrity comparison.
/// Existing Tool artifacts, behavioral review, approval and activation are separate.
pub mod global_bootstrap_components;
/// Canonical single-usage offline encoding drafts; qualification is separate.
pub mod model_encoding_components;
/// Pure bootstrap prompt/answer drafts; qualification and activation are separate.
pub mod prefix_bootstrap_components;
/// Pure reusable source-compiler stages; qualification and activation are separate.
pub mod prefix_compiler_components;
pub mod prefix_design_components;
/// Reusable immutable-generation usages; runtime bootstrap/activation are separate.
pub mod prefix_generation_components;
pub mod prefix_generation_original_components;
pub mod prefix_generation_rules;
pub mod prefix_measurement_components;
pub mod prefix_pair_case_components;
/// Shared effect-free prefix rendering draft; qualification and activation are separate.
pub mod prefix_reference_components;
/// One reusable ordered UTF-8 hashing usage of the existing JSON Tool.
pub mod utf8_digest_components;

/// Typed explicit model usage and its finite JSON command-input profile.
pub mod model_completion_components;

/// Standalone strict JSON usage over the existing primitive; qualification is separate.
pub mod strict_json_components;

/// Typed successor drafts for the existing bounded HTTP GET usage.
pub mod http_get_components;
/// Pure exact-content source-check projections; provenance/storage are separate.
pub mod prefix_registered_source_components;
pub mod prefix_source_check_components;
pub mod prefix_source_components;

/// Immutable class-10 root source/compiler/port definitions. Parsing is neither
/// protected-root review nor a system-seed provenance/activation shortcut.
pub mod orchestrator_contract;

/// Instance-wide append-only revision storage, separate from the legacy mutable
/// component tables. Draft retention never makes a revision executable.
#[cfg(feature = "db-store")]
pub mod revision_store;

/// Shared passive symbol and public-export grammar.
pub mod preload_identifier;
/// Shared structural contract for retained selections `/1` and `/3`.
/// Lives here so both `review_selection_store` and the Engine can consume it
/// without a crate cycle.
pub mod retained_selection_contract;
/// Existing IBS wire grammar; execution and approval remain with their owners.
pub mod retained_step_link;

/// Exact immutable authoring subjects, separate from review and activation.
#[cfg(feature = "db-store")]
pub mod review_submission_store;

/// Exact immutable authored association/review records and transactional human
/// decisions. Trusted Q1/behavior producers and catalogue activation are separate.
#[cfg(feature = "db-store")]
pub mod association_review_store;
#[cfg(feature = "db-store")]
pub mod review_evidence_store;

/// `reborn_skills` DB reader/writer — gated on `db-store` feature.
#[cfg(feature = "db-store")]
pub mod db_store;

// ── v1-types: SKILL.md filesystem-era types ──────────────────────────────────
// Gated so that crates that do not need v1 parsing cannot accidentally pull in
// keyword-scoring, setup-marker, and credential-spec infrastructure.

/// v1 SKILL.md manifest, activation criteria, credential specs, and loaded-skill
/// types.  Gated on `v1-types`; do not add new consumers outside the migration
/// importer.
#[cfg(feature = "v1-types")]
pub mod types;

/// v2-era role-intersection component-type dispatch (ComponentType /
/// ComponentTypeSet).  Superseded in v3 by `consumer_tags`; gated on
/// `v1-types` because it is only needed when parsing SKILL.md manifests.
#[cfg(feature = "v1-types")]
pub mod component_type;

// ── v2-compat: MemoryDoc-backed v2 skill metadata ────────────────────────────
// Bridge types used exclusively by brassclaw_engine::memory::skill_tracker.
// Do not add new consumers; migrate telemetry to reborn_skills columns instead.

/// v2 MemoryDoc skill metadata bridge types.  Gated on `v2-compat`; do not
/// add new consumers.
#[cfg(feature = "v2-compat")]
pub mod v2;

// ── Re-exports (v3 core — always available) ───────────────────────────────────

pub use validation::{
    SafeRelativePathError, escape_skill_content, escape_xml_attr, normalize_line_endings,
    normalize_safe_relative_path, validate_credential_name, validate_path_pattern,
    validate_skill_name,
};

#[cfg(feature = "v1-types")]
pub use validation::validate_credential_spec;

// ── Re-exports (v1-types feature) ─────────────────────────────────────────────

#[cfg(feature = "v1-types")]
pub use component_type::{ComponentType, ComponentTypeSet};

#[cfg(feature = "v1-types")]
pub use types::{
    ActivationCriteria, GatingRequirements, LoadedSkill, MAX_PROMPT_FILE_SIZE,
    ProviderRefreshStrategy, SkillCredentialLocation, SkillCredentialSpec, SkillManifest,
    SkillOAuthConfig, SkillSource,
};

pub mod bootstrap_setup_components;
