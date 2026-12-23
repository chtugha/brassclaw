//! Reborn loop drivers, host factory, and model-gateway bridge.
//!
//! This crate is an **internal** assembly building block. The only sanctioned
//! downstream consumer is `brassclaw_reborn_composition`, which composes the
//! items declared here with substrate facades into a runnable agent and
//! re-exposes a task-level handle. The dependency boundary tests in
//! `brassclaw_architecture` enforce that nothing else takes a normal cargo
//! dependency on this crate.
//!
//! The public surface here is intentionally a **directory of modules**, not a
//! shopping list of types. Each module is reachable by path
//! (`brassclaw_reborn::driver_registry::DriverRegistry`,
//! `brassclaw_reborn::model_gateway::LlmProviderModelGateway`, …) so that a
//! glance at this file tells a reader what areas exist without enumerating
//! every type. We deliberately do **not** flatten the modules via a wall of
//! `pub use` re-exports — that was the noisy "speculative public API" pattern
//! the boundary tests are designed to prevent.

pub mod app_loop_family;
mod clock;
pub mod content_cache_port;
pub mod driver_registry;
pub mod failure_categories;
pub mod hook_gate_refs;
pub mod local_trigger_access;
pub mod loop_driver_host;
pub mod loop_exit_applier;
pub mod milestone_events;
pub mod model_routes;
pub mod monty_attempt_fence;
pub mod monty_model_capability;
mod monty_reply_capability;
pub mod monty_task_host;
mod monty_task_ports;
pub mod planned_driver;
pub mod planned_driver_factory;
pub mod production_readiness;
pub mod runtime;
pub mod subagent;
pub mod text_loop_driver;
pub mod thread_scope;
pub mod turn_runner;

#[cfg(feature = "root-llm-provider")]
pub mod model_gateway;
