//! Producer-owned observations; never substitute a date after clock failure.
use brassclaw_host_api::{Timestamp, checked_timestamp_from_system_time};

#[derive(Clone, Copy, Debug, thiserror::Error)]
#[error("trace clock unavailable")]
pub(crate) struct ClockUnavailable;

pub(crate) fn observe() -> Option<Timestamp> {
    checked_timestamp_from_system_time(std::time::SystemTime::now())
}

pub(crate) fn now() -> Result<Timestamp, ClockUnavailable> {
    observe().ok_or(ClockUnavailable)
}
