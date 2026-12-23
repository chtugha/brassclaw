use brassclaw_host_api::Timestamp;

#[test]
fn local_offset_fields_preserve_original_non_minute_leap_observations() {
    // Frozen actual original Time Tool: Europe/Paris on 1900-01-01 has
    // +00:09:21. Local 00:00:60.125 retains its oversized fraction after
    // conversion, rather than consuming it as an elapsed leap second.
    // r2399 original-vectors.log: odd-offset-local-leap and case 179 (diff).
    let local_seconds = -2_208_988_741;
    let utc =
        Timestamp::from_local_timestamp_fields(local_seconds, 1_125_000_000, 9 * 60 + 21).unwrap();
    assert_eq!(utc.timestamp(), -2_208_989_302);
    assert_eq!(utc.timestamp_subsec_nanos(), 1_125_000_000);
    assert_eq!(utc.as_utc().second(), 38);
    assert_eq!(utc.as_utc().nanosecond(), 125_000_000);
    assert_eq!(utc.to_rfc3339(), "1899-12-31T23:51:39.125+00:00");
    assert_eq!(utc.timestamp_millis(), -2_208_989_300_875);
    assert!(Timestamp::from_timestamp(utc.timestamp(), utc.timestamp_subsec_nanos()).is_none());

    let ordinary: Timestamp = "1899-12-31T23:51:39.125Z".parse().unwrap();
    assert_eq!(ordinary.signed_duration_since(utc).whole_seconds(), 1);
    assert_ne!(ordinary, utc);
    assert_eq!(ordinary.timestamp_millis(), utc.timestamp_millis());
    assert_eq!(
        Timestamp::from_local_timestamp_fields(local_seconds, 1_125_000_000, 0),
        Timestamp::from_timestamp(local_seconds, 1_125_000_000)
    );
}

#[test]
fn local_offset_fields_check_both_calendars_and_the_original_fixed_offset_range() {
    let maximum: Timestamp = "+262142-12-31T23:59:59.999999999Z".parse().unwrap();
    let minimum: Timestamp = "-262143-01-01T00:00:00Z".parse().unwrap();
    assert!(
        Timestamp::from_local_timestamp_fields(
            maximum.timestamp(),
            maximum.timestamp_subsec_nanos(),
            -1,
        )
        .is_none()
    );
    assert!(Timestamp::from_local_timestamp_fields(minimum.timestamp(), 0, 1).is_none());
    // An out-of-range local date cannot become admissible merely because its
    // shifted UTC fields would lie inside the range.
    assert!(Timestamp::from_local_timestamp_fields(maximum.timestamp() + 1, 0, 1).is_none());
    for offset in [-86_400, 86_400, i32::MIN, i32::MAX] {
        assert!(Timestamp::from_local_timestamp_fields(0, 0, offset).is_none());
    }
    assert!(Timestamp::from_local_timestamp_fields(0, 2_000_000_000, 0).is_none());
    assert_eq!(
        Timestamp::from_local_timestamp_fields(-1, 500_000_000, -30),
        Timestamp::from_timestamp(29, 500_000_000)
    );
}
