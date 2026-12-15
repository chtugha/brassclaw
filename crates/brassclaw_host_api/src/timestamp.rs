//! Canonical timestamp vocabulary and pure checked input conversion.
//! Producers own clock acquisition and their error policy; this module reads no clock.

use std::time::{SystemTime, UNIX_EPOCH};

/// Canonical timestamp type for host API wire contracts.
pub type Timestamp = chrono::DateTime<chrono::Utc>;

/// Validate a producer-supplied wall-clock observation without panicking,
/// clamping or substituting another instant. This neither acquires a clock
/// nor decides whether its caller may proceed after conversion fails.
pub fn checked_timestamp_from_system_time(value: SystemTime) -> Option<Timestamp> {
    let (negative, elapsed) = match value.duration_since(UNIX_EPOCH) {
        Ok(elapsed) => (false, elapsed),
        Err(error) => (true, error.duration()),
    };
    let seconds = i64::try_from(elapsed.as_secs()).ok()?;
    let nanos = elapsed.subsec_nanos();
    let (seconds, nanos) = if negative {
        let seconds = seconds.checked_neg()?.checked_sub(i64::from(nanos != 0))?;
        (seconds, if nanos == 0 { 0 } else { 1_000_000_000 - nanos })
    } else {
        (seconds, nanos)
    };
    Timestamp::from_timestamp(seconds, nanos)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn checked_wall_clock_preserves_epoch_and_fractional_negative_instants() {
        let offsets = [
            Duration::ZERO,
            Duration::from_nanos(1),
            Duration::from_nanos(999_999_999),
            Duration::from_secs(1),
            Duration::new(1, 123_456_789),
            Duration::new(1_800_000_000, 987_654_321),
        ];
        for offset in offsets {
            for value in [UNIX_EPOCH + offset, UNIX_EPOCH - offset] {
                let expected: chrono::DateTime<chrono::Utc> = value.into();
                assert_eq!(checked_timestamp_from_system_time(value).unwrap(), expected);
            }
        }
    }

    #[test]
    fn checked_wall_clock_refuses_values_outside_the_timestamp_range() {
        for seconds in [
            chrono::DateTime::<chrono::Utc>::MIN_UTC.timestamp() - 1,
            chrono::DateTime::<chrono::Utc>::MAX_UTC.timestamp() + 1,
        ] {
            let offset = Duration::from_secs(seconds.unsigned_abs());
            let value = if seconds < 0 {
                UNIX_EPOCH.checked_sub(offset)
            } else {
                UNIX_EPOCH.checked_add(offset)
            };
            // Platforms may already reject this value at the SystemTime boundary.
            if let Some(value) = value {
                assert_eq!(checked_timestamp_from_system_time(value), None);
            }
        }
    }
}
