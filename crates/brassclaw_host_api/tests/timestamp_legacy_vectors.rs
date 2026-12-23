//! Frozen outputs of the actual original implementation, captured by the
//! r2321/r2322 migration oracle. These tests need no abandoned dependency.
use brassclaw_host_api::Timestamp;

fn canonical(value: Timestamp) -> String {
    serde_json::to_string(&value).unwrap()
}

#[test]
fn original_wire_acceptance_and_bytes_survive_the_backing_change() {
    let rows: Vec<(String, Option<String>)> =
        serde_json::from_str(include_str!("fixtures/timestamp-legacy-wire.json")).unwrap();
    assert_eq!(rows.len(), 14_250);
    let mut accepted = 0;
    for (input, expected) in rows {
        let actual = input.parse::<Timestamp>().ok().map(canonical);
        assert_eq!(actual, expected, "{input:?}");
        accepted += usize::from(actual.is_some());
    }
    assert_eq!(accepted, 3_116);
}

#[test]
fn original_checked_leap_arithmetic_and_refusals_survive_the_backing_change() {
    type Row = (String, String, Option<String>, Option<String>);
    let rows: Vec<Row> =
        serde_json::from_str(include_str!("fixtures/timestamp-legacy-arithmetic.json")).unwrap();
    assert_eq!(rows.len(), 315);
    for (input, amount, addition, subtraction) in rows {
        let value: Timestamp = input.parse().unwrap();
        let nanos: i128 = amount.parse().unwrap();
        assert_eq!(
            value.checked_add_nanos(nanos).map(canonical),
            addition,
            "add {input} {nanos}"
        );
        assert_eq!(
            value.checked_sub_nanos(nanos).map(canonical),
            subtraction,
            "subtract {input} {nanos}"
        );
        assert!(value.checked_add_nanos(i128::MIN).is_none());
        assert!(value.checked_add_nanos(i128::MAX).is_none());
        assert!(value.checked_sub_nanos(i128::MIN).is_none());
    }
}

#[test]
fn original_signed_leap_differences_survive_the_backing_change() {
    let rows: Vec<(String, String, String)> =
        serde_json::from_str(include_str!("fixtures/timestamp-legacy-durations.json")).unwrap();
    assert_eq!(rows.len(), 225);
    for (left, right, nanos) in rows {
        let left: Timestamp = left.parse().unwrap();
        let right: Timestamp = right.parse().unwrap();
        let expected = nanos.parse::<i128>().unwrap();
        assert_eq!(
            left.signed_nanos_since(right),
            expected,
            "{left:?} from {right:?}"
        );
        assert_eq!(
            left.signed_duration_since(right).whole_nanoseconds(),
            expected
        );
    }
}

#[test]
fn original_strict_rfc3339_acceptance_remains_distinct_from_serde() {
    let rows: Vec<(String, Option<String>)> = serde_json::from_str(include_str!(
        "fixtures/timestamp-legacy-strict-rfc3339.json"
    ))
    .unwrap();
    assert_eq!(rows.len(), 14_250);
    let mut accepted = 0;
    for (input, expected) in rows {
        let actual = Timestamp::parse_rfc3339(&input).ok().map(canonical);
        assert_eq!(actual, expected, "strict {input:?}");
        accepted += usize::from(actual.is_some());
    }
    assert_eq!(accepted, 192);
}
