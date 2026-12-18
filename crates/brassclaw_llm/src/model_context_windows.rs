//! Explicit configured context for an exact model in a retained provider revision.
//! These are operator configuration facts, not measured capacity or qualification.
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(transparent)]
pub struct ModelContextWindows(pub BTreeMap<String, u32>);

impl ModelContextWindows {
    /// An exact entry overrides legacy default-only metadata. Missing models
    /// remain unknown; a provider's other model is never a capacity source.
    pub fn resolve(&self, model: &str, default_model: &str, legacy: Option<u32>) -> Option<u32> {
        self.0
            .get(model)
            .copied()
            .or_else(|| (model == default_model).then_some(legacy).flatten())
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn validate(&self) -> Result<(), &'static str> {
        for (model, tokens) in &self.0 {
            validate_entry(model, *tokens)?;
        }
        Ok(())
    }
}

fn validate_entry(model: &str, tokens: u32) -> Result<(), &'static str> {
    if model.is_empty() || model.trim() != model || model.chars().any(char::is_control) {
        return Err("invalid model name");
    }
    if tokens == 0 {
        return Err("model context window must be positive");
    }
    Ok(())
}

impl<'de> Deserialize<'de> for ModelContextWindows {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Visitor;
        impl<'de> serde::de::Visitor<'de> for Visitor {
            type Value = ModelContextWindows;
            fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str("distinct model names mapped to positive u32 context windows")
            }
            fn visit_map<M: serde::de::MapAccess<'de>>(
                self,
                mut map: M,
            ) -> Result<Self::Value, M::Error> {
                let mut values = BTreeMap::new();
                while let Some((model, tokens)) = map.next_entry::<String, u32>()? {
                    validate_entry(&model, tokens).map_err(serde::de::Error::custom)?;
                    if values.insert(model, tokens).is_some() {
                        return Err(serde::de::Error::custom("duplicate model context window"));
                    }
                }
                Ok(ModelContextWindows(values))
            }
        }
        deserializer.deserialize_map(Visitor)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn model_context_is_explicit_positive_and_unambiguous() {
        for invalid in [
            "null",
            "[]",
            r#"{"m":0}"#,
            r#"{"m":-1}"#,
            r#"{"m":true}"#,
            r#"{"m":1.5}"#,
            r#"{"m":4294967296}"#,
            r#"{" m":1}"#,
            r#"{"":1}"#,
            r#"{"m\n":1}"#,
            r#"{"m":1,"m":2}"#,
        ] {
            assert!(
                serde_json::from_str::<ModelContextWindows>(invalid).is_err(),
                "{invalid}"
            );
        }
        let windows: ModelContextWindows =
            serde_json::from_str(r#"{"m":1,"n":4294967295}"#).unwrap();
        windows.validate().unwrap();
        assert_eq!(windows.0["n"], u32::MAX);
        assert_eq!(windows.resolve("m", "default", Some(10)), Some(1));
        assert_eq!(windows.resolve("default", "default", Some(10)), Some(10));
        assert_eq!(windows.resolve("unknown", "default", Some(10)), None);
        assert_eq!(windows.resolve("m", "m", Some(10)), Some(1));
    }
}
