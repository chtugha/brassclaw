//! Compare the actual boundary keys with the previous calendar implementation,
//! including carrier values wider than legal Python inputs. Chrono remains the
//! reference here while the separate interpreter/clock migration is unfinished.
#![cfg(test)]

use super::*;
use chrono::{NaiveDate, NaiveDateTime, NaiveTime, TimeDelta};

fn original(value: &MontyDateTime) -> Option<NaiveDateTime> {
    let date = NaiveDate::from_ymd_opt(value.year, u32::from(value.month), u32::from(value.day))?;
    let time = NaiveTime::from_hms_micro_opt(
        u32::from(value.hour),
        u32::from(value.minute),
        u32::from(value.second),
        value.microsecond,
    )?;
    Some(date.and_time(time))
}

fn compare(value: &MontyDateTime) {
    let previous = original(value);
    let local = previous.map(|date| date.and_utc().timestamp_micros());
    let utc = value.offset_seconds.and_then(|offset| {
        previous?
            .checked_sub_signed(TimeDelta::try_seconds(i64::from(offset))?)
            .map(|date| date.and_utc().timestamp_micros())
    });
    assert_eq!(monty_datetime_local_micros(value), local, "local {value:?}");
    assert_eq!(monty_datetime_utc_micros(value), utc, "UTC {value:?}");
}

#[test]
fn boundary_calendar_keys_preserve_original_gregorian_range_and_offset_arithmetic() {
    let years = [
        -262_144, -262_143, -262_142, -400, -100, -4, -1, 0, 1, 4, 100, 400, 1582, 1900, 1969, 1970, 2000, 2100, 2400,
        9999, 10_000, 262_141, 262_142, 262_143,
    ];
    let offsets = [
        None,
        Some(i32::MIN),
        Some(-86_400),
        Some(-86_399),
        Some(-1),
        Some(0),
        Some(1),
        Some(86_399),
        Some(86_400),
        Some(i32::MAX),
    ];
    for year in years {
        for month in 0..=13 {
            for day in 0..=32 {
                for (hour, minute, second, microsecond) in [
                    (0, 0, 0, 0),
                    (12, 34, 56, 123_456),
                    (23, 59, 59, 999_999),
                    (23, 59, 59, 1_000_000),
                    (23, 59, 59, 1_999_999),
                    (0, 0, 59, 1_500_000),
                    (0, 0, 58, 1_000_000),
                    (23, 59, 59, 2_000_000),
                    (24, 0, 0, 0),
                    (0, 60, 0, 0),
                    (0, 0, 60, 0),
                    (255, 255, 255, u32::MAX),
                ] {
                    for offset_seconds in offsets {
                        compare(&MontyDateTime {
                            year,
                            month,
                            day,
                            hour,
                            minute,
                            second,
                            microsecond,
                            offset_seconds,
                            timezone_name: Some("retained-name".into()),
                        });
                    }
                }
            }
        }
    }
}

#[test]
fn boundary_calendar_aliases_keep_equality_hash_and_wire_fields() {
    use std::{collections::hash_map::DefaultHasher, hash::Hasher};
    let first = MontyDateTime {
        year: 2000,
        month: 3,
        day: 1,
        hour: 0,
        minute: 0,
        second: 0,
        microsecond: 123_456,
        offset_seconds: Some(0),
        timezone_name: Some("UTC".into()),
    };
    let alias = MontyDateTime {
        year: 2000,
        month: 2,
        day: 29,
        hour: 23,
        minute: 0,
        offset_seconds: Some(-3_600),
        timezone_name: Some("other-name".into()),
        ..first
    };
    assert_eq!(first, alias);
    let hash = |value: &MontyDateTime| {
        let mut state = DefaultHasher::new();
        value.hash(&mut state);
        state.finish()
    };
    assert_eq!(hash(&first), hash(&alias));
    assert_ne!(
        first,
        MontyDateTime {
            offset_seconds: None,
            timezone_name: None,
            ..first
        }
    );
    let encoded = serde_json::to_string(&alias).unwrap();
    let restored: MontyDateTime = serde_json::from_str(&encoded).unwrap();
    assert_eq!(encoded, serde_json::to_string(&restored).unwrap());
    assert_eq!(hash(&restored), hash(&first));
}
