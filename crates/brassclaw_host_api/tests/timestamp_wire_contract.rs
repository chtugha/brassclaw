//! Existing public timestamp bytes must survive a temporal dependency migration.
//! These are historical wire contracts, not new limits on application dates.

use brassclaw_host_api::Timestamp;

#[test]
fn timestamp_json_preserves_original_utc_wire_contract() {
    let cases = [
        ("1970-01-01T00:00:00Z", "1970-01-01T00:00:00Z"),
        (
            "1969-12-31T23:59:59.999999999Z",
            "1969-12-31T23:59:59.999999999Z",
        ),
        ("2024-01-02T03:04:05.000000000Z", "2024-01-02T03:04:05Z"),
        ("2024-01-02T03:04:05.1Z", "2024-01-02T03:04:05.100Z"),
        ("2024-01-02T03:04:05.1234Z", "2024-01-02T03:04:05.123400Z"),
        (
            "2024-01-02T03:04:05.1234567Z",
            "2024-01-02T03:04:05.123456700Z",
        ),
        ("2024-01-02T00:15:00+01:30", "2024-01-01T22:45:00Z"),
        ("2024-01-01T23:15:00-01:30", "2024-01-02T00:45:00Z"),
        ("2016-12-31T23:59:60.123Z", "2016-12-31T23:59:60.123Z"),
        ("0000-02-29T00:00:00Z", "0000-02-29T00:00:00Z"),
        ("-0001-01-02T03:04:05Z", "-0001-01-02T03:04:05Z"),
        ("+120000-01-02T03:04:05Z", "+120000-01-02T03:04:05Z"),
        ("-262143-01-01T00:00:00Z", "-262143-01-01T00:00:00Z"),
        (
            "+262142-12-31T23:59:59.999999999Z",
            "+262142-12-31T23:59:59.999999999Z",
        ),
    ];
    for (input, canonical) in cases {
        let original = format!("\"{input}\"");
        let expected = format!("\"{canonical}\"").into_bytes();
        let timestamp: Timestamp = serde_json::from_str(&original).expect(input);
        assert_eq!(serde_json::to_vec(&timestamp).unwrap(), expected, "{input}");
        let restored: Timestamp = serde_json::from_slice(&expected).expect(canonical);
        assert_eq!(restored, timestamp, "{input}");
        assert_eq!(serde_json::to_vec(&restored).unwrap(), expected, "{input}");
    }
}

#[test]
fn timestamp_json_preserves_null_and_invalid_distinctions() {
    assert_eq!(
        serde_json::from_str::<Option<Timestamp>>("null").unwrap(),
        None
    );
    assert_eq!(serde_json::to_vec(&None::<Timestamp>).unwrap(), b"null");
    for invalid in [
        "null",
        "0",
        "[]",
        "{}",
        "\"\"",
        "\"2024-02-30T00:00:00Z\"",
        "\"2024-01-01T00:00:00\"",
        "\"2024-01-01T24:00:00Z\"",
    ] {
        assert!(
            serde_json::from_str::<Timestamp>(invalid).is_err(),
            "{invalid}"
        );
    }
}

#[test]
fn timestamp_json_preserves_existing_relaxed_input_and_canonical_output() {
    // Serde currently uses DateTime::from_str, whose grammar is broader than
    // parse_from_rfc3339. A maintained successor must preserve these actual
    // historical inputs; these examples do not grant new parser leniency.
    let cases = [
        ("2024-1-2t3:4:5z", "2024-01-02T03:04:05Z"),
        ("2024-01-02 03:04:05 UTC", "2024-01-02T03:04:05Z"),
        ("2024-01-02T03:04:05uTc", "2024-01-02T03:04:05Z"),
        ("2024-  1-2T3:  4:5Z", "2024-01-02T03:04:05Z"),
        ("2024-01-02T03:04:05Z \t\n", "2024-01-02T03:04:05Z"),
        ("2024-01-02T03:04:05+0130", "2024-01-02T01:34:05Z"),
        ("2024-01-02T03:04:05+01 30", "2024-01-02T01:34:05Z"),
        ("2024-01-02T03:04:05-0000", "2024-01-02T03:04:05Z"),
        ("2024-01-02T03:04:05+23:59", "2024-01-01T03:05:05Z"),
        (
            "1969-12-31T23:59:59.123456789987Z",
            "1969-12-31T23:59:59.123456789Z",
        ),
        (
            "2015-02-18T23:59:60.234567+0500",
            "2015-02-18T18:59:60.234567Z",
        ),
    ];
    for (input, canonical) in cases {
        let timestamp: Timestamp = serde_json::from_value(serde_json::json!(input)).expect(input);
        let expected = serde_json::to_vec(canonical).unwrap();
        assert_eq!(
            serde_json::to_vec(&timestamp).unwrap(),
            expected,
            "{input:?}"
        );
        let restored: Timestamp = serde_json::from_slice(&expected).expect(canonical);
        assert_eq!(restored, timestamp, "{input:?}");
        assert_eq!(
            serde_json::to_vec(&restored).unwrap(),
            expected,
            "{input:?}"
        );
    }
}

