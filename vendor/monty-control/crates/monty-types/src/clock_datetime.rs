//! Ephemeral clock/zone input. Persisted `OsPolicy` continues to store the same
//! seconds/microseconds and timezone definitions, not this implementation type.
#[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
use std::time::SystemTime;
#[cfg(all(target_arch = "wasm32", target_os = "unknown"))]
use web_time::SystemTime;

use jiff::civil::DateTime as CivilDateTime;
use time::UtcDateTime;

/// A checked calendar instant used by the sandbox clock and timezone policy.
/// Carries the historical represented leap fraction without normalizing it
/// into another second. Constructing it acquires no clock or host authority.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClockDateTime {
    utc: UtcDateTime,
    leap: bool,
}

impl ClockDateTime {
    pub(super) const UNIX_EPOCH: Self = Self {
        utc: UtcDateTime::UNIX_EPOCH,
        leap: false,
    };

    /// Validate seconds and a nanosecond fraction in the previous calendar range.
    /// A fraction in 1..2 billion represents a leap second only at second 59.
    #[must_use]
    pub fn from_timestamp(seconds: i64, nanoseconds: u32) -> Option<Self> {
        if nanoseconds >= 2_000_000_000 || (nanoseconds >= 1_000_000_000 && seconds.rem_euclid(60) != 59) {
            return None;
        }
        let utc = UtcDateTime::from_unix_timestamp_nanos(
            i128::from(seconds) * 1_000_000_000 + i128::from(nanoseconds % 1_000_000_000),
        )
        .ok()?;
        let mut result = Self::from_utc(utc)?;
        result.leap = nanoseconds >= 1_000_000_000;
        Some(result)
    }

    pub(super) fn from_utc(utc: UtcDateTime) -> Option<Self> {
        (-262_143..=262_142)
            .contains(&utc.year())
            .then_some(Self { utc, leap: false })
    }

    pub(super) fn from_system_time(value: SystemTime) -> Option<Self> {
        let nanos = match value.duration_since(SystemTime::UNIX_EPOCH) {
            Ok(duration) => i128::try_from(duration.as_nanos()).ok()?,
            Err(error) => i128::try_from(error.duration().as_nanos()).ok()?.checked_neg()?,
        };
        Self::from_utc(UtcDateTime::from_unix_timestamp_nanos(nanos).ok()?)
    }

    /// Gregorian year, including the previous raw range outside Python inputs.
    #[must_use]
    pub fn year(self) -> i32 {
        self.utc.year()
    }

    /// Whole Unix seconds; the represented leap fraction remains separate.
    #[must_use]
    pub fn timestamp(self) -> i64 {
        self.utc.unix_timestamp()
    }

    /// Original nanosecond fraction, including a represented leap second.
    #[must_use]
    pub fn nanosecond(self) -> u32 {
        self.utc.nanosecond() + u32::from(self.leap) * 1_000_000_000
    }

    pub(super) fn checked_add_seconds(self, seconds: i64) -> Option<Self> {
        if seconds == 0 {
            return Some(self);
        }
        let base = self.timestamp().checked_add(i64::from(self.leap && seconds < 0))?;
        Self::from_timestamp(base.checked_add(seconds)?, self.utc.nanosecond())
    }

    pub(super) fn civil(self) -> Option<CivilDateTime> {
        CivilDateTime::new(
            i16::try_from(self.year()).ok()?,
            i8::try_from(u8::from(self.utc.month())).ok()?,
            i8::try_from(self.utc.day()).ok()?,
            i8::try_from(self.utc.hour()).ok()?,
            i8::try_from(self.utc.minute()).ok()?,
            i8::try_from(self.utc.second()).ok()?,
            i32::try_from(self.nanosecond()).ok()?,
        )
        .ok()
    }
}
