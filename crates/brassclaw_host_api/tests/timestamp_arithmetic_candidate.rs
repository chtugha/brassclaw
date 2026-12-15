//! Private differential prerequisite; no public alias, clock or database cutover.
#[path = "support/timestamp_arithmetic_candidate.rs"]
mod candidate;
use candidate::Timestamp;
use chrono::{DateTime, TimeDelta, Utc};
use std::time::{Duration, UNIX_EPOCH};

const INSTANTS: &[&str] = &[
    "-262143-01-01T00:00:00Z",
    "-0001-12-31T23:59:59.999999999Z",
    "0000-01-01T00:00:00Z",
    "1969-12-31T23:59:59.999999999Z",
    "1970-01-01T00:00:00Z",
    "2015-06-30T23:59:59.999999999Z",
    "2015-06-30T23:59:60Z",
    "2015-06-30T23:59:60.500000001Z",
    "2015-07-01T00:00:00Z",
    "2015-07-01T00:00:00.500000001Z",
    "2026-03-29T01:59:60.999999999Z",
    "2026-03-29T02:00:00Z",
    "2026-03-29T02:00:60.000000001Z",
    "2026-03-29T02:01:00Z",
    "+262142-12-31T23:59:59.999999999Z",
];

fn nanos(delta: TimeDelta) -> i128 {
    i128::from(delta.num_seconds()) * 1_000_000_000 + i128::from(delta.subsec_nanos())
}
fn wire<T: serde::Serialize>(value: T) -> String {
    serde_json::to_string(&value).unwrap()
}

#[test]
fn original_leap_arithmetic_and_duration_boundaries_are_preserved() {
    let deltas = [
        TimeDelta::zero(),
        TimeDelta::nanoseconds(1),
        TimeDelta::nanoseconds(-1),
        TimeDelta::nanoseconds(999_999_999),
        TimeDelta::nanoseconds(-999_999_999),
        TimeDelta::milliseconds(500),
        TimeDelta::milliseconds(-500),
        TimeDelta::milliseconds(1_500),
        TimeDelta::milliseconds(-1_500),
        TimeDelta::seconds(1),
        TimeDelta::seconds(-1),
        TimeDelta::seconds(59),
        TimeDelta::seconds(-59),
        TimeDelta::seconds(60),
        TimeDelta::seconds(-60),
        TimeDelta::hours(24),
        TimeDelta::hours(-24),
        TimeDelta::days(366),
        TimeDelta::days(-366),
        TimeDelta::MAX,
        TimeDelta::MIN,
    ];
    let mut additions = 0;
    let mut differences = 0;
    for raw in INSTANTS {
        let original: DateTime<Utc> = raw.parse().unwrap();
        let candidate: Timestamp = raw.parse().unwrap();
        assert_eq!(wire(candidate), wire(original), "initial {raw}");
        for delta in deltas {
            let amount = nanos(delta);
            assert_eq!(
                candidate.checked_add_nanos(amount).map(wire),
                original.checked_add_signed(delta).map(wire),
                "add {raw} {delta}"
            );
            assert_eq!(
                candidate.checked_sub_nanos(amount).map(wire),
                original.checked_sub_signed(delta).map(wire),
                "subtract {raw} {delta}"
            );
            additions += 2;
        }
        assert!(candidate.checked_add_nanos(i128::MAX).is_none());
        assert!(candidate.checked_add_nanos(i128::MIN).is_none());
        assert!(candidate.checked_sub_nanos(i128::MIN).is_none());
        for other in INSTANTS {
            let old_other: DateTime<Utc> = other.parse().unwrap();
            let new_other: Timestamp = other.parse().unwrap();
            assert_eq!(
                candidate.signed_nanos_since(new_other),
                nanos(original.signed_duration_since(old_other)),
                "difference {raw} from {other}"
            );
            differences += 1;
        }
    }
    assert_eq!(additions, 630);
    assert_eq!(differences, 225);
    println!(
        "actual differential arithmetic: {additions} checked add/subtract; {differences} signed durations; 45 extreme-i128 refusals"
    );
}

#[test]
fn system_clock_conversion_preserves_negative_epoch_and_original_range() {
    let mut compared = 0;
    for seconds in [0, 1, 86_400, 2_147_483_648, 253_402_300_799] {
        for fraction in [0, 1, 500_000_001, 999_999_999] {
            let delta = Duration::new(seconds, fraction);
            for value in [UNIX_EPOCH.checked_add(delta), UNIX_EPOCH.checked_sub(delta)] {
                let value = value.expect("Linux SystemTime must cover this admitted range");
                let original = DateTime::<Utc>::from(value);
                assert_eq!(
                    Timestamp::from_system_time(value).map(wire),
                    Some(wire(original))
                );
                compared += 1;
            }
        }
    }
    for raw in [INSTANTS[0], INSTANTS[INSTANTS.len() - 1]] {
        let old: DateTime<Utc> = raw.parse().unwrap();
        let value: std::time::SystemTime = old.into();
        assert_eq!(
            Timestamp::from_system_time(value).map(wire),
            Some(wire(old))
        );
        let outside = if old.timestamp() < 0 {
            value.checked_sub(Duration::from_nanos(1))
        } else {
            value.checked_add(Duration::from_nanos(1))
        }
        .expect("Linux SystemTime supports the adjacent instant");
        assert!(Timestamp::from_system_time(outside).is_none());
        compared += 1;
    }
    assert_eq!(compared, 42);
    println!(
        "actual SystemTime conversions: {compared}; two adjacent out-of-range instants refused"
    );
}
