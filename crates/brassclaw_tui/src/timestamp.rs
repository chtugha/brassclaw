//! Optional presentation dates only. Monotonic UI lifetimes use `Instant`.
use brassclaw_host_api::{Timestamp, checked_timestamp_from_system_time};

pub(crate) fn observe() -> Option<Timestamp> {
    checked_timestamp_from_system_time(std::time::SystemTime::now())
}

pub(crate) fn label(value: Option<Timestamp>, pattern: &str) -> String {
    value
        .and_then(|value| {
            let description = time::format_description::parse_strftime_borrowed(pattern).ok()?;
            value.as_utc().format(&description).ok()
        })
        .unwrap_or_default()
}

pub(crate) fn elapsed_millis(start: Option<Timestamp>) -> Option<u64> {
    let elapsed = observe()?
        .signed_duration_since(start?)
        .whole_milliseconds();
    u64::try_from(elapsed.unsigned_abs()).ok()
}

pub(crate) fn elapsed_seconds(now: Option<Timestamp>, start: Option<Timestamp>) -> Option<u64> {
    u64::try_from(now?.signed_duration_since(start?).whole_seconds().max(0)).ok()
}

/// Retained minute-only UI grammar. Numeric widths and whitespace belong to
/// this wire adapter; calendar validation belongs entirely to `time`.
pub(crate) fn parse_legacy_minute(raw: &str) -> Option<Timestamp> {
    let mut cursor = Cursor(raw.trim_start());
    let sign = match cursor.0.as_bytes().first() {
        Some(b'-') => {
            cursor.0 = &cursor.0[1..];
            -1_i64
        }
        Some(b'+') => {
            cursor.0 = &cursor.0[1..];
            1_i64
        }
        _ => 0,
    };
    let year = cursor.digits(if sign == 0 { 4 } else { usize::MAX })?;
    let year = i32::try_from(if sign < 0 { year.checked_neg()? } else { year }).ok()?;
    cursor.literal('-')?;
    let month = u8::try_from(cursor.number(2)?).ok()?;
    cursor.literal('-')?;
    let day = u8::try_from(cursor.number(2)?).ok()?;
    let hour = u8::try_from(cursor.number(2)?).ok()?;
    cursor.literal(':')?;
    let minute = u8::try_from(cursor.number(2)?).ok()?;
    if !cursor.0.is_empty() {
        return None;
    }
    let date =
        time::Date::from_calendar_date(year, time::Month::try_from(month).ok()?, day).ok()?;
    let clock = time::Time::from_hms(hour, minute, 0).ok()?;
    Timestamp::from_unix_nanos(time::UtcDateTime::new(date, clock).unix_timestamp_nanos())
}

struct Cursor<'a>(&'a str);
impl Cursor<'_> {
    fn literal(&mut self, value: char) -> Option<()> {
        self.0 = self.0.strip_prefix(value)?;
        Some(())
    }
    fn number(&mut self, width: usize) -> Option<i64> {
        self.0 = self.0.trim_start();
        self.digits(width)
    }
    fn digits(&mut self, width: usize) -> Option<i64> {
        let length = self
            .0
            .bytes()
            .take(width)
            .take_while(u8::is_ascii_digit)
            .count();
        if length == 0 {
            return None;
        }
        let value = self.0[..length].parse().ok()?;
        self.0 = &self.0[length..];
        Some(value)
    }
}
