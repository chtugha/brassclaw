//! Canonical UTC values and their historical wire contract.
//! Clock acquisition and failure policy belong to producers, not this module.

use serde::{Deserialize, Deserializer, Serialize, Serializer, de};
use std::{
    cmp::Ordering,
    fmt,
    hash::{Hash, Hasher},
    str::FromStr,
    time::{SystemTime, UNIX_EPOCH},
};
use time::UtcDateTime;

mod arithmetic;
mod rfc2822;
mod wire;

/// Canonical host timestamp, backed by the maintained UTC calendar.
///
/// The wire contract predates the backing library: it includes years
/// -262143..=262142 and leap seconds. The private leap marker retains that one
/// fact that `time` cannot represent, without normalizing it into the next
/// ordinary second. No clock, timezone lookup or persistence lives here.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Timestamp {
    utc: UtcDateTime,
    leap: bool,
}

/// Invalid historical timestamp input. The error deliberately retains no input.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
#[error("invalid UTC timestamp")]
pub struct TimestampParseError;

impl Timestamp {
    /// The fixed Unix origin. This value never substitutes for a failed clock.
    pub const UNIX_EPOCH: Self = Self {
        utc: UtcDateTime::UNIX_EPOCH,
        leap: false,
    };

    /// Validate ordinary Unix nanoseconds without acquiring a clock. Leap
    /// values require the explicit seconds/nanosecond-field constructor below.
    pub fn from_unix_nanos(nanos: i128) -> Option<Self> {
        let utc = UtcDateTime::from_unix_timestamp_nanos(nanos).ok()?;
        (-262_143..=262_142)
            .contains(&utc.year())
            .then_some(Self { utc, leap: false })
    }

    /// Unix seconds plus the original nanosecond field. A leap second uses
    /// 1_000_000_000..2_000_000_000 nanoseconds on the preceding second 59.
    pub fn from_timestamp(seconds: i64, nanos: u32) -> Option<Self> {
        if nanos >= 2_000_000_000 || (nanos >= 1_000_000_000 && seconds.rem_euclid(60) != 59) {
            return None;
        }
        let utc = UtcDateTime::from_unix_timestamp(seconds)
            .ok()?
            .replace_nanosecond(nanos % 1_000_000_000)
            .ok()?;
        if !(-262_143..=262_142).contains(&utc.year()) {
            return None;
        }
        Some(Self {
            utc,
            leap: nanos >= 1_000_000_000,
        })
    }

    /// Interpret validated local civil second/nanosecond fields at a fixed
    /// UTC offset. `local_seconds` encodes those civil fields against the Unix
    /// origin before applying the offset; it is not already a UTC instant.
    ///
    /// This narrow wire conversion preserves the original oversized subsecond
    /// field, including when a historical second-resolution offset moves its
    /// UTC base second away from 59. It is not elapsed-duration arithmetic and
    /// performs no timezone lookup. Both local and UTC fields must retain the
    /// supported calendar range; fixed offsets are strictly less than 24 hours.
    pub fn from_local_timestamp_fields(
        local_seconds: i64,
        nanos: u32,
        utc_offset_seconds: i32,
    ) -> Option<Self> {
        if !(-86_399..=86_399).contains(&utc_offset_seconds) {
            return None;
        }
        let local = Self::from_timestamp(local_seconds, nanos)?;
        let utc = local
            .utc
            .checked_sub(time::SignedDuration::seconds(i64::from(utc_offset_seconds)))?;
        let mut result = Self::from_unix_nanos(utc.unix_timestamp_nanos())?;
        result.leap = local.leap;
        Some(result)
    }

    /// The maintained UTC civil representation. A historical leap second is
    /// represented here by its base second and ordinary fractional nanoseconds;
    /// `timestamp_subsec_nanos` retains the separate marker. That base is 59
    /// for the ordinary field constructor, but can differ after the explicit
    /// local-offset wire conversion. This accessor never normalizes the marker.
    pub fn as_utc(self) -> UtcDateTime {
        self.utc
    }

    /// Strict RFC3339 input used by existing Tool and database readers. This is
    /// deliberately narrower than the historical relaxed Serde grammar.
    pub fn parse_rfc3339(input: &str) -> Result<Self, TimestampParseError> {
        wire::parse_rfc3339(input)
    }

    /// Historical RFC2822 wire input used by provider Retry-After headers
    /// and the time Tool. Keeps the original accepted year/zone/comment and
    /// leap-second spellings; civil validation and UTC arithmetic use `time`.
    pub fn parse_rfc2822(input: &str) -> Result<Self, TimestampParseError> {
        rfc2822::parse(input)
    }

