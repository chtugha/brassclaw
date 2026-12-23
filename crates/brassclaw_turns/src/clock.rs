//! Turn-owned wall-clock observations. An unavailable instant is never replaced.
use std::time::SystemTime;

use brassclaw_host_api::{Timestamp, checked_timestamp_from_system_time};

use crate::TurnError;

pub(crate) fn observe(observation: SystemTime) -> Result<Timestamp, TurnError> {
    checked_timestamp_from_system_time(observation).ok_or_else(|| TurnError::Unavailable {
        reason: "turn clock is outside the supported timestamp range".into(),
    })
}

pub(crate) fn now() -> Result<Timestamp, TurnError> {
    observe(SystemTime::now())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unavailable_observation_is_a_typed_error_without_a_replacement_instant() {
        let outside = SystemTime::UNIX_EPOCH
            .checked_add(std::time::Duration::from_secs(9_000_000_000_000))
            .expect("supported host SystemTime range");
        assert!(matches!(
            observe(outside),
            Err(TurnError::Unavailable { .. })
        ));
    }
}
