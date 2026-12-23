//! Compatibility of this primitive's existing strftime wire strings only.
//! Civil dates, weekdays and ISO weeks come from maintained `time`; no second
//! calendar or runtime timezone policy is implemented here.
use brassclaw_common::ValidTimezone;
use brassclaw_host_api::Timestamp;
use time::{OffsetDateTime, UtcOffset};

use super::input_error;
use crate::FirstPartyCapabilityError;

struct View {
    local: OffsetDateTime,
    utc: Timestamp,
    designation: String,
}

impl View {
    fn new(utc: Timestamp, zone: Option<ValidTimezone>) -> Result<Self, FirstPartyCapabilityError> {
        let (offset, designation) = if let Some(zone) = zone {
            let local_type = zone
                .tz()
                .find_local_time_type(utc.timestamp())
                .map_err(|_| input_error())?;
            (
                local_type.ut_offset(),
                local_type.time_zone_designation().to_string(),
            )
        } else {
            (0, "UTC".to_string())
        };
        let offset = UtcOffset::from_whole_seconds(offset).map_err(|_| input_error())?;
        let local = utc
            .as_utc()
            .checked_to_offset(offset)
            .ok_or_else(input_error)?;
        // A valid UTC value must not rescue out-of-range local civil fields.
        Timestamp::from_unix_nanos(local.replace_offset(UtcOffset::UTC).unix_timestamp_nanos())
            .ok_or_else(input_error)?;
        Ok(Self {
            local,
            utc,
            designation,
        })
    }

    fn second(&self) -> u8 {
        self.local.second() + u8::from(self.utc.timestamp_subsec_nanos() >= 1_000_000_000)
    }

    fn render(&self, pattern: &str) -> Result<String, FirstPartyCapabilityError> {
        let mut output = String::new();
        let mut chars = pattern.chars();
        while let Some(c) = chars.next() {
            if c != '%' {
                output.push(c);
                continue;
            }
            let mut directive = chars.next().ok_or_else(input_error)?;
            let padding = if matches!(directive, '-' | '_' | '0') {
                let padding = directive;
                directive = chars.next().ok_or_else(input_error)?;
                Some(padding)
            } else {
                None
            };
            if let Some(numeric) = self.numeric(directive, padding) {
                output.push_str(&numeric);
                continue;
            }
            if padding.is_some() {
                return Err(input_error());
            }
            let expanded = match directive {
                'D' | 'x' => Some("%m/%d/%y"),
                'F' => Some("%Y-%m-%d"),
                'v' => Some("%e-%b-%Y"),
                'R' => Some("%H:%M"),
                'T' | 'X' => Some("%H:%M:%S"),
                'r' => Some("%I:%M:%S %p"),
                'c' => Some("%a %b %e %T %Y"),
                '+' => Some("%FT%T%.f%:z"),
                _ => None,
            };
            if let Some(expanded) = expanded {
                output.push_str(&self.render(expanded)?);
                continue;
            }
            match directive {
                'a' | 'A' | 'b' | 'B' | 'h' | 'P' | 'p' => {
                    let code = if directive == 'h' { 'b' } else { directive };
                    let token = format!("%{code}");
                    let items = time::format_description::parse_strftime_borrowed(&token)
                        .map_err(|_| input_error())?;
                    output.push_str(&self.local.format(&items).map_err(|_| input_error())?);
                }
                'Z' => output.push_str(&self.designation),
                'z' => output.push_str(&self.offset(0)),
                ':' => {
                    let mut count = 1;
                    let mut next = chars.next().ok_or_else(input_error)?;
                    while next == ':' {
                        count += 1;
                        next = chars.next().ok_or_else(input_error)?;
                    }
                    if next != 'z' || count > 3 {
                        return Err(input_error());
                    }
                    output.push_str(&self.offset(count));
                }
                '.' => {
                    let next = chars.next().ok_or_else(input_error)?;
                    let digits = if next == 'f' {
                        None
                    } else {
                        if !matches!(next, '3' | '6' | '9') || chars.next() != Some('f') {
                            return Err(input_error());
                        }
                        next.to_digit(10).map(|d| d as usize)
                    };
                    output.push_str(&self.fraction(digits, true));
                }
                '3' | '6' | '9' => {
                    if chars.next() != Some('f') {
                        return Err(input_error());
                    }
                    output.push_str(
                        &self.fraction(directive.to_digit(10).map(|d| d as usize), false),
                    );
                }
                't' => output.push('\t'),
                'n' => output.push('\n'),
                '%' => output.push('%'),
                _ => return Err(input_error()),
            }
        }
        Ok(output)
    }

