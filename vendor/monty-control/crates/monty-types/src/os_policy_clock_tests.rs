//! Actual clock/zone boundary compared with its previous calendar consumer.
#![cfg(test)]

use super::*;
#[cfg(feature = "tzdb-bundled")]
use chrono::Timelike;
use chrono::{DateTime, Datelike, NaiveDate, NaiveDateTime, TimeDelta, Utc};
#[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
use std::time::{Duration, UNIX_EPOCH};

fn key(value: ClockDateTime) -> (i64, u32, i32) {
    (value.timestamp(), value.nanosecond(), value.year())
}
fn previous_key(value: NaiveDateTime) -> (i64, u32, i32) {
    let utc = value.and_utc();
    (utc.timestamp(), utc.timestamp_subsec_nanos(), utc.year())
}

#[test]
fn clock_readings_preserve_range_fraction_leaps_and_checked_whole_second_shifts() {
    for year in [-262_143, -1, 0, 1, 1969, 1970, 2000, 9999, 10_000, 262_142] {
        for month in [1, 2, 3, 7, 12] {
            for day in [1, 28, 29, 30, 31] {
                let Some(date) = NaiveDate::from_ymd_opt(year, month, day) else {
                    continue;
                };
                for (hour, minute, second) in [(0, 0, 0), (12, 34, 56), (23, 59, 59)] {
                    let seconds = date.and_hms_opt(hour, minute, second).unwrap().and_utc().timestamp();
                    for nanos in [
                        0,
                        1,
                        123_456_789,
                        999_999_999,
                        1_000_000_000,
                        1_999_999_999,
                        2_000_000_000,
                        u32::MAX,
                    ] {
                        let previous = DateTime::from_timestamp(seconds, nanos).map(|utc| utc.naive_utc());
                        let actual = ClockDateTime::from_timestamp(seconds, nanos);
                        assert_eq!(actual.map(key), previous.map(previous_key));
                        if let Some(actual) = actual {
                            for shift in [
                                i64::from(i32::MIN),
                                -86_400,
                                -86_399,
                                -1,
                                0,
                                1,
                                86_399,
                                86_400,
                                i64::from(i32::MAX),
                            ] {
                                let expected = previous
                                    .unwrap()
                                    .checked_add_signed(TimeDelta::try_seconds(shift).unwrap());
                                assert_eq!(
                                    actual.checked_add_seconds(shift).map(key),
                                    expected.map(previous_key),
                                    "{actual:?} shift {shift}"
                                );
                            }
                        }
                    }
                }
            }
        }
    }
    for seconds in [
        i64::MIN,
        i64::MAX,
        DateTime::<Utc>::MIN_UTC.timestamp() - 1,
        DateTime::<Utc>::MAX_UTC.timestamp() + 1,
    ] {
        assert!(ClockDateTime::from_timestamp(seconds, 0).is_none());
        assert!(DateTime::from_timestamp(seconds, 0).is_none());
    }
    #[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
    for offset in [
        Duration::ZERO,
        Duration::from_nanos(1),
        Duration::new(1_800_000_000, 123_456_789),
    ] {
        for instant in [UNIX_EPOCH + offset, UNIX_EPOCH - offset] {
            let previous: DateTime<Utc> = instant.into();
            assert_eq!(
                ClockDateTime::from_system_time(instant).map(key),
                Some(previous_key(previous.naive_utc()))
            );
        }
    }
    assert!(DateTimeSource::CallHost.read().is_none());
    assert!(
        DateTimeSource::Fixed {
            unix_seconds: 0,
            microsecond: 1_000_000
        }
        .read()
        .is_none()
    );
    assert!(
        DateTimeSource::Fixed {
            unix_seconds: i64::MAX,
            microsecond: 0
        }
        .read()
        .is_none()
    );
    assert_eq!(
        DateTimeSource::Fixed {
            unix_seconds: -1,
            microsecond: 123_456
        }
        .read()
        .map(key),
        Some((-1, 123_456_000, 1969))
    );
}

