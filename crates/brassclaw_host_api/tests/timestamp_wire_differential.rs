//! Private migration characterization against the old public wire implementation.
//! This oracle supplies no runtime, clock, arithmetic or persistence acceptance.
#[path = "support/timestamp_candidate.rs"]
mod candidate;
use candidate::Timestamp;
type Original = chrono::DateTime<chrono::Utc>;

#[test]
fn maintained_candidate_matches_original_acceptance_and_bytes() {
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
