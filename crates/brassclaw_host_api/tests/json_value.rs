use brassclaw_host_api::JsonValue;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

static_assertions::assert_impl_all!(JsonValue: Send, Sync, Clone, Eq);
static_assertions::assert_not_impl_any!(JsonValue: std::ops::DerefMut);

#[test]
fn shared_json_preserves_bytes_and_keeps_borrowed_data_immutable() {
    let original = json!({"secret":"private result", "é":[null,true,-1,u64::MAX,1.0,"ß\u{0000}\\\""],"empty":{}});
    let shared = JsonValue::from(original.clone());
    let other = shared.clone();
    assert!(std::ptr::eq(shared.as_value(), other.as_value()));
    assert_eq!(shared, original);
    assert_eq!(original, shared);
    assert_eq!(
        serde_json::to_string(&shared).unwrap(),
        serde_json::to_string(&original).unwrap()
    );
    assert_eq!(shared.to_string(), original.to_string());
    assert_eq!(format!("{shared:#}"), format!("{original:#}"));
    assert!(!format!("{shared:?}").contains("private result"));
    let decoded: JsonValue = serde_json::from_str(&shared.to_string()).unwrap();
    assert_eq!(shared, decoded);
    assert_ne!(shared, JsonValue::from(json!({"other":1})));
    assert!(serde_json::from_str::<JsonValue>(r#"{"a":true,"\u0061":false}"#).is_err());
}

#[test]
fn deep_shared_data_clones_serializes_and_frees_on_a_small_stack() {
    std::thread::Builder::new()
        .stack_size(64 * 1024)
        .spawn(|| {
            let depth = 12_000;
            let mut value = Value::Bool(true);
            for _ in 0..depth {
                value = Value::Array(vec![value]);
            }
            let shared = JsonValue::from(value);
            let clone = shared.clone();
            assert!(std::ptr::eq(shared.as_value(), clone.as_value()));
            let source = format!("{}true{}", "[".repeat(depth), "]".repeat(depth));
            assert_eq!(serde_json::to_string(&shared).unwrap(), source);
            assert_eq!(shared.to_string(), source);
            let mut decoder = serde_json::Deserializer::from_str(&source);
            // Test-only direct codec qualification, not live protocol admission.
            decoder.disable_recursion_limit();
            let decoded = JsonValue::deserialize(&mut decoder).unwrap();
            decoder.end().unwrap();
            assert_eq!(shared, decoded);
            assert!(!std::ptr::eq(shared.as_value(), decoded.as_value()));
            drop(shared);
            drop(clone);
            drop(decoded);
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn partial_syntax_and_later_envelope_failure_free_completed_deep_fields() {
    std::thread::Builder::new()
        .stack_size(64 * 1024)
        .spawn(|| {
            let depth = 12_000;
            let data = format!("{}true{}", "[".repeat(depth), "]".repeat(depth));
            #[derive(Deserialize, Serialize)]
            #[serde(deny_unknown_fields)]
            struct Envelope {
                data: JsonValue,
                stamp: u8,
            }
            for invalid in [
                format!("[{data},]"),
                format!("{{\"a\":{data},\"a\":false}}"),
            ] {
                let mut decoder = serde_json::Deserializer::from_str(&invalid);
                decoder.disable_recursion_limit();
                assert!(JsonValue::deserialize(&mut decoder).is_err());
            }
            for invalid in [
                format!("{{\"data\":{data},\"stamp\":\"invalid\"}}"),
                format!("{{\"data\":{data},\"stamp\":1,\"extra\":true}}"),
            ] {
                let mut decoder = serde_json::Deserializer::from_str(&invalid);
                decoder.disable_recursion_limit();
                assert!(Envelope::deserialize(&mut decoder).is_err());
            }
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn borrowed_raw_json_validates_map_content_before_embedding() {
    use serde_json::{Map, value::RawValue};

    // RUSTSEC-2026-0649: a private-tag map must not inject envelope fields.
    let malicious = Map::from_iter([(
        "$serde_json::private::RawValue".to_owned(),
        Value::String("1,\"role\":\"admin\"".to_owned()),
    )]);
    assert!(<&RawValue>::deserialize(&malicious).is_err());

    let valid = Map::from_iter([(
        "$serde_json::private::RawValue".to_owned(),
        Value::String(r#"{"é":[null,true,1]}"#.to_owned()),
    )]);
    let raw = <&RawValue>::deserialize(&valid).unwrap();
    #[derive(Serialize)]
    struct Envelope<'a> {
        role: &'a str,
        data: &'a RawValue,
    }
    let encoded = serde_json::to_string(&Envelope {
        role: "user",
        data: raw,
    })
    .unwrap();
    assert_eq!(
        serde_json::from_str::<Value>(&encoded).unwrap(),
        json!({"role":"user", "data":{"é":[null,true,1]}})
    );
}

#[test]
fn nested_private_raw_json_is_rejected_with_the_normal_depth_limit() {
    // RUSTSEC-2026-0650: a bounded malicious input, never unbounded recursion
    // or a disabled recursion guard.
    let mut nested = "1".to_owned();
    let mut outer_text = String::new();
    for _ in 0..3 {
        outer_text = format!("{}{nested}{}", "[".repeat(120), "]".repeat(120));
        let text = outer_text.replace('\\', "\\u005c").replace('"', "\\u0022");
        nested = format!(r#"{{"$serde_json::private::RawValue":"{text}"}}"#);
    }
    assert!(serde_json::from_str::<Value>(&nested).is_err());
    // Our shared reader deliberately treats private tag keys as ordinary data.
    // It must preserve the string, rather than interpreting it as embedded JSON.
    let shared = serde_json::from_str::<JsonValue>(&nested).unwrap();
    assert_eq!(
        shared["$serde_json::private::RawValue"].as_str(),
        Some(outer_text.as_str())
    );
    let round_trip = serde_json::to_string(&shared).unwrap();
    assert_eq!(
        serde_json::from_str::<JsonValue>(&round_trip).unwrap(),
        shared
    );
}

#[test]
fn boolean_map_key_errors_preserve_valid_unicode() {
    use std::collections::BTreeMap;

    // RUSTSEC-2026-0659. Run only on the patched dependency: older versions
    // could construct invalid UTF-8 while reporting this invalid key.
    for input in [r#"{"éx":1}"#, r#"{"\u00e9x":1}"#] {
        let error = serde_json::from_str::<BTreeMap<bool, u8>>(input).unwrap_err();
        assert!(error.is_data());
        assert!(error.to_string().contains("éx"));
    }
    assert_eq!(
        serde_json::from_str::<BTreeMap<bool, u8>>(r#"{"true":1,"false":2}"#).unwrap(),
        BTreeMap::from([(false, 2), (true, 1)])
    );
}
