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
