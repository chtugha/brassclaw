//! Secret-owner clock checks. Unavailable observations never authorize a lease
//! response or time-bounded material; a confirmed consume stays consumed.
use std::time::SystemTime;

use brassclaw_host_api::{Timestamp, checked_timestamp_from_system_time};
use time::SignedDuration;

use crate::SecretStoreError;

pub(crate) fn observe(observation: SystemTime) -> Result<Timestamp, SecretStoreError> {
    checked_timestamp_from_system_time(observation).ok_or_else(|| {
        SecretStoreError::StoreUnavailable {
            reason: "secret clock is outside the supported timestamp range".into(),
        }
    })
}

pub(crate) fn now() -> Result<Timestamp, SecretStoreError> {
    observe(SystemTime::now())
}

pub(crate) fn expired(deadline: Option<Timestamp>) -> Result<bool, SecretStoreError> {
    match deadline {
        Some(deadline) => Ok(deadline <= now()?),
        None => Ok(false),
    }
}

pub(crate) fn lease_deadline(
    now: Timestamp,
    ttl: SignedDuration,
) -> Result<Timestamp, SecretStoreError> {
    now.checked_add(ttl)
        .ok_or_else(|| SecretStoreError::StoreUnavailable {
            reason: "secret lease deadline is outside the supported timestamp range".into(),
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unsupported_system_observation_returns_no_replacement_timestamp() {
        let outside = SystemTime::UNIX_EPOCH
            .checked_add(std::time::Duration::from_secs(9_000_000_000_000))
            .expect("supported host SystemTime range");
        assert!(matches!(
            observe(outside),
            Err(SecretStoreError::StoreUnavailable { .. })
        ));
    }
}
