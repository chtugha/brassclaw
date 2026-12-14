//! Identity record timestamps keep their existing UTC, whole-second wire form.
//! This formatter owns no stored timestamp parser and rewrites no old rows.

use std::time::SystemTime;

use crate::RebornIdentityError;

pub(super) fn now() -> Result<String, RebornIdentityError> {
    let system = SystemTime::now();
    let nanos = match system.duration_since(SystemTime::UNIX_EPOCH) {
        Ok(duration) => i128::try_from(duration.as_nanos()).map_err(|_| clock_error())?,
        Err(error) => -i128::try_from(error.duration().as_nanos()).map_err(|_| clock_error())?,
    };
    from_unix_nanos(nanos)
}

fn clock_error() -> RebornIdentityError {
    RebornIdentityError::Backend("system clock is outside the identity timestamp range".into())
}

fn from_unix_nanos(nanos: i128) -> Result<String, RebornIdentityError> {
    let utc = time::UtcDateTime::from_unix_timestamp_nanos(nanos).map_err(|_| clock_error())?;
    let year = utc.year();
    // Keep the former clock's date range. The maintained backend's large-dates
    // support covers it, without silently narrowing identity clocks to year 9999.
    if !(-262_143..=262_142).contains(&year) {
        return Err(clock_error());
    }
    let year = if year < 0 {
        format!("{year:05}")
    } else if year < 10_000 {
        format!("{year:04}")
    } else {
        format!("+{year}")
    };
    // The existing store format truncates subsecond precision and uses Z.
    Ok(format!(
        "{year}-{:02}-{:02}T{:02}:{:02}:{:02}Z",
        u8::from(utc.month()),
        utc.day(),
        utc.hour(),
        utc.minute(),
        utc.second()
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identity_clock_keeps_utc_seconds_and_extended_years() {
        for expected in [
            "1970-01-01T00:00:00Z",
            "1969-12-31T23:59:59Z",
            "2026-05-21T12:34:56Z",
            "0000-02-29T00:00:00Z",
            "-0001-01-02T03:04:05Z",
            "+120000-01-02T03:04:05Z",
            "-262143-01-01T00:00:00Z",
            "+262142-12-31T23:59:59Z",
        ] {
            let original: brassclaw_host_api::Timestamp =
                serde_json::from_value(serde_json::json!(expected)).unwrap();
            let nanos = i128::from(original.timestamp()) * 1_000_000_000
                + i128::from(original.timestamp_subsec_nanos());
            assert_eq!(from_unix_nanos(nanos).unwrap(), expected);
        }
    }

    #[test]
    fn identity_clock_truncates_fractional_seconds_on_both_sides_of_epoch() {
        for (nanos, expected) in [
            (999_999_999, "1970-01-01T00:00:00Z"),
            (-1, "1969-12-31T23:59:59Z"),
            (-1_000_000_001, "1969-12-31T23:59:58Z"),
        ] {
            assert_eq!(from_unix_nanos(nanos).unwrap(), expected);
        }
    }

    #[test]
    fn invalid_identity_clock_returns_an_error_without_a_timestamp() {
        for nanos in [i128::MIN, i128::MAX] {
            assert!(matches!(
                from_unix_nanos(nanos),
                Err(RebornIdentityError::Backend(_))
            ));
        }
    }
}
