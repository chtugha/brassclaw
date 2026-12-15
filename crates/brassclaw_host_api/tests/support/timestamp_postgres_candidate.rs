//! Private arithmetic/conversion prerequisite, reusing the qualified wire candidate.
//! No public alias, actual clock caller, PostgreSQL or downstream cutover.
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::{cmp::Ordering, fmt, str::FromStr};
use time::{Date, Month, SignedDuration, Time, UtcDateTime};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct Timestamp {
    utc: UtcDateTime,
    leap: bool,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct TimestampError;
impl fmt::Display for TimestampError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("invalid timestamp")
    }
}
impl std::error::Error for TimestampError {}

impl Ord for Timestamp {
    fn cmp(&self, other: &Self) -> Ordering {
        (self.utc.unix_timestamp(), self.leap, self.utc.nanosecond()).cmp(&(
            other.utc.unix_timestamp(),
            other.leap,
            other.utc.nanosecond(),
        ))
    }
}
impl PartialOrd for Timestamp {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

struct Input<'a>(&'a str);
impl Input<'_> {
    fn spaces(&mut self) {
        self.0 = self.0.trim_start();
    }
    fn literal(&mut self, value: &str) -> Result<(), TimestampError> {
        self.0 = self.0.strip_prefix(value).ok_or(TimestampError)?;
        Ok(())
    }
    fn number(&mut self, width: usize, whitespace: bool) -> Result<i32, TimestampError> {
        if whitespace {
            self.spaces();
        }
        let count = self
            .0
            .bytes()
            .take(width)
            .take_while(u8::is_ascii_digit)
            .count();
        if count == 0 {
            return Err(TimestampError);
        }
        let value = self
            .0
            .get(..count)
            .ok_or(TimestampError)?
            .parse()
            .map_err(|_| TimestampError)?;
        self.0 = self.0.get(count..).ok_or(TimestampError)?;
        Ok(value)
    }
}

impl FromStr for Timestamp {
    type Err = TimestampError;
    fn from_str(raw: &str) -> Result<Self, Self::Err> {
        let mut input = Input(raw);
        input.spaces();
        let sign = if input.0.starts_with('-') {
            input.literal("-")?;
            -1
        } else if input.0.starts_with('+') {
            input.literal("+")?;
            1
        } else {
            0
        };
        let year = input.number(if sign == 0 { 4 } else { usize::MAX }, false)?;
        let year = if sign < 0 {
            year.checked_neg().ok_or(TimestampError)?
        } else {
            year
        };
        if !(-262_143..=262_142).contains(&year) {
            return Err(TimestampError);
        }
        input.spaces();
        input.literal("-")?;
        let month = u8::try_from(input.number(2, true)?).map_err(|_| TimestampError)?;
        input.spaces();
        input.literal("-")?;
        let day = u8::try_from(input.number(2, true)?).map_err(|_| TimestampError)?;
        match input.0.as_bytes().first() {
            Some(b'T' | b't' | b' ') => input.0 = input.0.get(1..).ok_or(TimestampError)?,
            _ => return Err(TimestampError),
        }
        let hour = u8::try_from(input.number(2, true)?).map_err(|_| TimestampError)?;
        input.spaces();
        input.literal(":")?;
        let minute = u8::try_from(input.number(2, true)?).map_err(|_| TimestampError)?;
        input.spaces();
        input.literal(":")?;
        let second = u8::try_from(input.number(2, true)?).map_err(|_| TimestampError)?;
        if second > 60 {
            return Err(TimestampError);
        }
        let mut nanos = 0u32;
        if input.0.starts_with('.') {
            input.literal(".")?;
            let count = input.0.bytes().take_while(u8::is_ascii_digit).count();
            if count == 0 {
                return Err(TimestampError);
            }
            let significant = count.min(9);
            nanos = input
                .0
                .get(..significant)
                .ok_or(TimestampError)?
                .parse::<u32>()
                .map_err(|_| TimestampError)?
                * 10u32.pow(9 - u32::try_from(significant).map_err(|_| TimestampError)?);
            input.0 = input.0.get(count..).ok_or(TimestampError)?;
        }
        input.spaces();
        let offset = if input
            .0
            .get(..3)
            .is_some_and(|s| s.eq_ignore_ascii_case("UTC"))
        {
            input.0 = input.0.get(3..).ok_or(TimestampError)?;
            0
        } else if input.0.starts_with('Z') || input.0.starts_with('z') {
            input.0 = input.0.get(1..).ok_or(TimestampError)?;
            0
        } else {
            let negative = if input.0.starts_with('+') {
                input.literal("+")?;
                false
            } else if input.0.starts_with('-') {
                input.literal("-")?;
                true
            } else if input.0.starts_with('−') {
                input.literal("−")?;
                true
            } else {
                return Err(TimestampError);
            };
            // Offset fields are exactly two ASCII digits; their separator may
            // contain repeated colons/Unicode whitespace in the existing wire.
            let before = input.0.len();
            let h = input.number(2, false)?;
            if before - input.0.len() != 2 || h > 23 {
                return Err(TimestampError);
            }
            input.0 = input
                .0
                .trim_start_matches(|c: char| c == ':' || c.is_whitespace());
            let before = input.0.len();
            let m = input.number(2, false)?;
            if before - input.0.len() != 2 || m > 59 {
                return Err(TimestampError);
            }
            let seconds = h * 3600 + m * 60;
            if negative { -seconds } else { seconds }
        };
        if !input.0.trim().is_empty() {
            return Err(TimestampError);
        }
        let date = Date::from_calendar_date(
            year,
            Month::try_from(month).map_err(|_| TimestampError)?,
            day,
        )
        .map_err(|_| TimestampError)?;
        let clock =
            Time::from_hms_nano(hour, minute, second.min(59), nanos).map_err(|_| TimestampError)?;
        let utc = UtcDateTime::new(date, clock)
            .checked_sub(SignedDuration::seconds(i64::from(offset)))
            .ok_or(TimestampError)?;
        if !(-262_143..=262_142).contains(&utc.year()) {
            return Err(TimestampError);
        }
        Ok(Self {
            utc,
            leap: second == 60,
        })
    }
}

