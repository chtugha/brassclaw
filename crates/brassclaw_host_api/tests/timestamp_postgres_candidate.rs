//! Private driver/SQL compatibility prerequisite; public Timestamp is unchanged.
#[path = "support/timestamp_postgres_candidate.rs"]
mod candidate;

use bytes::BytesMut;
use candidate::Timestamp;
use chrono::{DateTime, Utc};
use postgres_types::{FromSql, ToSql, Type};

fn wire<T: ToSql>(value: &T) -> Vec<u8> {
    let mut bytes = BytesMut::new();
    assert!(matches!(
        value
            .to_sql_checked(&Type::TIMESTAMPTZ, &mut bytes)
            .unwrap(),
        postgres_types::IsNull::No
    ));
    bytes.to_vec()
}

fn canonical<T: serde::Serialize>(value: &T) -> String {
    serde_json::to_string(value).unwrap()
}

#[test]
fn postgres_binary_precision_range_and_refusal_match_original_driver() {
    let dates = [
        "-262143-01-01",
        "-004712-01-01",
        "0000-02-29",
        "0001-01-01",
        "1900-03-01",
        "1969-12-31",
        "1970-01-01",
        "1999-12-31",
        "2000-01-01",
        "2000-02-29",
        "2016-12-31",
        "2026-12-13",
        "9999-12-31",
        "+010000-01-01",
        "+262142-12-31",
    ];
    let times = [
        "00:00:00",
        "00:00:00.000000001",
        "00:00:00.000000999",
        "00:00:00.000001",
        "00:00:00.999999999",
        "12:34:56.123456789",
        "12:34:60.000000001",
        "12:34:60.999999999",
        "23:59:59.999999999",
        "23:59:60.5",
    ];
    let mut compared = 0;
    let mut decode_refusals = 0;
    for date in dates {
        for time in times {
            let raw = format!("{date}T{time}Z");
            let original: DateTime<Utc> = raw.parse().unwrap();
            let successor: Timestamp = raw.parse().unwrap();
            assert_eq!(wire(&successor), wire(&original), "{raw}");
            let bytes = wire(&original);
            let old = DateTime::<Utc>::from_sql(&Type::TIMESTAMPTZ, &bytes);
            let new = Timestamp::from_sql(&Type::TIMESTAMPTZ, &bytes);
            assert_eq!(new.is_ok(), old.is_ok(), "decode acceptance {raw}");
            match (new, old) {
                (Ok(new), Ok(old)) => assert_eq!(canonical(&new), canonical(&old), "decode {raw}"),
                (Err(_), Err(_)) => {
                    assert_eq!(raw, "+262142-12-31T23:59:60.5Z");
                    decode_refusals += 1;
                }
                _ => panic!("mismatched decode acceptance: {raw}"),
            }
            compared += 1;
        }
    }
    assert_eq!(decode_refusals, 1);
    println!("matched original decode refusals: {decode_refusals}");
    let min: DateTime<Utc> = "-262143-01-01T00:00:00Z".parse().unwrap();
    let max: DateTime<Utc> = "+262142-12-31T23:59:59.999999Z".parse().unwrap();
    let min = i64::from_be_bytes(wire(&min).try_into().unwrap());
    let max = i64::from_be_bytes(wire(&max).try_into().unwrap());
    let values = [
        i64::MIN,
        i64::MIN + 1,
        min - 1,
        min,
        min + 1,
        -1,
        0,
        1,
        max - 1,
        max,
        max + 1,
        i64::MAX - 1,
        i64::MAX,
    ];
    for value in values {
        let bytes = value.to_be_bytes();
        let old = DateTime::<Utc>::from_sql(&Type::TIMESTAMPTZ, &bytes);
        let new = Timestamp::from_sql(&Type::TIMESTAMPTZ, &bytes);
        assert_eq!(new.is_ok(), old.is_ok(), "range {value}");
        if let (Ok(new), Ok(old)) = (new, old) {
            assert_eq!(canonical(&new), canonical(&old));
        }
    }
    for len in (0..=10).filter(|len| *len != 8) {
        let raw = vec![0; len];
        assert!(DateTime::<Utc>::from_sql(&Type::TIMESTAMPTZ, &raw).is_err());
        assert!(Timestamp::from_sql(&Type::TIMESTAMPTZ, &raw).is_err());
    }
    for ty in [Type::TEXT, Type::TIMESTAMP, Type::DATE, Type::INT8] {
        assert!(!<Timestamp as ToSql>::accepts(&ty));
        assert!(!<Timestamp as FromSql>::accepts(&ty));
        let value: Timestamp = "2000-01-01T00:00:00Z".parse().unwrap();
        assert!(value.to_sql_checked(&ty, &mut BytesMut::new()).is_err());
    }
    // Keep the already-qualified arithmetic/SystemTime helpers meaningfully used
    // in this separate test target, without claiming their full matrix reran.
    let epoch = Timestamp::from_system_time(std::time::UNIX_EPOCH).unwrap();
    assert_eq!(
        epoch.checked_add_nanos(1).unwrap().checked_sub_nanos(1),
        Some(epoch)
    );
    println!(
        "binary comparisons: {compared}; range vectors: 13; malformed lengths: 10; wrong types: 4"
    );
}

