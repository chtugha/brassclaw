//! Only the existing host timestamp text grammar. Civil validation and UTC
//! arithmetic belong to `time`, not a replacement calendar implementation.

use super::{Timestamp, TimestampParseError};
use std::fmt;
use time::{Date, Month, SignedDuration, Time, UtcDateTime};

pub(super) fn write(
    f: &mut fmt::Formatter<'_>,
    timestamp: Timestamp,
    separator: char,
    suffix: &str,
) -> fmt::Result {
    write_precision(f, timestamp, separator, suffix, false)
}

pub(super) fn write_precision(
    f: &mut fmt::Formatter<'_>,
    timestamp: Timestamp,
    separator: char,
    suffix: &str,
    fixed_nanos: bool,
) -> fmt::Result {
    let utc = timestamp.utc;
    let year = utc.year();
    if year < 0 {
        write!(f, "{year:05}")?;
    } else if year < 10_000 {
        write!(f, "{year:04}")?;
    } else {
        write!(f, "+{year}")?;
    }
    write!(
        f,
        "-{:02}-{:02}{separator}{:02}:{:02}:{:02}",
        u8::from(utc.month()),
        utc.day(),
        utc.hour(),
        utc.minute(),
        utc.second() + u8::from(timestamp.leap),
    )?;
    let nanos = utc.nanosecond();
    if fixed_nanos {
        write!(f, ".{nanos:09}")?;
    } else if nanos != 0 {
        if nanos.is_multiple_of(1_000_000) {
            write!(f, ".{:03}", nanos / 1_000_000)?;
        } else if nanos.is_multiple_of(1_000) {
            write!(f, ".{:06}", nanos / 1_000)?;
        } else {
            write!(f, ".{nanos:09}")?;
        }
    }
    f.write_str(suffix)
}

pub(super) fn parse(input: &str) -> Result<Timestamp, TimestampParseError> {
    let mut cursor = Cursor(input.trim_start());
    let negative = cursor.0.starts_with('-');
    let signed = negative || cursor.0.starts_with('+');
    if signed {
        cursor.0 = &cursor.0[1..];
    }
    let year = cursor.number(if signed { usize::MAX } else { 4 })?;
    let year =
        i32::try_from(if negative { -year } else { year }).map_err(|_| TimestampParseError)?;
    // Both the local civil value and its normalized UTC value must remain in
    // the historical range. An offset cannot rescue an invalid local year.
    if !(-262_143..=262_142).contains(&year) {
        return Err(TimestampParseError);
    }
    cursor.literal_after_space('-')?;
    let month = cursor.component()?;
    cursor.literal_after_space('-')?;
    let day = cursor.component()?;
    cursor.0 = cursor
        .0
        .strip_prefix(['T', 't', ' '])
        .ok_or(TimestampParseError)?;
    let hour = cursor.component()?;
    cursor.literal_after_space(':')?;
    let minute = cursor.component()?;
    cursor.literal_after_space(':')?;
    let second = cursor.component()?;
    if second > 60 {
        return Err(TimestampParseError);
    }
    let mut nanos = 0;
    if let Some(fraction) = cursor.0.strip_prefix('.') {
        cursor.0 = fraction;
        let before = cursor.0.len();
        nanos = u32::try_from(cursor.number(9)?).map_err(|_| TimestampParseError)?;
        let digits = before - cursor.0.len();
        // At least one and at most nine digits were consumed above. More
        // digits are historically truncated, never rounded into a new second.
        nanos *= 10_u32.pow(9 - u32::try_from(digits).map_err(|_| TimestampParseError)?);
        cursor.0 = cursor.0.trim_start_matches(|c: char| c.is_ascii_digit());
    }
    cursor.0 = cursor.0.trim_start();
    let offset = cursor.offset()?;
    if !cursor.0.trim_start().is_empty() {
        return Err(TimestampParseError);
    }
    let date = Date::from_calendar_date(
        year,
        Month::try_from(month).map_err(|_| TimestampParseError)?,
        day,
    )
    .map_err(|_| TimestampParseError)?;
    let time = Time::from_hms_nano(hour, minute, second.min(59), nanos)
        .map_err(|_| TimestampParseError)?;
    let utc = UtcDateTime::new(date, time)
        .checked_sub(SignedDuration::seconds(i64::from(offset)))
        .ok_or(TimestampParseError)?;
    Timestamp::from_timestamp(
        utc.unix_timestamp(),
        nanos + if second == 60 { 1_000_000_000 } else { 0 },
    )
    .ok_or(TimestampParseError)
}

