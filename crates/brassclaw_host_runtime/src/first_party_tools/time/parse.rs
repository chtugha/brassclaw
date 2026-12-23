//! Only the existing primitive's four naive text layouts and date-only input.
//! Maintained `time` validates civil fields; TZ-rs resolves the same unique
//! named-zone result. This is separate from the canonical strict RFC3339 reader.
use brassclaw_common::ValidTimezone;
use brassclaw_host_api::Timestamp;
use time::{Date, Month, Time, UtcDateTime};

use super::input_error;
use crate::FirstPartyCapabilityError;

pub(super) fn naive(input: &str) -> Option<Timestamp> {
    for (separator, seconds) in [(' ', true), ('T', true), (' ', false), ('T', false)] {
        if let Some(value) = layout(input, Some((separator, seconds))) {
            return Some(value);
        }
    }
    layout(input, None)
}

fn layout(input: &str, clock: Option<(char, bool)>) -> Option<Timestamp> {
    let mut cursor = Cursor(input);
    cursor.0 = cursor.0.trim_start();
    let negative = cursor.0.starts_with('-');
    let signed = negative || cursor.0.starts_with('+');
    if signed {
        cursor.0 = &cursor.0[1..];
    }
    let year = cursor.number(if signed { usize::MAX } else { 4 })?;
    let year = i32::try_from(if negative { -year } else { year }).ok()?;
    cursor.literal('-')?;
    let month = u8::try_from(cursor.component()?).ok()?;
    cursor.literal('-')?;
    let day = u8::try_from(cursor.component()?).ok()?;
    let date = Date::from_calendar_date(year, Month::try_from(month).ok()?, day).ok()?;
    let (hour, minute, second, nanos) = if let Some((separator, seconds)) = clock {
        if separator == ' ' {
            cursor.0 = cursor.0.trim_start();
        } else {
            cursor.literal(separator)?;
        }
        let hour = u8::try_from(cursor.component()?).ok()?;
        cursor.literal(':')?;
        let minute = u8::try_from(cursor.component()?).ok()?;
        let mut second = 0;
        let mut nanos = 0;
        if seconds {
            cursor.literal(':')?;
            second = u8::try_from(cursor.component()?).ok()?;
            if let Some(fraction) = cursor.0.strip_prefix('.') {
                cursor.0 = fraction;
                let before = cursor.0.len();
                nanos = u32::try_from(cursor.number(9)?).ok()?;
                let digits = u32::try_from(before - cursor.0.len()).ok()?;
                nanos *= 10_u32.pow(9 - digits);
                cursor.0 = cursor.0.trim_start_matches(|c: char| c.is_ascii_digit());
            }
        }
        (hour, minute, second, nanos)
    } else {
        (0, 0, 0, 0)
    };
    if !cursor.0.is_empty() || second > 60 {
        return None;
    }
    let time = Time::from_hms_nano(hour, minute, second.min(59), nanos).ok()?;
    Timestamp::from_timestamp(
        UtcDateTime::new(date, time).unix_timestamp(),
        nanos + if second == 60 { 1_000_000_000 } else { 0 },
    )
}

struct Cursor<'a>(&'a str);
impl Cursor<'_> {
    fn number(&mut self, width: usize) -> Option<i64> {
        let mut value = 0_i64;
        let mut length = 0;
        for byte in self.0.bytes().take(width).take_while(u8::is_ascii_digit) {
            value = value.checked_mul(10)?.checked_add(i64::from(byte - b'0'))?;
            length += 1;
        }
        if length == 0 {
            return None;
        }
        self.0 = &self.0[length..];
        Some(value)
    }
    fn component(&mut self) -> Option<i64> {
        self.0 = self.0.trim_start();
        self.number(2)
    }
    fn literal(&mut self, literal: char) -> Option<()> {
        self.0 = self.0.strip_prefix(literal)?;
        Some(())
    }
}

pub(super) fn local_to_utc(
    naive: Timestamp,
    timezone: ValidTimezone,
) -> Result<Timestamp, FirstPartyCapabilityError> {
    let fields = naive.as_utc();
    let found = tz::DateTime::find(
        fields.year(),
        fields.month().into(),
        fields.day(),
        fields.hour(),
        fields.minute(),
        fields.second(),
        fields.nanosecond(),
        timezone.tz(),
    )
    .map_err(|_| input_error())?;
    // Exactly one Normal result; folds/gaps remain errors, without guessing.
    let local = found.unique().ok_or_else(input_error)?;
    Timestamp::from_local_timestamp_fields(
        naive.timestamp(),
        naive.timestamp_subsec_nanos(),
        local.local_time_type().ut_offset(),
    )
    .ok_or_else(input_error)
}