#[tokio::test]
async fn actual_postgres_preserves_original_instants_and_historical_rows() {
    let socket = std::env::var("PR3_TIMESTAMP_PG_SOCKET").unwrap();
    assert!(socket.contains("pr3-timestamp-postgres-r1171-"));
    let mut config = tokio_postgres::Config::new();
    config
        .host_path(socket)
        .port(5432)
        .user("runner")
        .dbname("postgres");
    let (client, connection) = config.connect(tokio_postgres::NoTls).await.unwrap();
    let connection = tokio::spawn(connection);
    client.batch_execute("CREATE TEMP TABLE original_timestamp (id integer PRIMARY KEY, original timestamptz NOT NULL, successor timestamptz NOT NULL)").await.unwrap();
    let samples = [
        "0001-01-01T00:00:00Z",
        "1900-03-01T12:34:56.123456789Z",
        "1969-12-31T23:59:59.999999999Z",
        "1970-01-01T00:00:00.000000001Z",
        "1999-12-31T23:59:59.999999999Z",
        "2000-01-01T00:00:00.000000001Z",
        "2000-01-01T00:00:00.000000999Z",
        "2000-01-01T00:00:00.000001001Z",
        "2016-12-31T23:59:60.5Z",
        "2026-12-13T12:34:60.999999999Z",
        "9999-12-31T23:59:59.123456789Z",
        "+262142-12-31T23:59:59.999999Z",
    ];
    for (id, raw) in samples.iter().enumerate() {
        let old: DateTime<Utc> = raw.parse().unwrap();
        let new: Timestamp = raw.parse().unwrap();
        let id = i32::try_from(id).unwrap();
        client
            .execute(
                "INSERT INTO original_timestamp VALUES ($1,$2,$3)",
                &[&id, &old, &new],
            )
            .await
            .unwrap();
        let row = client.query_one("SELECT original, successor, original = successor, pg_catalog.timestamptz_send(original), pg_catalog.timestamptz_send(successor) FROM original_timestamp WHERE id = $1", &[&id]).await.unwrap();
        let actual_old: DateTime<Utc> = row.get(0);
        let actual_new: Timestamp = row.get(1);
        assert!(row.get::<_, bool>(2));
        assert_eq!(row.get::<_, Vec<u8>>(3), row.get::<_, Vec<u8>>(4));
        assert_eq!(canonical(&actual_new), canonical(&actual_old));
        let from_old: Timestamp = row.get(0);
        assert_eq!(canonical(&from_old), canonical(&actual_old));
        // Rewriting the successor must leave the historical original untouched.
        client
            .execute(
                "UPDATE original_timestamp SET successor = $2 WHERE id = $1",
                &[&id, &from_old],
            )
            .await
            .unwrap();
        let after = client.query_one("SELECT pg_catalog.timestamptz_send(original), original = successor FROM original_timestamp WHERE id = $1", &[&id]).await.unwrap();
        assert_eq!(after.get::<_, Vec<u8>>(0), wire(&old));
        assert!(after.get::<_, bool>(1));
    }
    for raw in ["-262143-01-01T00:00:00Z", "-004713-01-01T00:00:00Z"] {
        let old: DateTime<Utc> = raw.parse().unwrap();
        let new: Timestamp = raw.parse().unwrap();
        let old_error = client
            .query_one("SELECT $1::timestamptz", &[&old])
            .await
            .unwrap_err();
        let new_error = client
            .query_one("SELECT $1::timestamptz", &[&new])
            .await
            .unwrap_err();
        assert_eq!(new_error.code(), old_error.code());
        assert_eq!(new_error.code().unwrap().code(), "22008");
    }
    drop(client);
    connection.await.unwrap().unwrap();
    println!(
        "actual PostgreSQL comparisons: 12; historical rows preserved: 12; server range refusals: 2"
    );
}
