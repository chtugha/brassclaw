//! Private Python format reader. This preserves the retained textual grammar,
//! duplicate-field constraints and completion rules; `time` owns civil dates,
//! ordinals, weeks, clock validation and timestamp arithmetic.
use super::calendar_fields::CalendarFields;
use ::time::{Date, Month, SignedDuration, Time, UtcDateTime, Weekday};

#[derive(Clone, Default)]
pub(crate) struct PythonFields {
    year: Option<i32>,
    century: Option<i32>,
    short_year: Option<i32>,
    iso_year: Option<i32>,
    short_iso_year: Option<i32>,
    quarter: Option<u8>,
    month: Option<u8>,
    day: Option<u8>,
    ordinal: Option<u16>,
    sunday_week: Option<u8>,
    monday_week: Option<u8>,
    iso_week: Option<u8>,
    weekday: Option<Weekday>,
    half_day: Option<u8>,
    hour: Option<u8>,
    minute: Option<u8>,
    second: Option<u8>,
    nano: Option<u32>,
    epoch: Option<i64>,
    offset: Option<i32>,
}
fn same<T: Copy + Eq>(field: &mut Option<T>, value: T) -> Option<()> {
    if field.is_some_and(|old| old != value) {
        return None;
    }
    *field = Some(value);
    Some(())
}
fn agrees<T: Copy + Eq>(field: Option<T>, value: T) -> bool {
    field.is_none_or(|old| old == value)
}
#[derive(Clone, Copy)]
enum ParsedYear {
    Missing,
    Value(i32),
}
fn year(full: Option<i32>, century: Option<i32>, short: Option<i32>) -> Option<ParsedYear> {
    match (full, century, short) {
        (full, None, None) => Some(full.map_or(ParsedYear::Missing, ParsedYear::Value)),
        (Some(y), c, s) if y >= 0 && agrees(c, y / 100) && agrees(s, y % 100) => Some(ParsedYear::Value(y)),
        (None, Some(c), Some(s)) => Some(ParsedYear::Value(c.checked_mul(100)?.checked_add(s)?)),
        (None, None, Some(s)) => Some(ParsedYear::Value(s + if s < 70 { 2000 } else { 1900 })),
        _ => None,
    }
}
fn weekday(n: u8) -> Option<Weekday> {
    match n {
        0 => Some(Weekday::Monday),
        1 => Some(Weekday::Tuesday),
        2 => Some(Weekday::Wednesday),
        3 => Some(Weekday::Thursday),
        4 => Some(Weekday::Friday),
        5 => Some(Weekday::Saturday),
        6 => Some(Weekday::Sunday),
        _ => None,
    }
}
fn week_date(y: i32, w: u8, day: Weekday, sunday: bool) -> Option<Date> {
    let first = Date::from_ordinal_date(y, 1).ok()?;
    let relative = |d: Weekday| {
        if sunday {
            d.number_days_from_sunday()
        } else {
            d.number_days_from_monday()
        }
    };
    let offset = (7 - i64::from(relative(first.weekday()))) % 7 + (i64::from(w) - 1) * 7 + i64::from(relative(day));
    let date = first.checked_add(SignedDuration::days(offset))?;
    (date.year() == y).then_some(date)
}
impl PythonFields {
    pub(crate) fn date(&self) -> Option<Date> {
        let y = year(self.year, self.century, self.short_year)?;
        let iy = year(self.iso_year, None, self.short_iso_year)?;
        let date = if let (ParsedYear::Value(y), Some(m), Some(d)) = (y, self.month, self.day) {
            Date::from_calendar_date(y, Month::try_from(m).ok()?, d).ok()?
        } else if let (ParsedYear::Value(y), Some(n)) = (y, self.ordinal) {
            Date::from_ordinal_date(y, n).ok()?
        } else if let (ParsedYear::Value(y), Some(w), Some(d)) = (y, self.sunday_week, self.weekday) {
            week_date(y, w, d, true)?
        } else if let (ParsedYear::Value(y), Some(w), Some(d)) = (y, self.monday_week, self.weekday) {
            week_date(y, w, d, false)?
        } else if let (ParsedYear::Value(y), Some(w), Some(d)) = (iy, self.iso_week, self.weekday) {
            Date::from_iso_week_date(y, w, d).ok()?
        } else {
            return None;
        };
        let (iso_year, iso_week, day) = date.to_iso_week_date();
        if !(-262_143..=262_142).contains(&date.year())
            || !agrees(self.year, date.year())
            || !agrees(self.iso_year, iso_year)
            || self.century.is_some_and(|c| date.year() < 0 || date.year() / 100 != c)
            || self
                .short_year
                .is_some_and(|s| date.year() < 0 || date.year() % 100 != s)
            || !agrees(self.month, u8::from(date.month()))
            || !agrees(self.day, date.day())
            || !agrees(self.ordinal, date.ordinal())
            || !agrees(self.iso_week, iso_week)
            || !agrees(self.weekday, day)
            || !agrees(self.sunday_week, date.sunday_based_week())
            || !agrees(self.monday_week, date.monday_based_week())
            || !agrees(self.quarter, (u8::from(date.month()) - 1) / 3 + 1)
        {
            return None;
        }
        // A short ISO year implies a nonnegative full ISO year, even when a
        // civil date (rather than an ISO date) supplied the completed value.
        if self.short_iso_year.is_some_and(|s| iso_year < 0 || iso_year % 100 != s) {
            return None;
        }
        Some(date)
    }
    fn clock(&self, date: Date) -> Option<CalendarFields> {
        let hour = self.half_day?.checked_mul(12)?.checked_add(self.hour?)?;
        let second = self.second.unwrap_or(0);
        if self.nano.is_some() && self.second.is_none() {
            return None;
        }
        let clock = Time::from_hms_nano(hour, self.minute?, second.min(59), self.nano.unwrap_or(0)).ok()?;
        let fields = UtcDateTime::new(date, clock);
        CalendarFields::from_timestamp(
            fields.unix_timestamp(),
            fields.nanosecond() + if second == 60 { 1_000_000_000 } else { 0 },
        )
    }
    fn exact_datetime(&self) -> Option<CalendarFields> {
        let date = self.date();
        if let Some(value) = date.and_then(|d| self.clock(d)) {
            let stamp = value.fields.unix_timestamp();
            if self
                .epoch
                .is_none_or(|n| n == stamp || (self.second == Some(60) && n == stamp + 1))
            {
                return Some(value);
            }
        } else if let Some(stamp) = self.epoch {
            // Populate missing fields from the explicit timestamp, then verify
            // all original fields instead of overwriting contradictory values.
            let mut fields = UtcDateTime::from_unix_timestamp(stamp).ok()?;
            if self.second == Some(60) {
                match fields.second() {
                    59 => {}
                    0 => fields = fields.checked_sub(SignedDuration::seconds(1))?,
                    _ => return None,
                }
            }
            let mut completed = self.clone();
            same(&mut completed.year, fields.year())?;
            same(&mut completed.ordinal, fields.ordinal())?;
            same(&mut completed.half_day, fields.hour() / 12)?;
            same(&mut completed.hour, fields.hour() % 12)?;
            same(&mut completed.minute, fields.minute())?;
            if completed.second != Some(60) {
                same(&mut completed.second, fields.second())?;
            }
            if let Some(value) = completed.date().and_then(|d| completed.clock(d)) {
                return Some(value);
            }
        }
        None
    }
    pub(crate) fn finish(&self) -> Option<CalendarFields> {
        // The retained reader accepts a valid date at midnight when a complete
        // clock cannot be formed (including incomplete but valid time fields).
        self.exact_datetime()
            .or_else(|| CalendarFields::from_fields(UtcDateTime::new(self.date()?, Time::MIDNIGHT)))
    }
    fn numeric(&mut self, code: char, value: i64) -> Option<()> {
        let bounded = |low, high| (low..=high).contains(&value).then_some(value);
        match code {
            'Y' => same(&mut self.year, i32::try_from(value).ok()?),
            'G' => same(&mut self.iso_year, i32::try_from(value).ok()?),
            'C' => same(&mut self.century, i32::try_from(bounded(0, i64::from(i32::MAX))?).ok()?),
            'y' => same(&mut self.short_year, i32::try_from(bounded(0, 99)?).ok()?),
            'g' => same(&mut self.short_iso_year, i32::try_from(bounded(0, 99)?).ok()?),
            'q' => same(&mut self.quarter, u8::try_from(bounded(1, 4)?).ok()?),
            'm' => same(&mut self.month, u8::try_from(bounded(1, 12)?).ok()?),
            'd' | 'e' => same(&mut self.day, u8::try_from(bounded(1, 31)?).ok()?),
            'j' => same(&mut self.ordinal, u16::try_from(bounded(1, 366)?).ok()?),
            'U' => same(&mut self.sunday_week, u8::try_from(bounded(0, 53)?).ok()?),
            'W' => same(&mut self.monday_week, u8::try_from(bounded(0, 53)?).ok()?),
            'V' => same(&mut self.iso_week, u8::try_from(bounded(1, 53)?).ok()?),
            'w' => same(
                &mut self.weekday,
                weekday(u8::try_from((bounded(0, 6)? + 6) % 7).ok()?)?,
            ),
            'u' => same(&mut self.weekday, weekday(u8::try_from(bounded(1, 7)? - 1).ok()?)?),
            'H' | 'k' => {
                let h = u8::try_from(bounded(0, 23)?).ok()?;
                same(&mut self.half_day, h / 12)?;
                same(&mut self.hour, h % 12)
            }
            'I' | 'l' => same(&mut self.hour, u8::try_from(bounded(1, 12)? % 12).ok()?),
            'M' => same(&mut self.minute, u8::try_from(bounded(0, 59)?).ok()?),
            'S' => same(&mut self.second, u8::try_from(bounded(0, 60)?).ok()?),
            'f' => same(&mut self.nano, u32::try_from(bounded(0, 999_999_999)?).ok()?),
            's' => same(&mut self.epoch, value),
            _ => None,
        }
    }
    /// Consumes exactly the format's prefix, leaving the suffix for the
    /// existing Python `%z` owner and its established error ordering.
    pub(crate) fn consume<'a>(&mut self, mut input: &'a str, pattern: &str) -> Option<&'a str> {
        let mut chars = pattern.chars();
        while let Some(c) = chars.next() {
            if c.is_whitespace() {
                input = input.trim_start();
                continue;
            }
            if c != '%' {
                input = input.strip_prefix(c)?;
                continue;
            }
            let mut code = chars.next()?;
            let padding = matches!(code, '-' | '_' | '0');
            if padding {
                code = chars.next()?;
            }
            let alternate = code == '#';
            if alternate {
                code = chars.next()?;
                if code != 'z' {
                    return None;
                }
            }
            let width = match code {
                'Y' | 'G' => 4,
                'C' | 'y' | 'g' | 'm' | 'd' | 'e' | 'H' | 'k' | 'I' | 'l' | 'M' | 'S' | 'U' | 'W' | 'V' => 2,
                'j' => 3,
                'q' | 'w' | 'u' => 1,
                'f' => 9,
                's' => usize::MAX,
                _ => 0,
            };
            if width != 0 {
                let (rest, n) = number(input.trim_start(), width, matches!(code, 'Y' | 'G'))?;
                self.numeric(code, n)?;
                input = rest;
                continue;
            }
            if padding {
                return None;
            }
            let expanded = match code {
                'D' | 'x' => Some("%m/%d/%y"),
                'F' => Some("%Y-%m-%d"),
                'v' => Some("%e-%b-%Y"),
                'R' => Some("%H:%M"),
                'T' | 'X' => Some("%H:%M:%S"),
                'r' => Some("%I:%M:%S %p"),
                'c' => Some("%a %b %e %T %Y"),
                _ => None,
            };
            if let Some(expanded) = expanded {
                input = self.consume(input, expanded)?;
                continue;
            }
            match code {
                '%' => input = input.strip_prefix('%')?,
                't' | 'n' => input = input.trim_start(),
                'a' | 'A' => {
                    let (rest, n) = name(input, &WEEKDAYS, code == 'A')?;
                    same(&mut self.weekday, weekday(n)?)?;
                    input = rest;
                }
                'b' | 'B' | 'h' => {
                    let (rest, n) = name(input, &MONTHS, code == 'B')?;
                    same(&mut self.month, n + 1)?;
                    input = rest;
                }
                'P' | 'p' => {
                    let s = input.get(..2)?;
                    let half = if s.eq_ignore_ascii_case("am") {
                        0
                    } else if s.eq_ignore_ascii_case("pm") {
                        1
                    } else {
                        return None;
                    };
                    same(&mut self.half_day, half)?;
                    input = &input[2..];
                }
                'Z' => input = input.trim_start_matches(|c: char| !c.is_whitespace()),
                '.' => {
                    let next = chars.next()?;
                    let digits = if next == 'f' {
                        None
                    } else if matches!(next, '3' | '6' | '9') && chars.next()? == 'f' {
                        Some(usize::try_from(next.to_digit(10)?).ok()?)
                    } else {
                        return None;
                    };
                    if let Some(rest) = input.strip_prefix('.') {
                        let (rest, n) = fraction(rest, digits)?;
                        same(&mut self.nano, n)?;
                        input = rest;
                    }
                }
                '3' | '6' | '9' => {
                    if chars.next()? != 'f' {
                        return None;
                    }
                    let (rest, n) = fraction(input, Some(usize::try_from(code.to_digit(10)?).ok()?))?;
                    same(&mut self.nano, n)?;
                    input = rest;
                }
                'z' => {
                    let (rest, offset) = offset(input.trim_start(), alternate, alternate)?;
                    same(&mut self.offset, offset)?;
                    input = rest;
                }
                '+' => {
                    input = self.consume(input, "%Y -%m -%d")?;
                    let separator = input.chars().next()?;
                    if !matches!(separator, 't' | 'T' | ' ') {
                        return None;
                    }
                    input = self.consume(&input[1..], "%H :%M :%S%.f ")?;
                    let (rest, offset) = if input.get(..3).is_some_and(|s| s.eq_ignore_ascii_case("UTC")) {
                        (&input[3..], 0)
                    } else {
                        offset(input, true, false)?
                    };
                    same(&mut self.offset, offset)?;
                    input = rest;
                }
                _ => return None,
            }
        }
        Some(input)
    }
}
fn number(input: &str, width: usize, signed_year: bool) -> Option<(&str, i64)> {
    let (sign, digits) = if signed_year && input.starts_with(['+', '-']) {
        (if input.starts_with('-') { -1_i64 } else { 1 }, &input[1..])
    } else {
        (1, input)
    };
    let limit = if digits.len() == input.len() { width } else { usize::MAX };
    let count = digits.bytes().take(limit).take_while(u8::is_ascii_digit).count();
    if count == 0 {
        return None;
    }
    let n: i64 = digits[..count].parse().ok()?;
    Some((&digits[count..], n.checked_mul(sign)?))
}
fn fraction(input: &str, digits: Option<usize>) -> Option<(&str, u32)> {
    let count = input
        .bytes()
        .take(digits.unwrap_or(usize::MAX))
        .take_while(u8::is_ascii_digit)
        .count();
    if count == 0 || digits.is_some_and(|n| n != count) {
        return None;
    }
    let used = count.min(9);
    let n = input[..used]
        .parse::<u32>()
        .ok()?
        .checked_mul(10_u32.pow(u32::try_from(9 - used).ok()?))?;
    Some((&input[count..], n))
}
const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];
const WEEKDAYS: [&str; 7] = [
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
    "Sunday",
];
fn name<'a>(input: &'a str, names: &[&str], long: bool) -> Option<(&'a str, u8)> {
    for (n, name) in names.iter().enumerate() {
        if input.get(..3).is_some_and(|s| s.eq_ignore_ascii_case(&name[..3])) {
            let used = if long && input.get(..name.len()).is_some_and(|s| s.eq_ignore_ascii_case(name)) {
                name.len()
            } else {
                3
            };
            return Some((&input[used..], u8::try_from(n).ok()?));
        }
    }
    None
}
fn offset(input: &str, zulu: bool, missing_minutes: bool) -> Option<(&str, i32)> {
    if zulu && input.starts_with(['z', 'Z']) {
        return Some((&input[1..], 0));
    }
    let (sign, rest) = if let Some(rest) = input.strip_prefix('+') {
        (1, rest)
    } else {
        let rest = input.strip_prefix('-').or_else(|| input.strip_prefix('−'))?;
        (-1, rest)
    };
    let digits = |s: &str| -> Option<u8> {
        let p = s.get(..2)?;
        p.bytes().all(|c| c.is_ascii_digit()).then_some(())?;
        p.parse().ok()
    };
    let hours = digits(rest)?;
    let rest = rest[2..].trim_start_matches(|c: char| c == ':' || c.is_whitespace());
    let (rest, minutes) = if missing_minutes && rest.is_empty() {
        (rest, 0)
    } else {
        let minutes = digits(rest)?;
        (&rest[2..], minutes)
    };
    if minutes > 59 {
        return None;
    }
    Some((rest, sign * (i32::from(hours) * 3600 + i32::from(minutes) * 60)))
}
