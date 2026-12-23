//! Immutable original calendar-key observations, including raw carrier bounds.
#![cfg(test)]
use super::*;
use flate2::read::GzDecoder;
use std::io::{BufRead, BufReader};

#[derive(serde::Deserialize)]
struct OriginalCalendarKey {
    input: (i32, u8, u8, u8, u8, u8, u32),
    offset: Option<i32>,
    local: Option<i64>,
    utc: Option<i64>,
}
#[test]
fn boundary_calendar_keys_preserve_original_gregorian_range_and_offset_arithmetic() {
    let decoded = GzDecoder::new(&include_bytes!("../tests/fixtures/object-calendar-original.jsonl.gz")[..]);
    let mut count = 0;
    for line in BufReader::new(decoded).lines() {
        let row: OriginalCalendarKey = serde_json::from_str(&line.unwrap()).unwrap();
        let (year, month, day, hour, minute, second, microsecond) = row.input;
        let value = MontyDateTime {
            year,
            month,
            day,
            hour,
            minute,
            second,
            microsecond,
            offset_seconds: row.offset,
            timezone_name: Some("retained-name".into()),
        };
        assert_eq!(monty_datetime_local_micros(&value), row.local, "local {value:?}");
        assert_eq!(monty_datetime_utc_micros(&value), row.utc, "UTC {value:?}");
        count += 1;
    }
    assert_eq!(count, 1_330_560);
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
