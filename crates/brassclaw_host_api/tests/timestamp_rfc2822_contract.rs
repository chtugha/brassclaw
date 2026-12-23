use brassclaw_host_api::Timestamp;
use serde::Deserialize;

#[derive(Deserialize)]
struct Original {
    input: String,
    original: Option<(i64, u32)>,
}

#[test]
fn rfc2822_preserves_actual_original_acceptance_and_exact_instants() {
    let mut accepted = 0;
    let mut refused = 0;
    for line in include_str!("fixtures/legacy-rfc2822-vectors.jsonl").lines() {
        let row: Original = serde_json::from_str(line).unwrap();
        let actual = Timestamp::parse_rfc2822(&row.input)
            .ok()
            .map(|value| (value.timestamp(), value.timestamp_subsec_nanos()));
        assert_eq!(actual, row.original, "input: {:?}", row.input);
        if row.original.is_some() {
            accepted += 1;
        } else {
            refused += 1;
        }
    }
    assert_eq!((accepted, refused), (990, 2530));
}
