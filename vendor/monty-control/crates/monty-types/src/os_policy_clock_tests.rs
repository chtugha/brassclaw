//! Actual clock boundary compared with immutable previous-library observations.
#![cfg(test)]
use super::*;
use flate2::read::GzDecoder;
use std::io::{BufRead, BufReader};
#[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
use std::time::{Duration, UNIX_EPOCH};

type Key = (i64, u32, i32);
fn key(value: ClockDateTime) -> Key {
    (value.timestamp(), value.nanosecond(), value.year())
}
#[derive(serde::Deserialize)]
struct OriginalClock {
    seconds: i64,
    nanoseconds: u32,
    value: Option<Key>,
    shifts: Option<Vec<Option<Key>>>,
}
#[test]
fn clock_readings_preserve_range_fraction_leaps_and_checked_whole_second_shifts() {
    let decoded = GzDecoder::new(&include_bytes!("../tests/fixtures/clock-original.jsonl.gz")[..]);
    let mut count = 0;
    for line in BufReader::new(decoded).lines() {
        let row: OriginalClock = serde_json::from_str(&line.unwrap()).unwrap();
        let actual = ClockDateTime::from_timestamp(row.seconds, row.nanoseconds);
        assert_eq!(actual.map(key), row.value, "{}/{}", row.seconds, row.nanoseconds);
        if let Some(actual) = actual {
            let expected = row.shifts.unwrap();
            assert_eq!(expected.len(), 9);
            for (shift, expected) in [
                i64::from(i32::MIN),
                -86_400,
                -86_399,
                -1,
                0,
                1,
                86_399,
                86_400,
                i64::from(i32::MAX),
            ]
            .into_iter()
            .zip(expected)
            {
                assert_eq!(
                    actual.checked_add_seconds(shift).map(key),
                    expected,
                    "{actual:?} shift {shift}"
                );
            }
        } else {
            assert!(row.shifts.is_none());
        }
        count += 1;
    }
    let counts: serde_json::Value =
        serde_json::from_str(include_str!("../tests/fixtures/calendar-original-counts.json")).unwrap();
    assert_eq!(count, counts["clock_rows"].as_u64().unwrap());
    #[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
    {
        #[derive(serde::Deserialize)]
        struct OriginalSystemClock {
            duration_seconds: u64,
            duration_nanos: u32,
            negative: bool,
            value: Key,
        }
        let decoded = GzDecoder::new(&include_bytes!("../tests/fixtures/system-clock-original.jsonl.gz")[..]);
        let mut count = 0;
        for line in BufReader::new(decoded).lines() {
            let row: OriginalSystemClock = serde_json::from_str(&line.unwrap()).unwrap();
            let duration = Duration::new(row.duration_seconds, row.duration_nanos);
            let instant = if row.negative {
                UNIX_EPOCH - duration
            } else {
                UNIX_EPOCH + duration
            };
            assert_eq!(ClockDateTime::from_system_time(instant).map(key), Some(row.value));
            count += 1;
        }
        assert_eq!(count, 6);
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
    use ::time::{Date as CivilDate, Month as CivilMonth, Time as CivilTime, UtcDateTime as CivilFields};
    fn reference_timestamp(seconds: i64, nanos: u32) -> Timestamp {
        Timestamp::new(seconds, i32::try_from(nanos).unwrap_or(0)).unwrap_or(if seconds < 0 {
            Timestamp::MIN
        } else {
            Timestamp::MAX
        })
    }
    fn reference_civil(local: CivilFields, nanos: u32) -> Option<civil::DateTime> {
        civil::DateTime::new(
            i16::try_from(local.year()).ok()?,
            i8::try_from(u8::from(local.month())).ok()?,
            i8::try_from(local.day()).ok()?,
            i8::try_from(local.hour()).ok()?,
            i8::try_from(local.minute()).ok()?,
            i8::try_from(local.second()).ok()?,
            i32::try_from(nanos).ok()?,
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
                    let Ok(date) = CivilDate::from_calendar_date(
                        year,
                        CivilMonth::try_from(u8::try_from(month).unwrap()).unwrap(),
                        day,
                    ) else {
                        continue;
                    };
                    for (hour, minute) in [(0, 0), (1, 30), (2, 30), (12, 0), (23, 59)] {
                        for nanos in [0, 999_999_999, 1_500_000_000] {
                            let local = CivilFields::new(date, CivilTime::from_hms(hour, minute, 59).unwrap());
                            let input = ClockDateTime::from_timestamp(local.unix_timestamp(), nanos).unwrap();
                            let old = zone
                                .zone
                                .to_offset_info(reference_timestamp(local.unix_timestamp(), nanos));
                            let actual = sandbox.at(input);
                            assert_eq!(actual.offset_seconds, old.offset().seconds());
                            assert_eq!(actual.name.as_deref(), Some(old.abbreviation()));
                            let offset = reference_civil(local, nanos).map(|local| {
                                match zone.zone.to_ambiguous_timestamp(local).offset() {
                                    AmbiguousOffset::Unambiguous { offset }
                                    | AmbiguousOffset::Gap { before: offset, .. }
                                    | AmbiguousOffset::Fold { before: offset, .. } => offset.seconds(),
                                }
                            });
                            assert_eq!(sandbox.offset_for_local(input), offset);
                            // Jiff independently resolves the UTC key from the raw
                            // fields and reference offset. A rejected leap/civil
                            // input remains None; no candidate clock-shift helper
                            // computes this expectation.
                            let expected = offset.and_then(|offset| {
                                let seconds = local.unix_timestamp().checked_sub(i64::from(offset))?;
                                // Timestamp reserves room for zone conversion at
                                // its edges; civil arithmetic retains the full
                                // supported last day of year 9999.
                                let utc = reference_civil(local, nanos)?
                                    .checked_sub(jiff::SignedDuration::from_secs(i64::from(offset)))
                                    .ok()?;
                                let year = i32::from(utc.year());
                                (1..=9999).contains(&year).then_some((seconds, nanos, year))
                            });
                            assert_eq!(sandbox.utc_from_local(input).map(key), expected);
                        }
                    }
                }
            }
            let stamp = |month| {
                CivilFields::new(
                    CivilDate::from_calendar_date(year, month, 1).unwrap(),
                    CivilTime::MIDNIGHT,
                )
                .unix_timestamp()
            };
            let january = zone
                .zone
                .to_offset_info(reference_timestamp(stamp(CivilMonth::January), 0));
            let july = zone
                .zone
                .to_offset_info(reference_timestamp(stamp(CivilMonth::July), 0));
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
