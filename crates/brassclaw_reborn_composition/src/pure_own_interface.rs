//! Canonical public function metadata for the existing own-approval owner.
//! This describes a declaration; it proves no purity, behavior or approval.
//! Existing contained checker interface digests keep their historical format.
use brassclaw_engine::executor::retained_preload::{ExportDeclaration, PreloadDeclaration};
use brassclaw_skills::{
    component_revision::ComponentRevisionDraft,
    value_contract::{InputContract, ValueContract, strict_json},
};
use serde::{Serialize, Serializer, ser::SerializeMap, ser::SerializeSeq};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

#[derive(Debug, thiserror::Error)]
pub(super) enum InterfaceError {
    #[error("public function interface is unsupported or invalid")]
    Invalid,
    #[error("public function interface exceeds its original data policy")]
    Capacity,
}

/// No deserializer. Only the exact immutable draft's already duplicate-checked
/// declaration and existing preload/recursive-contract parsers construct this.
/// Neither a matching digest nor this metadata value supplies own approval.
pub(super) struct PublicInterface {
    bytes: String,
    checksum: [u8; 32],
    exports: BTreeMap<String, ExportDeclaration>,
}
impl PublicInterface {
    pub(super) fn from_draft(draft: &ComponentRevisionDraft) -> Result<Self, InterfaceError> {
        if draft.class_code() != 22 {
            return Err(InterfaceError::Invalid);
        }
        let document = draft.document();
        let limits = draft.parsing_limits();
        let preload = PreloadDeclaration::parse(document, draft.dependencies())
            .map_err(|_| InterfaceError::Invalid)?
            .filter(|preload| !preload.exports.is_empty())
            .ok_or(InterfaceError::Invalid)?;
        InputContract::from_value(&document["input_contract"], limits)
            .map_err(|_| InterfaceError::Invalid)?;
        ValueContract::result_from_value(&document["result_contract"], limits)
            .map_err(|_| InterfaceError::Invalid)?;
        // Reuse the actual invocation/signature convention. Mapping exports
        // take inputs; named exports must cover the exact consumer input keys.
        for name in preload.exports.keys() {
            preload
                .invocation(name, &document["input_contract"])
                .map_err(|_| InterfaceError::Invalid)?;
        }
        let record = InterfaceRecord {
            format: "preload-public-interface/1",
            exports: Exports(&preload.exports),
            default_export: preload.default_export.as_deref(),
            input_contract: Canonical(&document["input_contract"]),
            result_contract: Canonical(&document["result_contract"]),
        };
        // Count the complete borrowed canonical carrier before copying. The
        // existing guarded encoder also enforces fallible allocation and text
        // representation; no replacement quota or truncated interface is used.
        let bytes = crate::pure_case_evidence::encode_original(
            &record,
            u64::try_from(limits.max_bytes).map_err(|_| InterfaceError::Capacity)?,
        )
        .map_err(|_| InterfaceError::Capacity)?;
        strict_json(&bytes, limits).map_err(|_| InterfaceError::Capacity)?;
        let checksum = Sha256::digest(bytes.as_bytes()).into();
        Ok(Self {
            bytes,
            checksum,
            exports: preload.exports,
        })
    }
    pub(super) fn bytes(&self) -> &str {
        &self.bytes
    }
    pub(super) fn checksum(&self) -> [u8; 32] {
        self.checksum
    }
    pub(super) fn export_names(&self) -> impl Iterator<Item = &str> {
        self.exports.keys().map(String::as_str)
    }
}

