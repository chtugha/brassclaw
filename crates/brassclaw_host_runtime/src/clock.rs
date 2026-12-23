//! Host-owned wall-clock observations. Failure policy stays at each caller.
use brassclaw_host_api::{Timestamp, checked_timestamp_from_system_time};

pub(crate) fn now() -> Option<Timestamp> {
    checked_timestamp_from_system_time(std::time::SystemTime::now())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ClockUnavailable;

pub(crate) fn not_expired(
    deadline: Option<Timestamp>,
    observe: impl FnOnce() -> Option<Timestamp>,
) -> Result<bool, ClockUnavailable> {
    match deadline {
        None => Ok(true),
        Some(deadline) => observe().map(|now| deadline > now).ok_or(ClockUnavailable),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn technical_observation_failure_is_distinct_from_expiry_and_absent_deadlines_are_lazy() {
        assert_eq!(
            not_expired(None, || panic!("no expiry needs no clock")),
            Ok(true)
        );
        assert_eq!(
            not_expired(Some(Timestamp::UNIX_EPOCH), || None),
            Err(ClockUnavailable)
        );
        assert_eq!(
            not_expired(Some(Timestamp::UNIX_EPOCH), || Some(Timestamp::UNIX_EPOCH)),
            Ok(false)
        );
    }
}
