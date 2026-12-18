//! Pluggable time source for trust-policy evaluation.
//!
//! The default [`SystemClock`] checks the host's wall-clock observation before
//! policy evaluation. Tests can
//! inject a deterministic clock via [`HostTrustPolicy::with_clock`]
//! (defined in `crate::policy`) so `evaluated_at` is reproducible across
//! runs.
#![allow(dead_code)] // Scaffolding; some items kept for future use.

use brassclaw_host_api::{Timestamp, checked_timestamp_from_system_time};
use std::time::SystemTime;

use crate::TrustError;

/// Time source consumed by `HostTrustPolicy`.
pub trait Clock: Send + Sync {
    /// An unavailable or unrepresentable clock is an evaluation failure.
    fn now(&self) -> Result<Timestamp, TrustError>;
}

/// Default production clock — reads the system wall clock.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct SystemClock;

impl Clock for SystemClock {
    fn now(&self) -> Result<Timestamp, TrustError> {
        checked_timestamp_from_system_time(SystemTime::now()).ok_or(TrustError::ClockUnavailable)
    }
}

/// Test fixture: a clock that returns a fixed timestamp on every call.
/// Defined unconditionally because it is not a privilege-construction
/// surface — fabricating a timestamp grants no authority. Useful in any
/// context where deterministic evaluation is needed (audit golden files,
/// replay harnesses, fuzzers).
#[derive(Debug, Clone, Copy)]
pub(crate) struct FixedClock {
    pub instant: Timestamp,
}

impl FixedClock {
    pub(crate) fn new(instant: Timestamp) -> Self {
        Self { instant }
    }
}

impl Clock for FixedClock {
    fn now(&self) -> Result<Timestamp, TrustError> {
        Ok(self.instant)
    }
}