    /// Fixed nine-digit UTC spelling used by persisted schedule identities.
    pub fn to_rfc3339_nanos(self) -> String {
        struct FixedUtc(Timestamp);
        impl fmt::Display for FixedUtc {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                wire::write_precision(f, self.0, 'T', "Z", true)
            }
        }
        FixedUtc(self).to_string()
    }

    /// Whole Unix seconds, retaining the original base second separately from
    /// an oversized subsecond field, including after local-offset conversion.
    pub fn timestamp(self) -> i64 {
        self.utc.unix_timestamp()
    }

    /// Exact historical nanosecond field, including the leap-second marker.
    pub fn timestamp_subsec_nanos(self) -> u32 {
        self.utc.nanosecond() + if self.leap { 1_000_000_000 } else { 0 }
    }

    /// Milliseconds with the historical floor convention for negative epochs.
    /// The timestamp's validated civil range makes this i64 arithmetic finite.
    pub fn timestamp_millis(self) -> i64 {
        self.timestamp() * 1_000 + i64::from(self.timestamp_subsec_nanos() / 1_000_000)
    }

    /// Microseconds with the same Unix-epoch convention. PostgreSQL's separate
    /// J2000 duration/truncation convention belongs to its persistence adapter.
    pub fn timestamp_micros(self) -> i64 {
        self.timestamp() * 1_000_000 + i64::from(self.timestamp_subsec_nanos() / 1_000)
    }

    /// Keep the explicit-offset UTC form used by existing string consumers.
    /// JSON serialization separately retains its historical `Z` spelling.
    pub fn to_rfc3339(self) -> String {
        struct ExplicitUtc(Timestamp);
        impl fmt::Display for ExplicitUtc {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                wire::write(f, self.0, 'T', "+00:00")
            }
        }
        ExplicitUtc(self).to_string()
    }

    /// Checked arithmetic retains the original single-leap interpretation.
    pub fn checked_add(self, duration: time::SignedDuration) -> Option<Self> {
        self.checked_add_nanos(duration.whole_nanoseconds())
    }

    pub fn checked_sub(self, duration: time::SignedDuration) -> Option<Self> {
        self.checked_sub_nanos(duration.whole_nanoseconds())
    }

    pub fn signed_duration_since(self, other: Self) -> time::SignedDuration {
        // Both operands have the validated historical civil range: their
        // difference is far inside SignedDuration's i64-second range.
        time::SignedDuration::nanoseconds_i128(self.signed_nanos_since(other))
    }
}

impl Ord for Timestamp {
    fn cmp(&self, other: &Self) -> Ordering {
        // Comparing UtcDateTime first would incorrectly order an ordinary .9
        // after a leap .1. All ordinary fractions precede the same leap second.
        (self.timestamp(), self.timestamp_subsec_nanos())
            .cmp(&(other.timestamp(), other.timestamp_subsec_nanos()))
    }
}
impl PartialOrd for Timestamp {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
impl Hash for Timestamp {
    fn hash<H: Hasher>(&self, state: &mut H) {
        (self.timestamp(), self.timestamp_subsec_nanos()).hash(state);
    }
}
impl fmt::Debug for Timestamp {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        wire::write(f, *self, 'T', "Z")
    }
}
impl fmt::Display for Timestamp {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        wire::write(f, *self, ' ', " UTC")
    }
}
impl FromStr for Timestamp {
    type Err = TimestampParseError;
    fn from_str(input: &str) -> Result<Self, Self::Err> {
        wire::parse(input)
    }
}
impl Serialize for Timestamp {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        struct Wire(Timestamp);
        impl fmt::Display for Wire {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                wire::write(f, self.0, 'T', "Z")
            }
        }
        serializer.collect_str(&Wire(*self))
    }
}
impl<'de> Deserialize<'de> for Timestamp {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Visitor;
        impl de::Visitor<'_> for Visitor {
            type Value = Timestamp;
            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("a UTC timestamp string")
            }
            fn visit_str<E: de::Error>(self, input: &str) -> Result<Timestamp, E> {
                input.parse().map_err(E::custom)
            }
        }
        deserializer.deserialize_str(Visitor)
    }
}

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
        for (elapsed, positive, negative) in [
            (Duration::ZERO, (0, 0), (0, 0)),
            (Duration::from_nanos(1), (0, 1), (-1, 999_999_999)),
            (Duration::from_nanos(999_999_999), (0, 999_999_999), (-1, 1)),
            (Duration::from_secs(1), (1, 0), (-1, 0)),
            (
                Duration::new(1, 123_456_789),
                (1, 123_456_789),
                (-2, 876_543_211),
            ),
            (
                Duration::new(1_800_000_000, 987_654_321),
                (1_800_000_000, 987_654_321),
                (-1_800_000_001, 12_345_679),
            ),
        ] {
            for (value, expected) in [
                (UNIX_EPOCH + elapsed, positive),
                (UNIX_EPOCH - elapsed, negative),
            ] {
                let timestamp = checked_timestamp_from_system_time(value).unwrap();
                assert_eq!(
                    (timestamp.timestamp(), timestamp.timestamp_subsec_nanos()),
                    expected
                );
            }
        }
    }

    #[test]
    fn checked_wall_clock_refuses_values_outside_the_timestamp_range() {
        let min: Timestamp = "-262143-01-01T00:00:00Z".parse().unwrap();
        let max: Timestamp = "+262142-12-31T23:59:59Z".parse().unwrap();
        for seconds in [min.timestamp() - 1, max.timestamp() + 1] {
            let offset = Duration::from_secs(seconds.unsigned_abs());
            let value = if seconds < 0 {
                UNIX_EPOCH.checked_sub(offset)
            } else {
                UNIX_EPOCH.checked_add(offset)
            };
            if let Some(value) = value {
                assert_eq!(checked_timestamp_from_system_time(value), None);
            }
        }
    }
}
