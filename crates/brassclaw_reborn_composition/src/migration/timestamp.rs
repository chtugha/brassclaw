//! Narrow legacy libSQL import grammar. Calendar/range/UTC arithmetic remains
//! in the maintained time library and canonical Timestamp owner. Imported SQL
//! values are instants; original source rows/backups are never rewritten.
use super::{LibSqlRow, MigrationError};
use brassclaw_host_api::Timestamp;

pub(super) fn get_timestamp(row: &LibSqlRow, idx: usize) -> Result<String, MigrationError> {
    let value = match row.get(idx).and_then(Option::as_ref) {
        Some(libsql::Value::Integer(millis)) => {
            Timestamp::from_unix_nanos(i128::from(*millis) * 1_000_000).map(Timestamp::to_rfc3339)
        }
        Some(libsql::Value::Text(value)) => {
            rfc3339(value).or_else(|| naive(value).map(Timestamp::to_rfc3339))
        }
        _ => None,
    };
    // SQL consumers cast this wire value to TIMESTAMPTZ. Preserve the old
    // formatted offset as well as the instant: UTC normalization can change
    // PostgreSQL's acceptance or refusal reason for a historical input.
    value.ok_or_else(|| MigrationError::Db {
        reason: format!("invalid legacy timestamp at column {idx}"),
    })
}

/// The validated RFC3339 route retains the original local offset in its SQL
/// wire value. Calendar validation, leap fields and fractional formatting stay
/// with Timestamp. This is field reconstruction, not elapsed-time arithmetic.
fn rfc3339(input: &str) -> Option<String> {
    let at = Timestamp::parse_rfc3339(input).ok()?;
    // The strict reader above establishes the fixed 19-byte civil prefix and
    // optional ASCII fractional digits, followed by Z or a minute offset.
    let mut zone = input.get(19..)?;
    if let Some(fraction) = zone.strip_prefix('.') {
        let count = fraction.bytes().take_while(u8::is_ascii_digit).count();
        zone = fraction.get(count..)?;
    }
    let offset = if matches!(zone, "Z" | "z") {
        0
    } else {
        let (negative, digits) = if let Some(digits) = zone.strip_prefix('+') {
            (false, digits)
        } else {
            (
                true,
                zone.strip_prefix('-').or_else(|| zone.strip_prefix('−'))?,
            )
        };
        let (hours, minutes) = digits.split_once(':')?;
        let seconds = hours
            .parse::<i32>()
            .ok()?
            .checked_mul(3_600)?
            .checked_add(minutes.parse::<i32>().ok()?.checked_mul(60)?)?;
        if negative {
            seconds.checked_neg()?
        } else {
            seconds
        }
    };
    // Restore the parsed local fields only for formatting. Minute offsets
    // preserve the base second of the separately retained leap marker.
    let local = Timestamp::from_timestamp(
        at.timestamp().checked_add(i64::from(offset))?,
        at.timestamp_subsec_nanos(),
    )?;
    let rendered = local.to_rfc3339();
    let civil = rendered.strip_suffix("+00:00")?;
    let magnitude = offset.unsigned_abs();
    Some(format!(
        "{civil}{}{:02}:{:02}",
        if offset < 0 { '-' } else { '+' },
        magnitude / 3_600,
        magnitude % 3_600 / 60,
    ))
}