/// Fixed field order, public export names in lexical order, recursively sorted
/// object keys, unchanged array order and JSON scalar representation. Signature
/// parameter order and default-export resolution remain exact. Private symbol
/// names/source/helpers/imports are implementation context, retained separately
/// by the immutable root/graph; they are not public invocation contracts.
#[derive(Serialize)]
struct InterfaceRecord<'a> {
    format: &'static str,
    exports: Exports<'a>,
    default_export: Option<&'a str>,
    input_contract: Canonical<'a>,
    result_contract: Canonical<'a>,
}
struct Exports<'a>(&'a BTreeMap<String, ExportDeclaration>);
impl Serialize for Exports<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        #[derive(Serialize)]
        struct Signature<'a> {
            parameters: &'a [String],
            mapping: bool,
        }
        let mut map = serializer.serialize_map(Some(self.0.len()))?;
        for (name, export) in self.0 {
            map.serialize_entry(
                name,
                &Signature {
                    parameters: &export.parameters,
                    mapping: export.mapping,
                },
            )?;
        }
        map.end()
    }
}
struct Canonical<'a>(&'a Value);
impl Serialize for Canonical<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self.0 {
            Value::Object(object) => {
                let mut entries = Vec::new();
                entries
                    .try_reserve_exact(object.len())
                    .map_err(serde::ser::Error::custom)?;
                entries.extend(object.iter());
                entries.sort_unstable_by(|a, b| a.0.cmp(b.0));
                let mut map = serializer.serialize_map(Some(entries.len()))?;
                for (key, value) in entries {
                    map.serialize_entry(key, &Canonical(value))?;
                }
                map.end()
            }
            Value::Array(values) => {
                let mut sequence = serializer.serialize_seq(Some(values.len()))?;
                for value in values {
                    sequence.serialize_element(&Canonical(value))?;
                }
                sequence.end()
            }
            value => value.serialize(serializer),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn draft(mutator: impl FnOnce(&mut Value)) -> ComponentRevisionDraft {
        let original = crate::bootstrap_validator_approval::original_pure_fixture_candidate_for(
            "matching",
            uuid::Uuid::from_u128(77),
        )
        .unwrap();
        let mut value: Value = serde_json::from_str(original.exact_bytes()).unwrap();
        mutator(&mut value["document"]);
        ComponentRevisionDraft::from_json(&value.to_string()).unwrap()
    }

    #[test]
    fn public_interface_binds_contracts_but_never_treats_body_equality_as_approval() {
        let original = PublicInterface::from_draft(&draft(|_| {})).unwrap();
        let changed_body = PublicInterface::from_draft(&draft(|document| {
            document["content"] = Value::String("raise RuntimeError('unreviewed data')".into());
            document["description"] = Value::String("Different unreviewed prose".into());
        }))
        .unwrap();
        assert_eq!(original.bytes(), changed_body.bytes());
        assert_eq!(original.checksum(), changed_body.checksum());
        let changed_result = PublicInterface::from_draft(&draft(|document| {
            document["result_contract"] = serde_json::json!({"type":"string"});
        }))
        .unwrap();
        assert_ne!(original.checksum(), changed_result.checksum());
        let extra_export = PublicInterface::from_draft(&draft(|document| {
            document["preload"]["exports"]["second"] =
                serde_json::json!({"symbol":"other","parameters":["inputs"],"mapping":true});
        }))
        .unwrap();
        assert_ne!(original.checksum(), extra_export.checksum());
        let wrong_signature = draft(|document| {
            document["preload"]["exports"]["inclusive"]["parameters"] =
                serde_json::json!(["wrong"]);
        });
        assert!(PublicInterface::from_draft(&wrong_signature).is_err());
    }

    #[test]
    fn canonical_interface_sorts_recursive_objects_and_preserves_array_and_scalar_data() {
        let left: Value = serde_json::from_str(r#"{"z":[2,1],"a":{"y":null,"x":1}}"#).unwrap();
        let right: Value = serde_json::from_str(r#"{"a":{"x":1,"y":null},"z":[2,1]}"#).unwrap();
        let limits = brassclaw_skills::component_revision::REVISION_LIMITS;
        let encode = |value: &Value| {
            crate::pure_case_evidence::encode_original(&Canonical(value), limits.max_bytes as u64)
                .unwrap()
        };
        assert_eq!(encode(&left), r#"{"a":{"x":1,"y":null},"z":[2,1]}"#);
        assert_eq!(encode(&left), encode(&right));
        assert_ne!(
            encode(&left),
            encode(&serde_json::json!({"a":{"x":1,"y":null},"z":[1,2]}))
        );
    }
}