#[cfg(feature = "tzdb-bundled")]
#[test]
fn named_zone_clock_consumers_preserve_gaps_folds_extremes_and_constants() {
    fn previous_timestamp(utc: NaiveDateTime) -> Timestamp {
        let utc = utc.and_utc();
        Timestamp::new(
            utc.timestamp(),
            i32::try_from(utc.timestamp_subsec_nanos()).unwrap_or(0),
        )
        .unwrap_or(if utc.timestamp() < 0 {
            Timestamp::MIN
        } else {
            Timestamp::MAX
        })
    }
    fn previous_civil(local: NaiveDateTime) -> Option<civil::DateTime> {
        civil::DateTime::new(
            i16::try_from(local.year()).ok()?,
            i8::try_from(local.month()).ok()?,
            i8::try_from(local.day()).ok()?,
            i8::try_from(local.hour()).ok()?,
            i8::try_from(local.minute()).ok()?,
            i8::try_from(local.second()).ok()?,
            i32::try_from(local.nanosecond()).ok()?,
        )
        .ok()
    }
    for name in [
        "Europe/Berlin",
        "America/New_York",
        "Australia/Lord_Howe",
        "Pacific/Apia",
        "Etc/UTC",
    ] {
        let sandbox = SandboxTimeZone::named(name).unwrap();
        let SandboxTimeZone::Named(zone) = &sandbox else {
            panic!("actual named database zone")
        };
        for year in [1, 1969, 1970, 2011, 2024, 9999, 10_000] {
            for month in [1, 3, 7, 10, 11, 12] {
                for day in [1, 3, 27, 28, 29, 30, 31] {
                    let Some(date) = NaiveDate::from_ymd_opt(year, month, day) else {
                        continue;
                    };
                    for (hour, minute) in [(0, 0), (1, 30), (2, 30), (12, 0), (23, 59)] {
                        for nanos in [0, 999_999_999, 1_500_000_000] {
                            let local = date.and_hms_nano_opt(hour, minute, 59, nanos).unwrap();
                            let input = ClockDateTime::from_timestamp(local.and_utc().timestamp(), nanos).unwrap();
                            let old = zone.zone.to_offset_info(previous_timestamp(local));
                            let actual = sandbox.at(input);
                            assert_eq!(actual.offset_seconds, old.offset().seconds());
                            assert_eq!(actual.name.as_deref(), Some(old.abbreviation()));
                            let offset = previous_civil(local).map(|local| {
                                match zone.zone.to_ambiguous_timestamp(local).offset() {
                                    AmbiguousOffset::Unambiguous { offset }
                                    | AmbiguousOffset::Gap { before: offset, .. }
                                    | AmbiguousOffset::Fold { before: offset, .. } => offset.seconds(),
                                }
                            });
                            assert_eq!(sandbox.offset_for_local(input), offset);
                            let expected = offset
                                .and_then(|offset| local.checked_sub_signed(TimeDelta::seconds(i64::from(offset))))
                                .filter(|utc| (1..=9999).contains(&utc.year()));
                            assert_eq!(sandbox.utc_from_local(input).map(key), expected.map(previous_key));
                        }
                    }
                }
            }
            let january = zone.zone.to_offset_info(previous_timestamp(
                NaiveDate::from_ymd_opt(year, 1, 1)
                    .unwrap()
                    .and_hms_opt(0, 0, 0)
                    .unwrap(),
            ));
            let july = zone.zone.to_offset_info(previous_timestamp(
                NaiveDate::from_ymd_opt(year, 7, 1)
                    .unwrap()
                    .and_hms_opt(0, 0, 0)
                    .unwrap(),
            ));
            let constants = sandbox.constants(Some(year)).unwrap();
            assert_eq!(
                constants.standard.offset_seconds,
                january.offset().seconds().min(july.offset().seconds())
            );
            assert_eq!(
                constants.daylight_zone.offset_seconds,
                january.offset().seconds().max(july.offset().seconds())
            );
            assert_eq!(constants.daylight, january.offset() != july.offset());
        }
    }
}
