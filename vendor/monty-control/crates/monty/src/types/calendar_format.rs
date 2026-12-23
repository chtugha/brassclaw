//! Private Python formatting adapter; preserves retained formatting syntax.
//! All calendar fields, weekdays and week numbers come from maintained `time`.
use super::calendar_fields::CalendarFields;
use ::time::format_description::parse_strftime_borrowed;

pub(crate) fn format(value: CalendarFields, pattern: &str) -> Option<String> {
    value.render(pattern)
}

impl CalendarFields {
    fn render_second(&self) -> u8 {
        self.fields.second() + u8::from(self.nanosecond() >= 1_000_000_000)
    }
    fn render(&self, pattern: &str) -> Option<String> {
        let mut output = String::new();
        let mut chars = pattern.chars();
        while let Some(c) = chars.next() {
            if c != '%' {
                output.push(c);
                continue;
            }
            let start = pattern.len() - chars.as_str().len() - 1;
            let Some(mut directive) = chars.next() else {
                output.push('%');
                break;
            };
            let padding = if matches!(directive, '-' | '_' | '0') {
                let padding = directive;
                let Some(next) = chars.next() else {
                    output.push_str(&pattern[start..]);
                    break;
                };
                directive = next;
                Some(padding)
            } else {
                None
            };
            if let Some(value) = self.numeric(directive, padding) {
                output.push_str(&value);
                continue;
            }
            let expansion = match directive {
                'D' | 'x' => Some("%m/%d/%y"),
                'F' => Some("%Y-%m-%d"),
                'v' => Some("%e-%b-%Y"),
                'R' => Some("%H:%M"),
                'T' | 'X' => Some("%H:%M:%S"),
                'r' => Some("%I:%M:%S %p"),
                'c' => Some("%a %b %e %T %Y"),
                _ => None,
            };
            if let Some(expansion) = expansion {
                if padding.is_some() {
                    // A malformed padded composite retained its literal head,
                    // followed by the remaining expansion in historical output.
                    output.push_str(&pattern[start..pattern.len() - chars.as_str().len()]);
                    output.push_str(&self.render(&expansion[2..])?);
                } else {
                    output.push_str(&self.render(expansion)?);
                }
                continue;
            }
            // Consume a complete compound directive before deciding whether its
            // modifier is valid. Even malformed tokens may contain a literal %.
            let mut fraction = None;
            let mut offset = false;
            match directive {
                '#' if padding.is_none() => offset = chars.next() == Some('z'),
                ':' => {
                    for suffix in ["::z", ":z", "z"] {
                        if chars.as_str().starts_with(suffix) {
                            for _ in suffix.chars() {
                                chars.next();
                            }
                            offset = true;
                            break;
                        }
                    }
                }
                '.' => match chars.next() {
                    Some('f') => fraction = Some((None, true)),
                    Some(width @ ('3' | '6' | '9')) if chars.next() == Some('f') => {
                        fraction = Some((
                            width
                                .to_digit(10)
                                .map(|n| usize::try_from(n).expect("fraction width fits usize")),
                            true,
                        ));
                    }
                    _ => {}
                },
                width @ ('3' | '6' | '9') if chars.next() == Some('f') => {
                    fraction = Some((
                        width
                            .to_digit(10)
                            .map(|n| usize::try_from(n).expect("fraction width fits usize")),
                        false,
                    ));
                }
                _ => {}
            }
            if padding.is_some() {
                output.push_str(&pattern[start..pattern.len() - chars.as_str().len()]);
                continue;
            }
            if offset {
                return None;
            }
            if let Some((digits, point)) = fraction {
                output.push_str(&self.fraction(digits, point));
                continue;
            }
            match directive {
                'a' | 'A' | 'b' | 'B' | 'h' | 'P' | 'p' => {
                    let code = if directive == 'h' { 'b' } else { directive };
                    let token = format!("%{code}");
                    let description = parse_strftime_borrowed(&token).ok()?;
                    output.push_str(&self.fields.format(&description).ok()?);
                }
                // The old delayed formatter requires an actual offset for %+.
                // Zone directives are substituted by the existing Python owner
                // before this calendar-only view is formatted.
                '+' => return None,
                't' => output.push('\t'),
                'n' => output.push('\n'),
                '%' => output.push('%'),
                _ => output.push_str(&pattern[start..pattern.len() - chars.as_str().len()]),
            }
        }
        Some(output)
    }
    fn numeric(&self, directive: char, padding: Option<char>) -> Option<String> {
        let date = self.fields.date();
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
            let byte = u8::try_from(year.div_euclid(100).rem_euclid(256)).expect("century reduced modulo 256");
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
            'd' | 'e' => (i64::from(date.day()), 2, if directive == 'e' { '_' } else { '0' }),
            'w' => (i64::from(date.weekday().number_days_from_sunday()), 0, '-'),
            'u' => (i64::from(date.weekday().number_from_monday()), 0, '-'),
            'U' => (i64::from(date.sunday_based_week()), 2, '0'),
            'W' => (i64::from(date.monday_based_week()), 2, '0'),
            'V' => (i64::from(date.iso_week()), 2, '0'),
            'j' => (i64::from(date.ordinal()), 3, '0'),
            'H' | 'k' => (
                i64::from(self.fields.hour()),
                2,
                if directive == 'k' { '_' } else { '0' },
            ),
            'I' | 'l' => (
                i64::from((self.fields.hour() + 11) % 12 + 1),
                2,
                if directive == 'l' { '_' } else { '0' },
            ),
            'M' => (i64::from(self.fields.minute()), 2, '0'),
            'S' => (i64::from(self.render_second()), 2, '0'),
            'f' => (i64::from(self.fields.nanosecond()), 9, '0'),
            's' => (self.fields.unix_timestamp(), 9, '-'),
            _ => return None,
        };
        Some(match padding.unwrap_or(default) {
            '-' => value.to_string(),
            '_' => format!("{value:width$}"),
            _ => format!("{value:0width$}"),
        })
    }

    fn fraction(&self, digits: Option<usize>, point: bool) -> String {
        let nanos = self.fields.nanosecond();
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
}

#[cfg(test)]
mod retained_format_tests {
    use super::*;
    use flate2::read::GzDecoder;
    use std::io::{BufRead, BufReader};

    #[derive(serde::Deserialize)]
    struct OriginalFormat {
        input: (i64, u32),
        format: String,
        value: Option<String>,
    }

    #[test]
    fn python_calendar_format_preserves_original_directives_errors_and_compound_tokens() {
        for (bytes, expected_count) in [
            (
                &include_bytes!("../../tests/fixtures/calendar-format-original.jsonl.gz")[..],
                184_800,
            ),
            (
                &include_bytes!("../../tests/fixtures/calendar-format-original-extra.jsonl.gz")[..],
                26_796,
            ),
        ] {
            let mut count = 0;
            let reader = BufReader::new(GzDecoder::new(bytes));
            for line in reader.lines() {
                let original: OriginalFormat = serde_json::from_str(&line.unwrap()).unwrap();
                let value = CalendarFields::from_timestamp(original.input.0, original.input.1).unwrap();
                assert_eq!(
                    format(value, &original.format),
                    original.value,
                    "{value:?} {:?}",
                    original.format
                );
                count += 1;
            }
            assert_eq!(count, expected_count);
        }
    }
}