impl Serialize for Timestamp {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let year = self.utc.year();
        let year = if year < 0 {
            format!("{year:05}")
        } else if year < 10_000 {
            format!("{year:04}")
        } else {
            format!("+{year}")
        };
        let nanos = self.utc.nanosecond();
        let fraction = if nanos == 0 {
            String::new()
        } else if nanos.is_multiple_of(1_000_000) {
            format!(".{:03}", nanos / 1_000_000)
        } else if nanos.is_multiple_of(1_000) {
            format!(".{:06}", nanos / 1_000)
        } else {
            format!(".{nanos:09}")
        };
        serializer.serialize_str(&format!(
            "{year}-{:02}-{:02}T{:02}:{:02}:{:02}{fraction}Z",
            u8::from(self.utc.month()),
            self.utc.day(),
            self.utc.hour(),
            self.utc.minute(),
            self.utc.second() + u8::from(self.leap)
        ))
    }
}
impl<'de> Deserialize<'de> for Timestamp {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct TimestampVisitor;
        impl serde::de::Visitor<'_> for TimestampVisitor {
            type Value = Timestamp;
            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("a timestamp string")
            }
            fn visit_str<E: serde::de::Error>(self, value: &str) -> Result<Timestamp, E> {
                value.parse().map_err(E::custom)
            }
        }
        deserializer.deserialize_str(TimestampVisitor)
    }
}

impl Timestamp {
    fn from_unix_nanos(nanos: i128) -> Option<Self> {
        let utc = UtcDateTime::from_unix_timestamp_nanos(nanos).ok()?;
        (-262_143..=262_142)
            .contains(&utc.year())
            .then_some(Self { utc, leap: false })
    }

    pub(crate) fn from_system_time(value: std::time::SystemTime) -> Option<Self> {
        let nanos = match value.duration_since(std::time::UNIX_EPOCH) {
            Ok(duration) => i128::try_from(duration.as_nanos()).ok()?,
            Err(error) => i128::try_from(error.duration().as_nanos())
                .ok()?
                .checked_neg()?,
        };
        Self::from_unix_nanos(nanos)
    }

