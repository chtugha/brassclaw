//! Temporary legacy oracle during the connected migration. Freeze its actual
//! original outputs before removing the development-only Chrono dependency.
//! It is never a runtime adapter or an advisory exception.
use brassclaw_host_api::Timestamp;
use brassclaw_pg::timestamp::PgTimestamp;
use bytes::BytesMut;
use chrono::{DateTime, TimeDelta, Utc};
use std::time::{Duration, UNIX_EPOCH};
use tokio_postgres::types::{FromSql, IsNull, ToSql, Type};

fn freeze(name: &str, value: &impl serde::Serialize) {
    if let Ok(directory) = std::env::var("PR3_TIMESTAMP_GOLDEN_DIR") {
        let directory = std::path::Path::new(&directory);
        assert_eq!(directory.file_name().unwrap(), "golden");
        assert!(
            directory
                .parent()
                .unwrap()
                .ends_with("pr3-timestamp-pg-r2321")
        );
        let path = directory.join(name);
        assert!(!path.exists());
        std::fs::write(path, serde_json::to_vec(value).unwrap()).unwrap();
    }
}

type Original = chrono::DateTime<chrono::Utc>;

#[test]
fn maintained_candidate_matches_original_acceptance_and_bytes() {
    let mut frozen = Vec::new();
    let mut total = 0;
    let mut accepted = 0;
    for date in [
        "2024-01-02",
        "2024-  1-2",
        "2024-1-2",
        "2024-02-29",
        "2023-02-29",
        "0000-02-29",
        "-0001-01-02",
        "+120000-01-02",
        "120000-01-02",
        "-262143-01-01",
        "+262142-12-31",
        "+262143-01-01",
        "1-1-1",
        "+00001-1-1",
        " 2024-01-02",
    ] {
        for clock in [
            "T03:04:05",
            "t3:4:5",
            " 03:04:05",
            "T3:  4:5",
            "T23:59:60",
            "T00:00:60",
            "T24:00:00",
            "T03:60:05",
            "T03:04:61",
            "T03:04",
        ] {
            for fraction in ["", ".0", ".1", ".123456789987", "."] {
                for zone in [
                    "Z",
                    "z",
                    "UTC",
                    " uTc",
                    "+00:00",
                    "+2359",
                    "-2359",
                    "−01:30",
                    "+01 30",
                    "+01::30",
                    "+1:30",
                    "+01:3",
                    "+24:00",
                    "+01:60",
                    "+01:30:00",
                    "GMT",
                    "",
                    "Z \t\n",
                    "Ztrailing",
                ] {
                    let input = format!("{date}{clock}{fraction}{zone}");
                    let json = serde_json::json!(input);
                    let old = serde_json::from_value::<Original>(json.clone());
                    let new = serde_json::from_value::<Timestamp>(json);
                    assert_eq!(old.is_ok(), new.is_ok(), "acceptance {input:?}");
                    frozen.push(serde_json::json!([
                        input,
                        old.as_ref()
                            .ok()
                            .map(|value| serde_json::to_string(value).unwrap())
                    ]));
                    if let (Ok(old), Ok(new)) = (old, new) {
                        assert_eq!(
                            serde_json::to_vec(&old).unwrap(),
                            serde_json::to_vec(&new).unwrap(),
                            "bytes {input:?}"
                        );
                        accepted += 1;
                    }
                    total += 1;
                }
            }
        }
    }
    freeze("wire.json", &frozen);
    assert_eq!(total, 14_250);
    assert!(accepted > 1000);
    println!("Actual original/candidate comparisons: {total}; accepted: {accepted}");
}

#[test]
fn maintained_candidate_keeps_original_leap_second_ordering() {
    let inputs = [
        "2016-12-31T23:59:59.999999999Z",
        "2016-12-31T23:59:60Z",
        "2016-12-31T23:59:60.5Z",
        "2017-01-01T00:00:00Z",
        "1969-12-31T23:59:59.999999999Z",
        "1970-01-01T00:00:00Z",
    ];
    for left in inputs {
        for right in inputs {
            let a = serde_json::from_value::<Original>(serde_json::json!(left)).unwrap();
            let b = serde_json::from_value::<Original>(serde_json::json!(right)).unwrap();
            let c = serde_json::from_value::<Timestamp>(serde_json::json!(left)).unwrap();
            let d = serde_json::from_value::<Timestamp>(serde_json::json!(right)).unwrap();
            assert_eq!(a.cmp(&b), c.cmp(&d), "{left} versus {right}");
        }
    }
}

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
    let mut add_rows = Vec::new();
    let mut duration_rows = Vec::new();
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
            add_rows.push(serde_json::json!([
                raw,
                amount.to_string(),
                original.checked_add_signed(delta).map(wire),
                original.checked_sub_signed(delta).map(wire)
            ]));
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
            duration_rows.push(serde_json::json!([
                raw,
                other,
                nanos(original.signed_duration_since(old_other)).to_string()
            ]));
            differences += 1;
        }
    }
    freeze("arithmetic.json", &add_rows);
    freeze("durations.json", &duration_rows);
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
                    brassclaw_host_api::checked_timestamp_from_system_time(value).map(wire),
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
            brassclaw_host_api::checked_timestamp_from_system_time(value).map(wire),
            Some(wire(old))
        );
        let outside = if old.timestamp() < 0 {
            value.checked_sub(Duration::from_nanos(1))
        } else {
            value.checked_add(Duration::from_nanos(1))
        }
        .expect("Linux SystemTime supports the adjacent instant");
        assert!(brassclaw_host_api::checked_timestamp_from_system_time(outside).is_none());
        compared += 1;
    }
    assert_eq!(compared, 42);
    println!(
        "actual SystemTime conversions: {compared}; two adjacent out-of-range instants refused"
    );
}

