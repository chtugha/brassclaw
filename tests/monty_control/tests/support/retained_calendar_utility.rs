//! Actual utility transport compared with immutable original-worker outcomes.
use brassclaw_monty_host::{
    process::ProcessLimits,
    utility::{UtilityRequest, execute},
};
use serde::Deserialize;
use serde_json::Value;
use std::time::Duration;

#[derive(Deserialize)]
struct Original {
    label: String,
    case_count: usize,
    hard_memory_bytes: usize,
    max_frame_bytes: usize,
    request: UtilityRequest,
    output: Value,
}

fn assert_exact_numbers(actual: &Value, original: &Value) {
    match (actual, original) {
        (Value::Number(actual), Value::Number(original)) => {
            // Value equality alone treats positive/negative floating zero alike.
            assert_eq!(actual.to_string(), original.to_string());
        }
        (Value::Array(actual), Value::Array(original)) => {
            for (actual, original) in actual.iter().zip(original) {
                assert_exact_numbers(actual, original);
            }
        }
        (Value::Object(actual), Value::Object(original)) => {
            for (key, actual) in actual {
                assert_exact_numbers(actual, &original[key]);
            }
        }
        _ => {}
    }
}

#[tokio::test]
async fn actual_utility_worker_preserves_original_calendar_values_and_refusals() {
    let mut cases = 0;
    let mut requests = 0;
    for row in include_str!("../fixtures/calendar-worker-original.jsonl").lines() {
        let original: Original = serde_json::from_str(row).unwrap();
        let output = execute(
            super::worker(),
            original.request,
            ProcessLimits {
                hard_memory_bytes: original.hard_memory_bytes,
                max_frame_bytes: original.max_frame_bytes,
                response_timeout: Duration::from_secs(20),
            },
        )
        .await
        .unwrap();
        let output = serde_json::to_value(output).unwrap();
        assert_eq!(output, original.output, "{}", original.label);
        assert_exact_numbers(&output, &original.output);
        assert_eq!(
            output["value"].as_array().unwrap().len(),
            original.case_count
        );
        cases += original.case_count;
        requests += 1;
    }
    assert_eq!(requests, 11);
    assert_eq!(cases, 3657);
}
