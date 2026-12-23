//! Provider-owned checked observations; an unavailable clock is not an issuer failure.
use crate::LlmError;
use brassclaw_host_api::Timestamp;
use std::time::SystemTime;

pub(crate) fn observe(provider: &str, observation: SystemTime) -> Result<Timestamp, LlmError> {
    brassclaw_host_api::checked_timestamp_from_system_time(observation).ok_or_else(|| {
        LlmError::ConfigurationChanged {
            provider: provider.into(),
        }
    })
}

pub(crate) fn now(provider: &str) -> Result<Timestamp, LlmError> {
    observe(provider, SystemTime::now())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unavailable_observation_is_nonretryable_and_never_auth_expiry() {
        let outside = SystemTime::UNIX_EPOCH
            .checked_add(std::time::Duration::from_secs(9_000_000_000_000))
            .unwrap();
        let error = observe("clock-fixture", outside).unwrap_err();
        assert!(matches!(error, LlmError::ConfigurationChanged { .. }));
        assert!(!crate::retry::is_retryable(&error));
        assert_eq!(
            observe("clock-fixture", SystemTime::UNIX_EPOCH).unwrap(),
            Timestamp::UNIX_EPOCH
        );
    }
}
