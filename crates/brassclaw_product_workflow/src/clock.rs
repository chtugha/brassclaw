//! Optional wall-clock annotations and checked pre-admission observations.
pub(crate) fn observe() -> Option<brassclaw_host_api::Timestamp> {
    brassclaw_host_api::checked_timestamp_from_system_time(std::time::SystemTime::now())
}
