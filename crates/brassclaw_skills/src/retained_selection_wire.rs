//! Borrowed canonical `/3` writer belonging to the existing selection codec.
//! Field order matches the established sorted Value encoding. These adapters
//! also own the public metadata to_value methods; no competing wire format.
use super::*;
use crate::value_contract::SizeBudget;
use brassclaw_common::json::{JsonWriteError, count_json_bytes, write_json};
use serde::{Serialize, Serializer};
use std::io::{self, Write};

trait Bounds {
    fn check(&self, budget: &mut SizeBudget, depth: usize) -> Result<(), SelectionContractError>;
}
fn node(budget: &mut SizeBudget, depth: usize, bytes: usize) -> Result<(), SelectionContractError> {
    budget
        .enter(depth, bytes)
        .map_err(|_| SelectionContractError::Capacity)
}
fn object<'a>(
    budget: &mut SizeBudget,
    depth: usize,
    fields: impl IntoIterator<Item = (&'a str, &'a dyn Bounds)>,
) -> Result<(), SelectionContractError> {
    node(budget, depth, 0)?;
    let child = depth
        .checked_add(1)
        .ok_or(SelectionContractError::Capacity)?;
    for (name, value) in fields {
        node(budget, child, name.len())?;
        value.check(budget, child)?;
    }
    Ok(())
}
impl Bounds for Value {
    fn check(&self, budget: &mut SizeBudget, depth: usize) -> Result<(), SelectionContractError> {
        budget
            .value_at(self, depth)
            .map_err(|_| SelectionContractError::Capacity)
    }
}
impl Bounds for &str {
    fn check(&self, budget: &mut SizeBudget, depth: usize) -> Result<(), SelectionContractError> {
        node(budget, depth, self.len())
    }
}
impl Bounds for Uuid {
    fn check(&self, budget: &mut SizeBudget, depth: usize) -> Result<(), SelectionContractError> {
        node(budget, depth, 36) // canonical hyphenated UUID wire representation
    }
}
macro_rules! number {
    ($($kind:ty),*) => { $(impl Bounds for $kind {
        fn check(&self, budget: &mut SizeBudget, depth: usize) -> Result<(), SelectionContractError> {
            node(budget, depth, 0)
        }
    })* };
}
number!(i32, u64);
impl Bounds for [u8; 32] {
    fn check(&self, budget: &mut SizeBudget, depth: usize) -> Result<(), SelectionContractError> {
        node(budget, depth, 0)?;
        let child = depth
            .checked_add(1)
            .ok_or(SelectionContractError::Capacity)?;
        for _ in self {
            node(budget, child, 0)?;
        }
        Ok(())
    }
}
impl<T: Bounds> Bounds for BTreeMap<String, T> {
    fn check(&self, budget: &mut SizeBudget, depth: usize) -> Result<(), SelectionContractError> {
        object(
            budget,
            depth,
            self.iter()
                .map(|(key, value)| (key.as_str(), value as &dyn Bounds)),
        )
    }
}

struct Hex<'a>(&'a [u8; 32]);
impl Serialize for Hex<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&hex_encode(self.0))
    }
}
impl Bounds for Hex<'_> {
    fn check(&self, budget: &mut SizeBudget, depth: usize) -> Result<(), SelectionContractError> {
        node(budget, depth, 64)
    }
}
#[derive(Serialize)]
struct NativeRef<'a> {
    checksum: &'a [u8; 32],
    class_code: i32,
    uuid: Uuid,
    version: u64,
}
impl<'a> From<&'a ComponentRevisionRef> for NativeRef<'a> {
    fn from(r: &'a ComponentRevisionRef) -> Self {
        Self {
            checksum: &r.checksum,
            class_code: r.class_code,
            uuid: r.uuid,
            version: r.version,
        }
    }
}
impl Bounds for NativeRef<'_> {
    fn check(&self, budget: &mut SizeBudget, depth: usize) -> Result<(), SelectionContractError> {
        object(
            budget,
            depth,
            [
                ("checksum", self.checksum as &dyn Bounds),
                ("class_code", &self.class_code),
                ("uuid", &self.uuid),
                ("version", &self.version),
            ],
        )
    }
}
#[derive(Serialize)]
struct Own<'a> {
    approval_checksum: Hex<'a>,
    approval_id: Uuid,
    root: NativeRef<'a>,
    subject_checksum: Hex<'a>,
}
impl OwnApprovalReference {
    fn wire(&self) -> Own<'_> {
        Own {
            approval_checksum: Hex(&self.approval_checksum),
            approval_id: self.approval_id,
            root: NativeRef::from(&self.root),
            subject_checksum: Hex(&self.subject_checksum),
        }
    }
}
impl Serialize for OwnApprovalReference {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.wire().serialize(serializer)
    }
}
impl Bounds for OwnApprovalReference {
    fn check(&self, budget: &mut SizeBudget, depth: usize) -> Result<(), SelectionContractError> {
        let w = self.wire();
        object(
            budget,
            depth,
            [
                ("approval_checksum", &w.approval_checksum as &dyn Bounds),
                ("approval_id", &w.approval_id),
                ("root", &w.root),
                ("subject_checksum", &w.subject_checksum),
            ],
        )
    }
}
#[derive(Serialize)]
struct Occurrence<'a> {
    export: &'a str,
    implementation: NativeRef<'a>,
    interface_checksum: Hex<'a>,
    own_approvals: &'a BTreeMap<String, OwnApprovalReference>,
    profile: &'a str,
}
impl FunctionalOccurrencePin {
    fn wire(&self) -> Occurrence<'_> {
        Occurrence {
            export: &self.export,
            implementation: NativeRef::from(&self.implementation),
            interface_checksum: Hex(&self.interface_checksum),
            own_approvals: &self.own_approvals,
            profile: self.profile.as_str(),
        }
    }
}
impl Serialize for FunctionalOccurrencePin {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.wire().serialize(serializer)
    }
}
impl Bounds for FunctionalOccurrencePin {
    fn check(&self, budget: &mut SizeBudget, depth: usize) -> Result<(), SelectionContractError> {
        let w = self.wire();
        object(
            budget,
            depth,
            [
                ("export", &w.export as &dyn Bounds),
                ("implementation", &w.implementation),
                ("interface_checksum", &w.interface_checksum),
                ("own_approvals", w.own_approvals),
                ("profile", &w.profile),
            ],
        )
    }
}

