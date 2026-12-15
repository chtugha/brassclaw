//! Pluggable time source for trust-policy evaluation.
//!
//! The default [`SystemClock`] checks the host's wall-clock observation before
//! policy evaluation. Tests can
//! inject a deterministic clock via [`HostTrustPolicy::with_clock`]
//! (defined in `crate::policy`) so `evaluated_at` is reproducible across
//! runs.
#![allow(dead_code)] // Scaffolding; some items kept for future use.

use brassclaw_host_api::Timestamp;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::TrustError;

/// Time source consumed by `HostTrustPolicy`.
pub trait Clock: Send + Sync {
    /// An unavailable or unrepresentable clock is an evaluation failure.
    fn now(&self) -> Result<Timestamp, TrustError>;
}

/// Default production clock — reads the system wall clock.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct SystemClock;

impl Clock for SystemClock {
    fn now(&self) -> Result<Timestamp, TrustError> {
        timestamp_from_system_time(SystemTime::now())
    }
}

fn timestamp_from_system_time(value: SystemTime) -> Result<Timestamp, TrustError> {
    let (negative, elapsed) = match value.duration_since(UNIX_EPOCH) {
        Ok(elapsed) => (false, elapsed),
        Err(error) => (true, error.duration()),
    };
    let seconds = i64::try_from(elapsed.as_secs()).map_err(|_| TrustError::ClockUnavailable)?;
    let nanos = elapsed.subsec_nanos();
    let (seconds, nanos) = if negative {
        let seconds = seconds
            .checked_neg()
            .and_then(|seconds| seconds.checked_sub(i64::from(nanos != 0)))
            .ok_or(TrustError::ClockUnavailable)?;
        (seconds, if nanos == 0 { 0 } else { 1_000_000_000 - nanos })
    } else {
        (seconds, nanos)
    };
    Timestamp::from_timestamp(seconds, nanos).ok_or(TrustError::ClockUnavailable)
}

/// Test fixture: a clock that returns a fixed timestamp on every call.
/// Defined unconditionally because it is not a privilege-construction
/// surface — fabricating a timestamp grants no authority. Useful in any
/// context where deterministic evaluation is needed (audit golden files,
/// replay harnesses, fuzzers).
#[derive(Debug, Clone, Copy)]
pub(crate) struct FixedClock {
    pub instant: Timestamp,
}

impl FixedClock {
    pub(crate) fn new(instant: Timestamp) -> Self {
        Self { instant }
    }
}

impl Clock for FixedClock {
    fn now(&self) -> Result<Timestamp, TrustError> {
        Ok(self.instant)
    }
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
                assert_eq!(timestamp_from_system_time(value).unwrap(), expected);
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
                assert_eq!(
                    timestamp_from_system_time(value),
                    Err(TrustError::ClockUnavailable)
                );
            }
        }
    }
}