    pub(crate) fn checked_add_nanos(self, delta: i128) -> Option<Self> {
        const SECOND: i128 = 1_000_000_000;
        let mut seconds = i128::from(self.utc.unix_timestamp());
        let mut fraction = i128::from(self.utc.nanosecond()) + if self.leap { SECOND } else { 0 };
        let add_seconds = delta / SECOND;
        let add_fraction = delta % SECOND;
        if self.leap {
            if add_seconds > 0 || (add_fraction > 0 && fraction >= 2 * SECOND - add_fraction) {
                fraction -= SECOND;
            } else if add_seconds < 0 {
                fraction -= SECOND;
                seconds = seconds.checked_add(1)?;
            } else {
                fraction += add_fraction;
                let mut result = Self::from_unix_nanos(
                    seconds
                        .checked_mul(SECOND)?
                        .checked_add(fraction % SECOND)?,
                )?;
                result.leap = fraction >= SECOND;
                return Some(result);
            }
        }
        seconds = seconds.checked_add(add_seconds)?;
        fraction += add_fraction;
        Self::from_unix_nanos(seconds.checked_mul(SECOND)?.checked_add(fraction)?)
    }

    pub(crate) fn checked_sub_nanos(self, delta: i128) -> Option<Self> {
        self.checked_add_nanos(delta.checked_neg()?)
    }

    pub(crate) fn signed_nanos_since(self, other: Self) -> i128 {
        const SECOND: i128 = 1_000_000_000;
        let mut seconds =
            i128::from(self.utc.unix_timestamp()) - i128::from(other.utc.unix_timestamp());
        let left_day_second = self.utc.unix_timestamp().rem_euclid(86_400);
        let right_day_second = other.utc.unix_timestamp().rem_euclid(86_400);
        if left_day_second > right_day_second && other.leap {
            seconds += 1;
        } else if left_day_second < right_day_second && self.leap {
            seconds -= 1;
        }
        let fraction = i128::from(self.utc.nanosecond()) + if self.leap { SECOND } else { 0 };
        let other_fraction =
            i128::from(other.utc.nanosecond()) + if other.leap { SECOND } else { 0 };
        seconds * SECOND + fraction - other_fraction
    }
}

impl Timestamp {
    fn pg_micros(self) -> Option<i64> {
        // The original driver's duration is relative to J2000, truncating toward
        // zero. Its leap representation is not a UTC text-cast round trip.
        let base: Self = "2000-01-01T00:00:00Z".parse().ok()?;
        i64::try_from(self.signed_nanos_since(base) / 1_000).ok()
    }

    fn from_pg_micros(micros: i64) -> Option<Self> {
        Self::from_unix_nanos(i128::from(micros) * 1_000 + 946_684_800_000_000_000)
    }
}

impl postgres_types::ToSql for Timestamp {
    fn to_sql(
        &self,
        _: &postgres_types::Type,
        out: &mut bytes::BytesMut,
    ) -> Result<postgres_types::IsNull, Box<dyn std::error::Error + Sync + Send>> {
        let micros = self.pg_micros().ok_or(TimestampError)?;
        out.extend_from_slice(&micros.to_be_bytes());
        Ok(postgres_types::IsNull::No)
    }

    fn accepts(ty: &postgres_types::Type) -> bool {
        *ty == postgres_types::Type::TIMESTAMPTZ
    }

    postgres_types::to_sql_checked!();
}

impl<'a> postgres_types::FromSql<'a> for Timestamp {
    fn from_sql(
        _: &postgres_types::Type,
        raw: &'a [u8],
    ) -> Result<Self, Box<dyn std::error::Error + Sync + Send>> {
        let encoded: [u8; 8] = raw.try_into().map_err(|_| TimestampError)?;
        Self::from_pg_micros(i64::from_be_bytes(encoded)).ok_or_else(|| TimestampError.into())
    }

    fn accepts(ty: &postgres_types::Type) -> bool {
        *ty == postgres_types::Type::TIMESTAMPTZ
    }
}