#[derive(Serialize)]
struct Selection<'a> {
    #[serde(skip_serializing_if = "Option::is_none")]
    association_approvals: Option<&'a BTreeMap<String, Value>>,
    components: &'a Value,
    format: &'static str,
    functional_approvals: &'a BTreeMap<String, FunctionalOccurrencePin>,
    input_layout: &'a Value,
    invocation_layout: &'a Value,
    #[serde(skip_serializing_if = "Option::is_none")]
    model_input_binding: Option<&'a Value>,
    recipe: &'a Value,
    step_order: &'a Value,
    variant: &'a Value,
    workflow_class: &'a Value,
}
impl Bounds for Selection<'_> {
    fn check(&self, budget: &mut SizeBudget, depth: usize) -> Result<(), SelectionContractError> {
        // One aggregate budget, including keys and every pin/root/map level.
        let fields: [Option<(&str, &dyn Bounds)>; 11] = [
            self.association_approvals
                .map(|v| ("association_approvals", v as &dyn Bounds)),
            Some(("components", self.components)),
            Some(("format", &self.format)),
            Some(("functional_approvals", self.functional_approvals)),
            Some(("input_layout", self.input_layout)),
            Some(("invocation_layout", self.invocation_layout)),
            self.model_input_binding
                .map(|v| ("model_input_binding", v as &dyn Bounds)),
            Some(("recipe", self.recipe)),
            Some(("step_order", self.step_order)),
            Some(("variant", self.variant)),
            Some(("workflow_class", self.workflow_class)),
        ];
        object(budget, depth, fields.into_iter().flatten())
    }
}

pub(super) fn encode(
    base: BaseFields<'_>,
    associations: &BTreeMap<String, Value>,
    pins: &BTreeMap<String, FunctionalOccurrencePin>,
    model: Option<&Value>,
    limits: ContractLimits,
) -> Result<String, SelectionContractError> {
    // Same supported profile as the eventual strict reader, before traversal,
    // counting or any complete output allocation.
    let limits = limits.validate_binding_limits()?;
    let get = |key| base.get(key).ok_or(SelectionContractError::Invalid);
    let value = Selection {
        association_approvals: (!associations.is_empty()).then_some(associations),
        components: get("components")?,
        format: FORMAT_V3,
        functional_approvals: pins,
        input_layout: get("input_layout")?,
        invocation_layout: get("invocation_layout")?,
        model_input_binding: model,
        recipe: get("recipe")?,
        step_order: get("step_order")?,
        variant: get("variant")?,
        workflow_class: get("workflow_class")?,
    };
    value.check(&mut SizeBudget::new(limits)?, 0)?;
    let maximum = u64::try_from(limits.max_bytes).map_err(|_| SelectionContractError::Capacity)?;
    let count = count_json_bytes(&value, Some(maximum)).map_err(|e| match e {
        JsonWriteError::LimitExceeded => SelectionContractError::Capacity,
        JsonWriteError::Encoding => SelectionContractError::Invalid,
    })?;
    let count = usize::try_from(count).map_err(|_| SelectionContractError::Capacity)?;
    struct Output {
        bytes: Vec<u8>,
        maximum: usize,
    }
    impl Write for Output {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            let next = self
                .bytes
                .len()
                .checked_add(bytes.len())
                .filter(|n| *n <= self.maximum && *n <= self.bytes.capacity())
                .ok_or_else(|| io::Error::other("counted selection JSON changed"))?;
            self.bytes.extend_from_slice(bytes);
            debug_assert_eq!(next, self.bytes.len());
            Ok(bytes.len())
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }
    let mut output = Output {
        bytes: Vec::new(),
        maximum: count,
    };
    output
        .bytes
        .try_reserve_exact(count)
        .map_err(|_| SelectionContractError::Capacity)?;
    write_json(&mut output, &value).map_err(|_| SelectionContractError::Invalid)?;
    if output.bytes.len() != count {
        return Err(SelectionContractError::Invalid);
    }
    String::from_utf8(output.bytes).map_err(|_| SelectionContractError::Invalid)
}