    fn numeric(&self, directive: char, padding: Option<char>) -> Option<String> {
        let date = self.local.date();
        let year = date.year();
        let iso_year = date.to_iso_week_date().0;
        let month = u8::from(date.month());
        if matches!(directive, 'Y' | 'G') {
            let year = if directive == 'Y' { year } else { iso_year };
            let signed = !(0..10_000).contains(&year);
            let pad = padding.unwrap_or('0');
            return Some(match (signed, pad) {
                (true, '-') => format!("{year:+}"),
                (true, '_') => format!("{year:+5}"),
                (true, _) => format!("{year:+05}"),
                (false, '-') => year.to_string(),
                (false, '_') => format!("{year:4}"),
                (false, _) => format!("{year:04}"),
            });
        }
        if directive == 'C' {
            // The old two-character century wire field wrapped to a byte,
            // including punctuation/letters outside ordinary positive years.
            // Keep those bytes; do not reinterpret historical formatted output.
            let byte = year.div_euclid(100).rem_euclid(256) as u8;
            let mut value = String::new();
            match (byte / 10, padding.unwrap_or('0')) {
                (0, '-') => {}
                (0, '_') => value.push(' '),
                (tens, _) => value.push(char::from(b'0' + tens)),
            }
            value.push(char::from(b'0' + byte % 10));
            return Some(value);
        }
        let (value, width, default) = match directive {
            'y' => (i64::from(year.rem_euclid(100)), 2, '0'),
            'g' => (i64::from(iso_year.rem_euclid(100)), 2, '0'),
            'q' => (i64::from((month - 1) / 3 + 1), 0, '-'),
            'm' => (i64::from(month), 2, '0'),
            'd' | 'e' => (
                i64::from(date.day()),
                2,
                if directive == 'e' { '_' } else { '0' },
            ),
            'w' => (i64::from(date.weekday().number_days_from_sunday()), 0, '-'),
            'u' => (i64::from(date.weekday().number_from_monday()), 0, '-'),
            'U' => (i64::from(date.sunday_based_week()), 2, '0'),
            'W' => (i64::from(date.monday_based_week()), 2, '0'),
            'V' => (i64::from(date.iso_week()), 2, '0'),
            'j' => (i64::from(date.ordinal()), 3, '0'),
            'H' | 'k' => (
                i64::from(self.local.hour()),
                2,
                if directive == 'k' { '_' } else { '0' },
            ),
            'I' | 'l' => (
                i64::from((self.local.hour() + 11) % 12 + 1),
                2,
                if directive == 'l' { '_' } else { '0' },
            ),
            'M' => (i64::from(self.local.minute()), 2, '0'),
            'S' => (i64::from(self.second()), 2, '0'),
            'f' => (i64::from(self.local.nanosecond()), 9, '0'),
            's' => (self.utc.timestamp(), 9, '-'),
            _ => return None,
        };
        Some(match padding.unwrap_or(default) {
            '-' => value.to_string(),
            '_' => format!("{value:width$}"),
            _ => format!("{value:0width$}"),
        })
    }

    fn fraction(&self, digits: Option<usize>, point: bool) -> String {
        let nanos = self.local.nanosecond();
        let digits = match digits {
            Some(digits) => digits,
            None if nanos == 0 => return String::new(),
            None if nanos.is_multiple_of(1_000_000) => 3,
            None if nanos.is_multiple_of(1_000) => 6,
            None => 9,
        };
        let full = format!("{nanos:09}");
        format!("{}{}", if point { "." } else { "" }, &full[..digits])
    }

    fn offset(&self, colons: u8) -> String {
        let offset = self.local.offset().whole_seconds();
        let sign = if offset < 0 { '-' } else { '+' };
        let seconds = offset.unsigned_abs();
        if colons == 3 {
            return format!("{sign}{:02}", seconds / 3600);
        }
        if colons == 2 {
            return format!(
                "{sign}{:02}:{:02}:{:02}",
                seconds / 3600,
                seconds / 60 % 60,
                seconds % 60
            );
        }
        // Existing minute-resolution wire output rounds the offset's seconds.
        let minutes = (seconds + 30) / 60;
        if colons == 1 {
            format!("{sign}{:02}:{:02}", minutes / 60, minutes % 60)
        } else {
            format!("{sign}{:02}{:02}", minutes / 60, minutes % 60)
        }
    }
}

pub(super) fn render(
    utc: Timestamp,
    zone: Option<ValidTimezone>,
    pattern: &str,
) -> Result<String, FirstPartyCapabilityError> {
    View::new(utc, zone)?.render(pattern)
}

pub(super) fn local_iso(
    utc: Timestamp,
    zone: ValidTimezone,
) -> Result<String, FirstPartyCapabilityError> {
    render(utc, Some(zone), "%+")
}
