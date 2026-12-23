//! Checked calendar observations for host-owned checkpoint/admission metadata.
use brassclaw_host_api::{Timestamp, checked_timestamp_from_system_time};
use brassclaw_turns::TurnError;
use std::time::SystemTime;

pub(crate) fn observe(observation: SystemTime) -> Result<Timestamp, TurnError> {
    checked_timestamp_from_system_time(observation).ok_or_else(|| TurnError::Unavailable {
        reason: "host timestamp unavailable".into(),
    })
}

pub(crate) fn now() -> Result<Timestamp, TurnError> {
    observe(SystemTime::now())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unavailable_observation_is_not_replaced_with_another_time() {
        let outside = SystemTime::UNIX_EPOCH
            .checked_add(std::time::Duration::from_secs(9_000_000_000_000))
            .unwrap();
        assert!(matches!(
            observe(outside),
            Err(TurnError::Unavailable { .. })
        ));
        assert_eq!(
            observe(SystemTime::UNIX_EPOCH).unwrap(),
            Timestamp::UNIX_EPOCH
        );
    }
}
