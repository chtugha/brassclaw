//! Engine-owned observations; authority callers keep failure distinct from expiry.
use crate::types::error::EngineError;
use brassclaw_host_api::{Timestamp, checked_timestamp_from_system_time};

pub(crate) fn observe() -> Option<Timestamp> {
    checked_timestamp_from_system_time(std::time::SystemTime::now())
}

pub(crate) fn now() -> Result<Timestamp, EngineError> {
    observe().ok_or(EngineError::ClockUnavailable)
}
