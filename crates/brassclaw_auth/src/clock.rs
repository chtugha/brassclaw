//! Auth observations fail technically without inventing account/flow state.
use std::time::SystemTime;

use crate::{AuthProductError, Timestamp};

pub(crate) fn observe(observation: SystemTime) -> Result<Timestamp, AuthProductError> {
    brassclaw_host_api::checked_timestamp_from_system_time(observation)
        .ok_or(AuthProductError::BackendUnavailable)
}

pub(crate) fn now() -> Result<Timestamp, AuthProductError> {
    observe(SystemTime::now())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unsupported_observation_fails_without_a_replacement_time() {
        let outside = SystemTime::UNIX_EPOCH
            .checked_add(std::time::Duration::from_secs(9_000_000_000_000))
            .expect("supported host SystemTime range");
        assert!(matches!(
            observe(outside),
            Err(AuthProductError::BackendUnavailable)
        ));
        assert_eq!(
            observe(SystemTime::UNIX_EPOCH).unwrap(),
            Timestamp::UNIX_EPOCH
        );
    }
}
