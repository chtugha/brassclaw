//! Historical PostgreSQL bytes from the actual original driver. Domain values
//! use Host API; only the owning persistence adapter implements SQL codecs.
use brassclaw_host_api::Timestamp;
use brassclaw_pg::timestamp::PgTimestamp;
use bytes::BytesMut;
use tokio_postgres::types::{FromSql, IsNull, ToSql, Type};

#[test]
fn original_timestamp_binary_precision_range_and_refusals_are_preserved() {
    let rows: Vec<(String, Vec<u8>, Option<String>)> =
        serde_json::from_str(include_str!("fixtures/timestamp-legacy-binary.json")).unwrap();
    assert_eq!(rows.len(), 150);
    let mut refused = Vec::new();
    for (input, expected_bytes, expected_value) in rows {
        let value: Timestamp = input.parse().unwrap();
        let mut bytes = BytesMut::new();
        assert!(matches!(
            PgTimestamp(value)
                .to_sql_checked(&Type::TIMESTAMPTZ, &mut bytes)
                .unwrap(),
            IsNull::No
        ));
        assert_eq!(bytes.as_ref(), expected_bytes, "encode {input}");
        let restored = PgTimestamp::from_sql(&Type::TIMESTAMPTZ, &expected_bytes)
            .ok()
            .map(|value| serde_json::to_string(&value.0).unwrap());
        assert_eq!(restored, expected_value, "decode {input}");
        if restored.is_none() {
            refused.push(input);
        }
    }
    assert_eq!(refused, ["+262142-12-31T23:59:60.5Z"]);
    let ranges: Vec<(i64, Option<String>)> =
        serde_json::from_str(include_str!("fixtures/timestamp-legacy-range.json")).unwrap();
    assert_eq!(ranges.len(), 13);
    for (micros, expected) in ranges {
        let actual = PgTimestamp::from_sql(&Type::TIMESTAMPTZ, &micros.to_be_bytes())
            .ok()
            .map(|value| serde_json::to_string(&value.0).unwrap());
        assert_eq!(actual, expected, "range {micros}");
    }
    for length in (0..=10).filter(|length| *length != 8) {
        assert!(PgTimestamp::from_sql(&Type::TIMESTAMPTZ, &vec![0; length]).is_err());
    }
    let value = PgTimestamp("2000-01-01T00:00:00Z".parse().unwrap());
    for ty in [Type::TEXT, Type::TIMESTAMP, Type::DATE, Type::INT8] {
        assert!(!<PgTimestamp as ToSql>::accepts(&ty));
        assert!(!<PgTimestamp as FromSql>::accepts(&ty));
        assert!(value.to_sql_checked(&ty, &mut BytesMut::new()).is_err());
    }
    assert!(matches!(
        None::<PgTimestamp>
            .to_sql_checked(&Type::TIMESTAMPTZ, &mut BytesMut::new())
            .unwrap(),
        IsNull::Yes
    ));
    assert_eq!(
        <Option<PgTimestamp> as FromSql>::from_sql_null(&Type::TIMESTAMPTZ).unwrap(),
        None
    );
}