/// Exactly the old `%Y-%m-%d %H:%M:%S%.f` import shape, not the broader
/// Timestamp FromStr interface. Whitespace was allowed before numeric fields,
/// the date/time space matched zero or more whitespace, and fractions were
/// truncated after nine digits. Explicit zones belong only to RFC3339 above.
fn naive(input: &str) -> Option<Timestamp> {
    let mut cursor = Cursor(input);
    cursor.0 = cursor.0.trim_start();
    let sign = match cursor.0.as_bytes().first() {
        Some(b'-') => {
            cursor.0 = &cursor.0[1..];
            -1_i64
        }
        Some(b'+') => {
            cursor.0 = &cursor.0[1..];
            1_i64
        }
        _ => 0_i64,
    };
    // A sign was immediately followed by digits; whitespace after it was not
    // a separate numeric field in the original grammar.
    let year = cursor.digits(if sign == 0 { 4 } else { usize::MAX })?;
    let year = i32::try_from(if sign < 0 { year.checked_neg()? } else { year }).ok()?;
    cursor.literal('-')?;
    let month = u8::try_from(cursor.number(2)?).ok()?;
    cursor.literal('-')?;
    let day = u8::try_from(cursor.number(2)?).ok()?;
    let hour = u8::try_from(cursor.number(2)?).ok()?;
    cursor.literal(':')?;
    let minute = u8::try_from(cursor.number(2)?).ok()?;
    cursor.literal(':')?;
    let second = u8::try_from(cursor.number(2)?).ok()?;
    let mut nanos = 0;
    if let Some(fraction) = cursor.0.strip_prefix('.') {
        cursor.0 = fraction;
        let digits = cursor.0.bytes().take_while(u8::is_ascii_digit).count();
        if digits == 0 {
            return None;
        }
        let kept = digits.min(9);
        let value = cursor.digits(kept)?;
        nanos = u32::try_from(value).ok()? * 10_u32.pow(u32::try_from(9 - kept).ok()?);
        cursor.0 = &cursor.0[digits - kept..];
    }
    if !cursor.0.is_empty() || second > 60 {
        return None;
    }
    let date =
        time::Date::from_calendar_date(year, time::Month::try_from(month).ok()?, day).ok()?;
    let value = time::Time::from_hms_nano(hour, minute, second.min(59), nanos).ok()?;
    let utc = time::UtcDateTime::new(date, value);
    Timestamp::from_timestamp(
        utc.unix_timestamp(),
        nanos + if second == 60 { 1_000_000_000 } else { 0 },
    )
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

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(feature = "postgres")]
    #[tokio::test]
    async fn legacy_import_keeps_actual_postgres_microseconds_offsets_and_leaps() {
        let rig = crate::runtime::test_pg::pg_rig().await;
        let _guard = rig.lock_db().await;
        let client = rig.pool.get().await.unwrap();
        let originals = include_str!("../../tests/fixtures/migration-time-original.jsonl");
        let vectors = originals
            .lines()
            .map(|line| serde_json::from_str::<serde_json::Value>(line).unwrap())
            .filter(|v| v["ok"].is_string())
            .filter(|v| match &v["input"]["value"] {
                serde_json::Value::String(value) => {
                    value.starts_with("1969-")
                        || value.starts_with("2000-")
                        || value.starts_with("2026-")
                }
                serde_json::Value::Number(n) => {
                    n.as_i64().is_some_and(|n| (-1001..=1001).contains(&n))
                }
                _ => false,
            })
            .collect::<Vec<_>>();
        assert_eq!(vectors.len(), 116);
        let count = vectors.len();
        let mut stored = 0;
        let mut refused = 0;
        for vector in vectors {
            let value = match vector["input"]["kind"].as_str().unwrap() {
                "integer" => libsql::Value::Integer(vector["input"]["value"].as_i64().unwrap()),
                _ => libsql::Value::Text(vector["input"]["value"].as_str().unwrap().into()),
            };
            let actual = get_timestamp(&vec![Some(value)], 0).unwrap();
            let old = vector["ok"].as_str().unwrap();
            // Parsing and PostgreSQL storage have distinct domains. An accepted
            // historical leap spelling can still be refused by SQL.
            // Execute both real casts and preserve each technical SQL refusal.
            let original = client
                .query_one("SELECT $1::text::timestamptz", &[&old])
                .await;
            let candidate = client
                .query_one("SELECT $1::text::timestamptz", &[&actual])
                .await;
            match (original, candidate) {
                (Ok(original), Ok(candidate)) => {
                    let original = original
                        .try_get::<_, brassclaw_pg::timestamp::PgTimestamp>(0)
                        .unwrap()
                        .0;
                    let candidate = candidate
                        .try_get::<_, brassclaw_pg::timestamp::PgTimestamp>(0)
                        .unwrap()
                        .0;
                    assert_eq!(original, candidate, "{}", vector["input"]);
                    stored += 1;
                }
                (Err(original), Err(candidate)) => {
                    // A transport/bind failure is not a matching SQL outcome.
                    let original = original.code().expect("actual original SQL refusal");
                    let candidate = candidate.code().expect("actual candidate SQL refusal");
                    assert_eq!(original, candidate, "{}", vector["input"]);
                    refused += 1;
                }
                _ => panic!(
                    "legacy import changed PostgreSQL acceptance: {}",
                    vector["input"]
                ),
            }
        }
        assert_eq!(stored + refused, count);
        assert!(stored > 0);
        assert!(refused > 0);
        eprintln!("Original PostgreSQL timestamp outcomes: {stored} stored, {refused} refused");
    }

    #[test]
    fn legacy_timestamp_import_matches_actual_original_acceptance_and_instants() {
        let vectors = include_str!("../../tests/fixtures/migration-time-original.jsonl");
        let mut accepted = 0;
        let mut refused = 0;
        for line in vectors.lines() {
            let vector: serde_json::Value = serde_json::from_str(line).unwrap();
            let value = match vector["input"]["kind"].as_str().unwrap() {
                "integer" => libsql::Value::Integer(vector["input"]["value"].as_i64().unwrap()),
                "text" => libsql::Value::Text(vector["input"]["value"].as_str().unwrap().into()),
                _ => libsql::Value::Null,
            };
            let result = get_timestamp(&vec![Some(value)], 0);
            if let Some(original) = vector["ok"].as_str() {
                let expected: Timestamp = original.parse().unwrap();
                let actual = result.unwrap();
                assert_eq!(actual, original, "{}", vector["input"]);
                assert_eq!(
                    actual.parse::<Timestamp>().unwrap(),
                    expected,
                    "{}",
                    vector["input"]
                );
                accepted += 1;
            } else {
                assert!(
                    matches!(result, Err(MigrationError::Db { .. })),
                    "{}",
                    vector["input"]
                );
                refused += 1;
            }
        }
        assert_eq!((accepted, refused), (754, 565));
    }
}
