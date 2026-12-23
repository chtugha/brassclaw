//! Frozen actual original primitive observations, without the old dependency.
use super::dispatch;
use serde_json::{Value, json};
use std::io::{BufRead, BufReader};

#[test]
fn actual_original_time_primitive_wire_cases_survive_calendar_migration() {
    let source = include_bytes!("fixtures/original-vectors.jsonl.gz");
    let decoder = flate2::read::GzDecoder::new(&source[..]);
    let mut count = 0;
    let mut mismatches = 0;
    for line in BufReader::new(decoder).lines() {
        let row: Value = serde_json::from_str(&line.unwrap()).unwrap();
        let actual = match dispatch(&row["input"]) {
            Ok(value) => json!({"ok": value}),
            Err(error) => json!({"error": error.to_string()}),
        };
        if actual != row["expected"] {
            mismatches += 1;
            if mismatches <= 20 {
                eprintln!(
                    "case {} / {}: {} expected {} actual {}",
                    row["case_id"], row["kind"], row["input"], row["expected"], actual
                );
            }
        }
        count += 1;
    }
    assert_eq!(count, 34_912);
    assert_eq!(mismatches, 0);
}