struct Cursor<'a>(&'a str);
impl Cursor<'_> {
    fn number(&mut self, width: usize) -> Result<i64, TimestampParseError> {
        let mut length = 0;
        let mut value = 0_i64;
        for byte in self.0.bytes().take(width).take_while(u8::is_ascii_digit) {
            value = value
                .checked_mul(10)
                .and_then(|value| value.checked_add(i64::from(byte - b'0')))
                .ok_or(TimestampParseError)?;
            length += 1;
        }
        if length == 0 {
            return Err(TimestampParseError);
        }
        self.0 = &self.0[length..];
        Ok(value)
    }

    fn component(&mut self) -> Result<u8, TimestampParseError> {
        self.0 = self.0.trim_start();
        u8::try_from(self.number(2)?).map_err(|_| TimestampParseError)
    }

    fn literal_after_space(&mut self, literal: char) -> Result<(), TimestampParseError> {
        self.0 = self
            .0
            .trim_start()
            .strip_prefix(literal)
            .ok_or(TimestampParseError)?;
        Ok(())
    }

    fn offset(&mut self) -> Result<i32, TimestampParseError> {
        if self
            .0
            .get(..3)
            .is_some_and(|s| s.eq_ignore_ascii_case("UTC"))
        {
            self.0 = &self.0[3..];
            return Ok(0);
        }
        if let Some(rest) = self.0.strip_prefix(['Z', 'z']) {
            self.0 = rest;
            return Ok(0);
        }
        let negative = self.0.starts_with(['-', '−']);
        self.0 = self
            .0
            .strip_prefix(['+', '-', '−'])
            .ok_or(TimestampParseError)?;
        let hour = self.offset_pair()?;
        self.0 = self
            .0
            .trim_start_matches(|c: char| c == ':' || c.is_whitespace());
        let minute = self.offset_pair()?;
        if hour >= 24 || minute >= 60 {
            return Err(TimestampParseError);
        }
        let offset = i32::from(hour) * 3600 + i32::from(minute) * 60;
        Ok(if negative { -offset } else { offset })
    }

    fn offset_pair(&mut self) -> Result<u8, TimestampParseError> {
        let pair = self.0.as_bytes().get(..2).ok_or(TimestampParseError)?;
        if !pair.iter().all(u8::is_ascii_digit) {
            return Err(TimestampParseError);
        }
        let value = (pair[0] - b'0') * 10 + pair[1] - b'0';
        self.0 = &self.0[2..];
        Ok(value)
    }
}

// Only lexical compatibility lives here; the maintained calendar used by
// `parse` still owns validation, offsets and supported civil instants.
pub(super) fn parse_rfc3339(input: &str) -> Result<Timestamp, TimestampParseError> {
    let bytes = input.as_bytes();
    let fixed = bytes.get(..19).ok_or(TimestampParseError)?;
    for (index, byte) in fixed.iter().enumerate() {
        let valid = match index {
            4 | 7 => *byte == b'-',
            10 => matches!(byte, b'T' | b't' | b' '),
            13 | 16 => *byte == b':',
            _ => byte.is_ascii_digit(),
        };
        if !valid {
            return Err(TimestampParseError);
        }
    }
    let mut tail = &input[19..];
    if let Some(fraction) = tail.strip_prefix('.') {
        let digits = fraction.bytes().take_while(u8::is_ascii_digit).count();
        if digits == 0 {
            return Err(TimestampParseError);
        }
        tail = &fraction[digits..];
    }
    if tail != "Z" && tail != "z" {
        let offset = tail
            .strip_prefix(['+', '-', '−'])
            .ok_or(TimestampParseError)?;
        let bytes = offset.as_bytes();
        if bytes.len() != 5
            || bytes[2] != b':'
            || !bytes[..2].iter().chain(&bytes[3..]).all(u8::is_ascii_digit)
        {
            return Err(TimestampParseError);
        }
    }
    parse(input)
}
