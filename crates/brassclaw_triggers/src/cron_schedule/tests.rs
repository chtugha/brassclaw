use super::*;
use serde::Deserialize;

#[test]
fn legacy_grammar_acceptance_and_all_selected_ordinals_match() {
    #[derive(Deserialize)]
    struct Row {
        expression: String,
        expanded: Option<String>,
    }
    let rows: Vec<Row> = serde_json::from_str(include_str!(
        "../../tests/fixtures/cron-legacy-grammar.json"
    ))
    .unwrap();
    assert_eq!(rows.len(), 539);
    for row in rows {
        let actual = grammar::expand_normalized(&row.expression);
        assert_eq!(actual, row.expanded, "{}", row.expression);
        if let Some(expected) = row.expanded {
            assert!(
                CronParser::builder()
                    .seconds(Seconds::Required)
                    .year(Year::Required)
                    .alternative_weekdays(true)
                    .dom_and_dow(true)
                    .build()
                    .parse(&expected)
                    .is_ok(),
                "canonical parser: {}",
                row.expression
            );
        }
    }
}

#[test]
fn actual_trigger_search_preserves_slots_fractions_leaps_and_finite_years() {
    #[derive(Deserialize)]
    struct Row {
        expression: String,
        after: Timestamp,
        expected: Option<Timestamp>,
    }
    let rows: Vec<Row> =
        serde_json::from_str(include_str!("../../tests/fixtures/cron-legacy-search.json")).unwrap();
    assert_eq!(rows.len(), 3643);
    for row in rows {
        let actual = Schedule::parse(&row.expression)
            .unwrap()
            .next_after(row.after);
        assert_eq!(
            actual, row.expected,
            "{} after {}",
            row.expression, row.after
        );
        if let Some(next) = actual {
            assert!(next > row.after);
        }
    }
}

#[test]
fn invalid_schedule_reason_preserves_the_original_parser_contract() {
    #[derive(Deserialize)]
    struct Row {
        normalized: String,
        reason: String,
    }
    let rows: Vec<Row> =
        serde_json::from_str(include_str!("../../tests/fixtures/cron-legacy-errors.json")).unwrap();
    assert_eq!(rows.len(), 4);
    // The oracle stores raw parser inputs. Preserve the existing public
    // five-field call separately: its normalization supplies seconds=0 before
    // the cadence gate, unlike a raw seven-field expression starting with x.
    let original_inputs = [
        "x * * * *",
        "0 0 0 * 99 * *",
        "0 0 0 * * MON/2 *",
        "0 0 0 * * * 2101",
    ];
    for (row, input) in rows.into_iter().zip(original_inputs) {
        assert!(Schedule::parse(&row.normalized).is_none());
        let current = crate::TriggerSchedule::cron(input).unwrap_err();
        let crate::TriggerError::InvalidSchedule { reason } = current else {
            panic!("wrong error classification")
        };
        assert_eq!(reason, row.reason, "{}", row.normalized);
    }
}

#[test]
fn original_five_field_invalid_input_keeps_the_same_reason() {
    let error = crate::TriggerSchedule::cron("x * * * *").unwrap_err();
    let crate::TriggerError::InvalidSchedule { reason } = error else {
        panic!("wrong error classification")
    };
    assert_eq!(
        reason,
        "invalid cron expression: Invalid expression: Invalid cron expression."
    );
}
