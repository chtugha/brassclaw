//! Existing RFC2822 wire grammar only; not a calendar or clock implementation.
use super::{Timestamp, TimestampParseError};
use time::{Date, Month, SignedDuration, Time, UtcDateTime};

const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];
const WEEKDAYS: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];

pub(super) fn parse(input: &str) -> Result<Timestamp, TimestampParseError> {
    let mut cursor = Cursor(input.trim_start());
    let weekday = cursor.0.get(..3).and_then(|word| {
        WEEKDAYS
            .iter()
            .position(|name| word.eq_ignore_ascii_case(name))
    });
    if weekday.is_some() {
        cursor.0 = cursor.0.get(3..).ok_or(TimestampParseError)?;
        cursor.literal(',')?;
        cursor.0 = cursor.0.trim_start();
    }
    let (day, _) = cursor.digits(1, 2)?;
    cursor.space()?;
    let month_word = cursor.0.get(..3).ok_or(TimestampParseError)?;
    let month = MONTHS
        .iter()
        .position(|name| month_word.eq_ignore_ascii_case(name))
        .ok_or(TimestampParseError)?
        + 1;
    cursor.0 = cursor.0.get(3..).ok_or(TimestampParseError)?;
    cursor.space()?;
    let (mut year, width) = cursor.digits(2, usize::MAX)?;
    if width == 2 {
        year += if year < 50 { 2000 } else { 1900 };
    } else if width == 3 {
        year += 1900;
    }
    let year = i32::try_from(year).map_err(|_| TimestampParseError)?;
    if !(0..=262_142).contains(&year) {
        return Err(TimestampParseError);
    }
    cursor.space()?;
    let (hour, _) = cursor.digits(2, 2)?;
    cursor.0 = cursor.0.trim_start();
    cursor.literal(':')?;
    cursor.0 = cursor.0.trim_start();
    let (minute, _) = cursor.digits(2, 2)?;
    let mut second = 0;
    if let Some(after_colon) = cursor.0.trim_start().strip_prefix(':') {
        cursor.0 = after_colon;
        second = cursor.digits(2, 2)?.0;
    }
    if second > 60 {
        return Err(TimestampParseError);
    }
    cursor.space()?;
    let offset = cursor.offset()?;
    cursor.comments()?;
    if !cursor.0.is_empty() {
        return Err(TimestampParseError);
    }
    let date = Date::from_calendar_date(
        year,
        Month::try_from(u8::try_from(month).map_err(|_| TimestampParseError)?)
            .map_err(|_| TimestampParseError)?,
        u8::try_from(day).map_err(|_| TimestampParseError)?,
    )
    .map_err(|_| TimestampParseError)?;
    if weekday
        .is_some_and(|expected| usize::from(date.weekday().number_days_from_monday()) != expected)
    {
        return Err(TimestampParseError);
    }
    let time = Time::from_hms(
        u8::try_from(hour).map_err(|_| TimestampParseError)?,
        u8::try_from(minute).map_err(|_| TimestampParseError)?,
        u8::try_from(second.min(59)).map_err(|_| TimestampParseError)?,
    )
    .map_err(|_| TimestampParseError)?;
    let utc = UtcDateTime::new(date, time)
        .checked_sub(SignedDuration::seconds(i64::from(offset)))
        .ok_or(TimestampParseError)?;
    Timestamp::from_timestamp(
        utc.unix_timestamp(),
        if second == 60 { 1_000_000_000 } else { 0 },
    )
    .ok_or(TimestampParseError)
}

struct Cursor<'a>(&'a str);
impl Cursor<'_> {
    fn digits(
        &mut self,
        minimum: usize,
        maximum: usize,
    ) -> Result<(i64, usize), TimestampParseError> {
        let count = self
            .0
            .bytes()
            .take(maximum)
            .take_while(u8::is_ascii_digit)
            .count();
        if count < minimum {
            return Err(TimestampParseError);
        }
        let value = self
            .0
            .get(..count)
            .ok_or(TimestampParseError)?
            .parse()
            .map_err(|_| TimestampParseError)?;
        self.0 = self.0.get(count..).ok_or(TimestampParseError)?;
        Ok((value, count))
    }

    fn literal(&mut self, value: char) -> Result<(), TimestampParseError> {
        self.0 = self.0.strip_prefix(value).ok_or(TimestampParseError)?;
        Ok(())
    }

    fn space(&mut self) -> Result<(), TimestampParseError> {
        let trimmed = self.0.trim_start();
        if trimmed.len() == self.0.len() {
            return Err(TimestampParseError);
        }
        self.0 = trimmed;
        Ok(())
    }

    fn offset(&mut self) -> Result<i32, TimestampParseError> {
        let width = self.0.bytes().take_while(u8::is_ascii_alphabetic).count();
        if width != 0 {
            let name = self.0.get(..width).ok_or(TimestampParseError)?;
            self.0 = self.0.get(width..).ok_or(TimestampParseError)?;
            let hours = match name.to_ascii_uppercase().as_str() {
                "UT" | "GMT" | "Z" => 0,
                "EDT" => -4,
                "EST" | "CDT" => -5,
                "CST" | "MDT" => -6,
                "MST" | "PDT" => -7,
                "PST" => -8,
                value
                    if value.len() == 1
                        && matches!(value.as_bytes()[0], b'A'..=b'I' | b'K'..=b'Y') =>
                {
                    0
                }
                _ => return Err(TimestampParseError),
            };
            return Ok(hours * 3600);
        }
        let sign = if let Some(after) = self.0.strip_prefix('-') {
            self.0 = after;
            -1
        } else {
            self.literal('+')?;
            1
        };
        let hour = self.digits(2, 2)?.0;
        let minute = self.digits(2, 2)?.0;
        if hour > 23 || minute > 59 {
            return Err(TimestampParseError);
        }
        i32::try_from((hour * 3600 + minute * 60) * sign).map_err(|_| TimestampParseError)
    }

    fn comments(&mut self) -> Result<(), TimestampParseError> {
        loop {
            let text = self.0.trim_start();
            if !text.starts_with('(') {
                return Ok(());
            }
            let mut depth = 0_usize;
            let mut escaped = false;
            let mut end = None;
            for (index, byte) in text.bytes().enumerate() {
                if escaped {
                    escaped = false;
                } else {
                    match byte {
                        b'\\' => escaped = true,
                        b'(' => depth = depth.checked_add(1).ok_or(TimestampParseError)?,
                        b')' => {
                            depth = depth.checked_sub(1).ok_or(TimestampParseError)?;
                            if depth == 0 {
                                end = Some(index + 1);
                                break;
                            }
                        }
                        _ => {}
                    }
                }
            }
            self.0 = text
                .get(end.ok_or(TimestampParseError)?..)
                .ok_or(TimestampParseError)?;
        }
    }
}
