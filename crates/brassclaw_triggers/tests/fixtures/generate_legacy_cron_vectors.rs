//! One-shot original cron 0.13 oracle. Retain generated data after migration.
use chrono::{TimeZone, Timelike, Utc};
use cron::{Schedule, TimeUnitSpec};
use serde_json::json;
use std::{path::PathBuf, str::FromStr};
#[test]
fn freeze_original_cron_contract() {
    let out =
        PathBuf::from(std::env::var_os("BRASSCLAW_CRON_ORACLE_OUT").expect("dedicated output"));
    assert!(out.is_dir());
    let mut grammar = Vec::new();
    let values = [
        "*",
        "?",
        "0",
        "00",
        "1",
        "7",
        "12",
        "23",
        "31",
        "59",
        "60",
        "1970",
        "2100",
        "2101",
        "1969",
        "1,3",
        ",1",
        "1,",
        "1,,3",
        "*/*",
        "*/0",
        "*/1",
        "*/2",
        "*/7",
        "*/12",
        "*/60",
        "*/2100",
        "*/2101",
        "1/2",
        "0/2",
        "/2",
        "1-3",
        "3-1",
        "0-3",
        "1-7/2",
        "1-1/2",
        "1-3/0",
        "1-3/99",
        "1-3/2/3",
        "1-3-4",
        "+1",
        "-1",
        "1.0",
        "L",
        "1W",
        "5#2",
        "+MON",
        "MON",
        "Mon",
        "monday",
        "TUES",
        "THURS",
        "SUNDAY",
        "SATURDAY",
        "MON-FRI",
        "FRI-MON",
        "MON/2",
        "MON-FRI/2",
        "MON,FRI",
        "1-FRI",
        "MON-7",
        "JAN",
        "January",
        "JAN-MAR",
        "DEC-JAN",
        "JAN/2",
        "JAN-MAR/2",
        "JAN,DEC",
        "1-MAR",
        "JAN-12",
        "?/?",
        "?/2",
        "?,1",
        "*,1",
        "*/2,3",
        "@daily",
        "999999999999999999999999",
    ];

    for position in 0..7 {
        for value in values {
            let mut fields = ["0", "*", "*", "*", "*", "*", "*"];
            fields[position] = value;
            let expression = fields.join(" ");
            let expanded = Schedule::from_str(&expression).ok().map(|old| {
                fn field(value: &impl TimeUnitSpec) -> String {
                    value
                        .iter()
                        .map(|n| n.to_string())
                        .collect::<Vec<_>>()
                        .join(",")
                }
                [
                    field(old.seconds()),
                    field(old.minutes()),
                    field(old.hours()),
                    field(old.days_of_month()),
                    field(old.months()),
                    field(old.days_of_week()),
                    field(old.years()),
                ]
                .join(" ")
            });
            grammar.push(json!({"expression":expression,"expanded":expanded}));
        }
    }
    std::fs::write(
        out.join("cron-legacy-grammar.json"),
        serde_json::to_vec(&grammar).unwrap(),
    )
    .unwrap();
    let mut searches = Vec::new();
    let expressions = [
        "0 * * * * * *",
        "0 */15 * * * * *",
        "0 0 0 1 * * *",
        "0 30 9 * * MON-FRI *",
        "0 0 0 29 FEB * *",
        "0 0 0 31 * * *",
        "0 0 0 13 * FRI *",
        "0 0 0 * * SUN *",
        "0 0 0 * * 7 *",
        "0 0 0 1 JAN * 1970",
        "0 0 0 1 JAN * 2100",
        "0 59 23 31 DEC * 2100",
        "0 0 12 1,15 JAN-MAR MON,WED,FRI 2024-2030/2",
        "0 0 0 30 FEB * *",
    ];

    for expression in expressions {
        let old = Schedule::from_str(expression).unwrap();
        for year in [
            -1, 0, 1, 1969, 1970, 1999, 2000, 2024, 2026, 2028, 2099, 2100, 2101,
        ] {
            for (month, day, hour, minute, second, nanos) in [
                (1, 1, 0, 0, 0, 0),
                (2, 28, 23, 59, 59, 999_999_999),
                (12, 31, 23, 59, 0, 0),
                (12, 31, 23, 59, 59, 0),
                (6, 13, 9, 29, 59, 1),
                (6, 13, 9, 29, 59, 1_500_000_000),
                (12, 31, 23, 59, 59, 1_500_000_000),
            ] {
                let mut after = Utc
                    .with_ymd_and_hms(year, month, day, hour, minute, second)
                    .unwrap()
                    .with_nanosecond(nanos)
                    .unwrap();
                for _ in 0..4 {
                    let expected = old.after(&after).next();
                    searches
                        .push(json!({"expression":expression,"after":after,"expected":expected}));
                    if let Some(next) = expected {
                        assert!(next > after);
                        after = next;
                    } else {
                        break;
                    }
                }
            }
        }
    }
    assert!(searches.len() > 3000);
    std::fs::write(
        out.join("cron-legacy-search.json"),
        serde_json::to_vec(&searches).unwrap(),
    )
    .unwrap();
    let errors=["x * * * * * *","0 0 0 * 99 * *","0 0 0 * * MON/2 *","0 0 0 * * * 2101"]
 .into_iter().map(|expression| json!({"normalized":expression,"reason":format!("invalid cron expression: {}",Schedule::from_str(expression).unwrap_err())})).collect::<Vec<_>>();
    std::fs::write(
        out.join("cron-legacy-errors.json"),
        serde_json::to_vec(&errors).unwrap(),
    )
    .unwrap();
    println!(
        "ORIGINAL_CRON_GRAMMAR={}; ORIGINAL_CRON_SEARCH={}; ORIGINAL_CRON_ERRORS={}",
        grammar.len(),
        searches.len(),
        errors.len()
    );
}

#[test]
fn freeze_original_strict_rfc3339_contract() {
    let out =
        PathBuf::from(std::env::var_os("BRASSCLAW_CRON_ORACLE_OUT").expect("dedicated output"));
    let inputs: Vec<(String, Option<String>)> = serde_json::from_str(include_str!(
        "../../brassclaw_host_api/tests/fixtures/timestamp-legacy-wire.json"
    ))
    .unwrap();
    let rows = inputs
        .into_iter()
        .map(|(input, _)| {
            let expected = chrono::DateTime::parse_from_rfc3339(&input)
                .ok()
                .map(|value| serde_json::to_string(&value.with_timezone(&Utc)).unwrap());
            (input, expected)
        })
        .collect::<Vec<_>>();
    assert_eq!(rows.len(), 14_250);
    println!(
        "ORIGINAL_STRICT_RFC3339={} ACCEPTED={}",
        rows.len(),
        rows.iter().filter(|(_, value)| value.is_some()).count()
    );
    std::fs::write(
        out.join("timestamp-legacy-strict-rfc3339.json"),
        serde_json::to_vec(&rows).unwrap(),
    )
    .unwrap();
}
