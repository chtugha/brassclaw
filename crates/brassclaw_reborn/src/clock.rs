//! Producer-owned checked host observations for admission and hook-gate custody.
use brassclaw_host_api::{Timestamp, checked_timestamp_from_system_time};
use std::time::SystemTime;

pub(crate) fn observe(value: SystemTime) -> Result<Timestamp, &'static str> {
    checked_timestamp_from_system_time(value).ok_or("host timestamp unavailable")
}

pub(crate) fn now() -> Result<Timestamp, &'static str> {
    observe(SystemTime::now())
}