#[test]
fn timestamp_json_keeps_existing_relaxed_grammar_rejections() {
    for input in [
        "120000-01-02T03:04:05Z", // Extended years require an explicit sign.
        "2024-01-02T03:04:05GMT",
        "2024-01-02T03:04:05+24:00",
        "2024-01-02T03:04:05+01:60",
        "2024-01-02T03:04:05+01:30:00",
        "2024-01-02T03:04:05Ztrailing",
        "2024-01-02T03:04:61Z",
        "2024-01-02T03:04Z",
    ] {
        assert!(
            serde_json::from_value::<Timestamp>(serde_json::json!(input)).is_err(),
            "{input}"
        );
    }
}

#[test]
fn timestamp_keeps_relaxed_offset_separators_and_original_range() {
    for (input, expected) in [
        ("2024-01-02T03:04:05−01:30", "2024-01-02T04:34:05Z"),
        ("2024-01-02T03:04:05+01::\u{2003}30", "2024-01-02T01:34:05Z"),
        ("\u{2003}+00002024-1-2T3:4:5Z", "2024-01-02T03:04:05Z"),
        ("+262142-12-31T23:59:60Z", "+262142-12-31T23:59:60Z"),
    ] {
        let value: Timestamp = input.parse().unwrap();
        assert_eq!(serde_json::to_value(value).unwrap(), expected);
    }
    for invalid in [
        "+262143-01-01T00:00:00+23:59",
        "-262144-12-31T23:59:59-23:59",
        "-262143-01-01T00:00:00+00:01",
        "+262142-12-31T23:59:59-00:01",
        "2024-01-02T03:04:05+1:30",
        "2024-01-02T03:04:05+01:3",
        "2024-01-02T03:04:05.Z",
        "2024-01-02T03:04:05,1Z",
    ] {
        assert!(invalid.parse::<Timestamp>().is_err(), "{invalid}");
    }
}

#[test]
fn timestamp_order_keeps_leap_fractions_between_ordinary_seconds() {
    let values: Vec<Timestamp> = [
        "2016-12-31T23:59:59.999999999Z",
        "2016-12-31T23:59:60Z",
        "2016-12-31T23:59:60.000000001Z",
        "2016-12-31T23:59:60.999999999Z",
        "2017-01-01T00:00:00Z",
    ]
    .into_iter()
    .map(|s| s.parse().unwrap())
    .collect();
    assert!(values.windows(2).all(|pair| pair[0] < pair[1]));
    let offset: Timestamp = "2017-01-01T00:59:60.000000001+01:00".parse().unwrap();
    assert_eq!(values[2], offset);
    assert!(Timestamp::from_timestamp(0, 1_000_000_000).is_none());
    assert!(Timestamp::from_timestamp(-1, 2_000_000_000).is_none());
    let leap = Timestamp::from_timestamp(-1, 1_123_456_789).unwrap();
    assert_eq!(
        serde_json::to_value(leap).unwrap(),
        "1969-12-31T23:59:60.123456789Z"
    );
}

#[test]
fn timestamp_unix_units_and_explicit_utc_strings_keep_original_conventions() {
    let before: Timestamp = "1969-12-31T23:59:59.999999999Z".parse().unwrap();
    assert_eq!(before.timestamp(), -1);
    assert_eq!(before.timestamp_millis(), -1);
    assert_eq!(before.timestamp_micros(), -1);
    assert_eq!(before.to_rfc3339(), "1969-12-31T23:59:59.999999999+00:00");
    assert_eq!(before.to_string(), "1969-12-31 23:59:59.999999999 UTC");
    let leap: Timestamp = "2016-12-31T23:59:60.5Z".parse().unwrap();
    assert_eq!(leap.timestamp(), 1_483_228_799);
    assert_eq!(leap.timestamp_millis(), 1_483_228_800_500);
    assert_eq!(leap.timestamp_micros(), 1_483_228_800_500_000);
    assert_eq!(leap.to_rfc3339(), "2016-12-31T23:59:60.500+00:00");
    let extended: Timestamp = "+120000-01-02T03:04:05.123456Z".parse().unwrap();
    assert_eq!(extended.to_rfc3339(), "+120000-01-02T03:04:05.123456+00:00");
}

#[test]
fn fixed_nanosecond_identity_strings_preserve_calendar_and_leap_marker() {
    for (input, expected) in [
        ("2026-01-02T03:04:05Z", "2026-01-02T03:04:05.000000000Z"),
        ("2016-12-31T23:59:60.5Z", "2016-12-31T23:59:60.500000000Z"),
        (
            "-0001-01-01T00:00:00.000000001Z",
            "-0001-01-01T00:00:00.000000001Z",
        ),
        (
            "+262142-12-31T23:59:60Z",
            "+262142-12-31T23:59:60.000000000Z",
        ),
    ] {
        let value: brassclaw_host_api::Timestamp = input.parse().unwrap();
        assert_eq!(value.to_rfc3339_nanos(), expected);
        assert_eq!(value.as_utc().unix_timestamp(), value.timestamp());
        assert_eq!(
            value.as_utc().nanosecond(),
            value.timestamp_subsec_nanos() % 1_000_000_000
        );
    }
}
