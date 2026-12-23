pub(crate) fn observed_now() -> brassclaw_auth::Timestamp {
    brassclaw_host_api::checked_timestamp_from_system_time(std::time::SystemTime::now())
        .expect("controlled test observation is representable")
}