fn sql_wire<T: ToSql>(value: &T) -> Vec<u8> {
    let mut bytes = BytesMut::new();
    assert!(matches!(
        value
            .to_sql_checked(&Type::TIMESTAMPTZ, &mut bytes)
            .unwrap(),
        IsNull::No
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
    let mut frozen = Vec::new();
    let mut range_rows = Vec::new();
    let mut compared = 0;
    let mut decode_refusals = 0;
    for date in dates {
        for time in times {
            let raw = format!("{date}T{time}Z");
            let original: DateTime<Utc> = raw.parse().unwrap();
            let successor: Timestamp = raw.parse().unwrap();
            assert_eq!(
                sql_wire(&PgTimestamp(successor)),
                sql_wire(&original),
                "{raw}"
            );
            let bytes = sql_wire(&original);
            let old = DateTime::<Utc>::from_sql(&Type::TIMESTAMPTZ, &bytes);
            let new = PgTimestamp::from_sql(&Type::TIMESTAMPTZ, &bytes).map(|value| value.0);
            assert_eq!(new.is_ok(), old.is_ok(), "decode acceptance {raw}");
            frozen.push(serde_json::json!([
                raw,
                bytes,
                old.as_ref().ok().map(canonical)
            ]));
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
    let min = i64::from_be_bytes(sql_wire(&min).try_into().unwrap());
    let max = i64::from_be_bytes(sql_wire(&max).try_into().unwrap());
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
        let new = PgTimestamp::from_sql(&Type::TIMESTAMPTZ, &bytes).map(|value| value.0);
        assert_eq!(new.is_ok(), old.is_ok(), "range {value}");
        range_rows.push(serde_json::json!([value, old.as_ref().ok().map(canonical)]));
        if let (Ok(new), Ok(old)) = (new, old) {
            assert_eq!(canonical(&new), canonical(&old));
        }
    }
    for len in (0..=10).filter(|len| *len != 8) {
        let raw = vec![0; len];
        assert!(DateTime::<Utc>::from_sql(&Type::TIMESTAMPTZ, &raw).is_err());
        assert!(PgTimestamp::from_sql(&Type::TIMESTAMPTZ, &raw).is_err());
    }
    for ty in [Type::TEXT, Type::TIMESTAMP, Type::DATE, Type::INT8] {
        assert!(!<PgTimestamp as ToSql>::accepts(&ty));
        assert!(!<PgTimestamp as FromSql>::accepts(&ty));
        let value: Timestamp = "2000-01-01T00:00:00Z".parse().unwrap();
        assert!(
            PgTimestamp(value)
                .to_sql_checked(&ty, &mut BytesMut::new())
                .is_err()
        );
    }
    freeze("postgres-binary.json", &frozen);
    freeze("postgres-range.json", &range_rows);
    // Keep the already-qualified arithmetic/SystemTime helpers meaningfully used
    // in this separate test target, without claiming their full matrix reran.
    let epoch =
        brassclaw_host_api::checked_timestamp_from_system_time(std::time::UNIX_EPOCH).unwrap();
    assert_eq!(
        epoch.checked_add_nanos(1).unwrap().checked_sub_nanos(1),
        Some(epoch)
    );
    println!(
        "binary comparisons: {compared}; range vectors: 13; malformed lengths: 10; wrong types: 4"
    );
}

#[cfg(feature = "integration")]
#[tokio::test]
async fn actual_postgres_preserves_original_instants_and_historical_rows() {
    let socket = std::env::var("PR3_TIMESTAMP_PG_SOCKET").unwrap();
    assert!(socket.contains("pr3-timestamp-pg-r2321-"));
    let mut config = tokio_postgres::Config::new();
    config
        .host_path(socket)
        .port(5432)
        .user("codex_timestamp")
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
                &[&id, &old, &PgTimestamp(new)],
            )
            .await
            .unwrap();
        let row = client.query_one("SELECT original, successor, original = successor, pg_catalog.timestamptz_send(original), pg_catalog.timestamptz_send(successor) FROM original_timestamp WHERE id = $1", &[&id]).await.unwrap();
        let actual_old: DateTime<Utc> = row.get(0);
        let actual_new = row.get::<_, PgTimestamp>(1).0;
        assert!(row.get::<_, bool>(2));
        assert_eq!(row.get::<_, Vec<u8>>(3), row.get::<_, Vec<u8>>(4));
        assert_eq!(canonical(&actual_new), canonical(&actual_old));
        let from_old = row.get::<_, PgTimestamp>(0).0;
        assert_eq!(canonical(&from_old), canonical(&actual_old));
        // Rewriting the successor must leave the historical original untouched.
        client
            .execute(
                "UPDATE original_timestamp SET successor = $2 WHERE id = $1",
                &[&id, &PgTimestamp(from_old)],
            )
            .await
            .unwrap();
        let after = client.query_one("SELECT pg_catalog.timestamptz_send(original), original = successor FROM original_timestamp WHERE id = $1", &[&id]).await.unwrap();
        assert_eq!(after.get::<_, Vec<u8>>(0), sql_wire(&old));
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
            .query_one("SELECT $1::timestamptz", &[&PgTimestamp(new)])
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
