//! Private wire-only experiment; the public Timestamp alias remains unchanged.
extern crate self as brassclaw_host_api;
#[path = "support/timestamp_candidate.rs"]
mod candidate;
pub(crate) use candidate::Timestamp;
#[path = "timestamp_wire_contract.rs"]
mod original_contract;
