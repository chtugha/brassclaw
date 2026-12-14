//! Exploratory wire-only successor. Not a complete shared Timestamp migration:
//! clocks, arithmetic, PostgreSQL and downstream consumers are not qualified here.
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
