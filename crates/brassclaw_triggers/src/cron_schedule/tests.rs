use super::*;
use chrono::{TimeZone, Timelike};
use cron::{Schedule as LegacySchedule, TimeUnitSpec};
use std::str::FromStr;
#[test]
fn legacy_grammar_acceptance_and_all_selected_ordinals_match() {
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
    let mut checked = 0;
    for field in 0..7 {
        for value in values {
            let mut fields = ["0", "*", "*", "*", "*", "*", "*"];
            fields[field] = value;
            let expression = fields.join(" ");
            let old = LegacySchedule::from_str(&expression).ok();
            let new = grammar::expand_normalized(&expression);
            assert_eq!(new.is_some(), old.is_some(), "{expression}");
            if let Some(old) = old {
                fn field(value: &impl TimeUnitSpec) -> String {
                    value
                        .iter()
                        .map(|n| n.to_string())
                        .collect::<Vec<_>>()
                        .join(",")
                }
                let expected = [
                    field(old.seconds()),
                    field(old.minutes()),
                    field(old.hours()),
                    field(old.days_of_month()),
                    field(old.months()),
                    field(old.days_of_week()),
                    field(old.years()),
                ]
                .join(" ");
                assert_eq!(new.as_deref(), Some(expected.as_str()), "{expression}");
                let parsed = CronParser::builder()
                    .seconds(Seconds::Required)
                    .year(Year::Required)
                    .alternative_weekdays(true)
                    .dom_and_dow(true)
                    .build()
                    .parse(&expected);
                assert!(parsed.is_ok(), "canonical parser: {expression}");
            }
            checked += 1;
        }
    }
    println!(
        "LEGACY_GRAMMAR_COMPARISONS={checked}; exact acceptance and all seven ordinal selections"
    );
}

#[test]
fn actual_trigger_search_preserves_slots_fractions_leaps_and_finite_years() {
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
    let mut comparisons = 0;
    for expression in expressions {
        let old = LegacySchedule::from_str(expression).unwrap();
        let new = Schedule::parse(expression).unwrap();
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
                    let actual = new.next_after(after);
                    assert_eq!(actual, expected, "{expression} after {after}");
                    comparisons += 1;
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
    assert!(comparisons > 3000);
    println!("ACTUAL_TRIGGER_SEARCH_COMPARISONS={comparisons}");
}

#[test]
fn invalid_schedule_reason_preserves_the_original_parser_contract() {
    for expression in [
        "x * * * *",
        "0 0 0 * 99 * *",
        "0 0 0 * * MON/2 *",
        "0 0 0 * * * 2101",
    ] {
        let normalized = crate::normalize_cron_expression(expression).unwrap();
        let original = LegacySchedule::from_str(&normalized).unwrap_err();
        let current = crate::TriggerSchedule::cron(expression).unwrap_err();
        let crate::TriggerError::InvalidSchedule { reason } = current else {
            panic!("wrong error classification")
        };
        assert_eq!(reason, format!("invalid cron expression: {original}"));
    }
}
