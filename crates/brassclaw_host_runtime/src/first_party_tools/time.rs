use brassclaw_common::ValidTimezone;
use brassclaw_extensions::{CapabilityManifest, ExtensionError};
use brassclaw_host_api::{EffectKind, PermissionMode, Timestamp};
use serde_json::{Value, json};

use crate::FirstPartyCapabilityError;

use super::{first_party_capability_manifest, input_error, operation_error, resource_profile};

mod format;
mod parse;
#[cfg(test)]
mod tests;

pub const TIME_CAPABILITY_ID: &str = "builtin.time";

pub(super) fn manifest() -> Result<CapabilityManifest, ExtensionError> {
    first_party_capability_manifest(
        TIME_CAPABILITY_ID,
        "Get, parse, format, convert, or diff timestamps",
        vec![EffectKind::DispatchCapability],
        PermissionMode::Allow,
        resource_profile(),
    )
}

pub(super) fn dispatch(input: &Value) -> Result<Value, FirstPartyCapabilityError> {
    let operation = input
        .get("operation")
        .and_then(Value::as_str)
        .unwrap_or("now");
    match operation {
        "now" => time_now(input),
        "parse" => time_parse(input),
        "convert" => time_convert(input),
        "format" => time_format(input),
        "diff" => time_diff(input),
        _ => Err(input_error()),
    }
}

fn time_now(input: &Value) -> Result<Value, FirstPartyCapabilityError> {
    let now = crate::clock::now().ok_or_else(operation_error)?;
    let mut output = json!({
        "iso": now.to_rfc3339(),
        "utc_iso": now.to_rfc3339(),
        "unix": now.timestamp(),
        "unix_millis": now.timestamp_millis()
    });
    if let Some((tz, name)) = optional_timezone(input, &["timezone"])? {
        output["local_iso"] = Value::String(format::local_iso(now, tz)?);
        output["timezone"] = Value::String(name);
    }
    Ok(output)
}

fn time_parse(input: &Value) -> Result<Value, FirstPartyCapabilityError> {
    let source = required_input(input)?;
    let dt = parse_timestamp(
        source,
        optional_timezone(input, &["from_timezone", "timezone"])?
            .map(|(tz, _)| tz)
            .as_ref(),
    )?;
    Ok(json!({
        "iso": dt.to_rfc3339(),
        "unix": dt.timestamp(),
        "unix_millis": dt.timestamp_millis()
    }))
}

fn time_convert(input: &Value) -> Result<Value, FirstPartyCapabilityError> {
    let source = required_input(input)?;
    let from_tz = optional_timezone(input, &["from_timezone", "timezone"])?.map(|(tz, _)| tz);
    let dt = parse_timestamp(source, from_tz.as_ref())?;
    let (target_tz, target_name) = required_timezone(input, "to_timezone")?;
    Ok(json!({
        "input": source,
        "utc_iso": dt.to_rfc3339(),
        "output": format::local_iso(dt, target_tz)?,
        "timezone": target_name
    }))
}

fn time_format(input: &Value) -> Result<Value, FirstPartyCapabilityError> {
    let source = required_input(input)?;
    let output_tz = optional_timezone(input, &["timezone"])?;
    let from_tz = optional_timezone(input, &["from_timezone"])?.map(|(tz, _)| tz);
    let fallback_tz = output_tz.as_ref().map(|(tz, _)| *tz);
    let parse_tz = from_tz.as_ref().or(fallback_tz.as_ref());
    let dt = parse_timestamp(source, parse_tz)?;
    let fmt = input
        .get("format_string")
        .and_then(Value::as_str)
        .or_else(|| input.get("format").and_then(Value::as_str))
        .unwrap_or("%Y-%m-%d %H:%M:%S %Z");
    let mut output = if let Some((tz, name)) = output_tz {
        json!({
            "formatted": format::render(dt, Some(tz), fmt)?,
            "timezone": name
        })
    } else {
        json!({ "formatted": format::render(dt, None, fmt)? })
    };
    output["utc_iso"] = Value::String(dt.to_rfc3339());
    Ok(output)
}

fn time_diff(input: &Value) -> Result<Value, FirstPartyCapabilityError> {
    let first = required_input(input)?;
    let second = input
        .get("timestamp2")
        .and_then(Value::as_str)
        .ok_or_else(input_error)?;
    let tz = optional_timezone(input, &["from_timezone", "timezone"])?.map(|(tz, _)| tz);
    let dt1 = parse_timestamp(first, tz.as_ref())?;
    let dt2 = parse_timestamp(second, tz.as_ref())?;
    let diff = dt2.signed_duration_since(dt1);
    Ok(json!({
        "seconds": diff.whole_seconds(),
        "minutes": diff.whole_minutes(),
        "hours": diff.whole_hours(),
        "days": diff.whole_days()
    }))
}

fn required_input(input: &Value) -> Result<&str, FirstPartyCapabilityError> {
    input
        .get("input")
        .or_else(|| input.get("timestamp"))
        .and_then(Value::as_str)
        .ok_or_else(input_error)
}

fn required_timezone(
    input: &Value,
    field: &str,
) -> Result<(ValidTimezone, String), FirstPartyCapabilityError> {
    let name = input
        .get(field)
        .and_then(Value::as_str)
        .ok_or_else(input_error)?;
    let tz = parse_timezone(name)?;
    Ok((tz, name.to_string()))
}

fn optional_timezone(
    input: &Value,
    fields: &[&str],
) -> Result<Option<(ValidTimezone, String)>, FirstPartyCapabilityError> {
    for field in fields {
        if let Some(name) = input.get(*field).and_then(Value::as_str) {
            let tz = parse_timezone(name)?;
            return Ok(Some((tz, name.to_string())));
        }
    }
    Ok(None)
}

fn parse_timestamp(
    input: &str,
    timezone: Option<&ValidTimezone>,
) -> Result<Timestamp, FirstPartyCapabilityError> {
    if let Ok(dt) = Timestamp::parse_rfc3339(input) {
        return Ok(dt);
    }
    let naive = parse::naive(input).ok_or_else(input_error)?;
    parse::local_to_utc(naive, *timezone.ok_or_else(input_error)?)
}

pub(super) fn parse_timezone(name: &str) -> Result<ValidTimezone, FirstPartyCapabilityError> {
    // The primitive's existing input contract does not trim caller strings.
    if name.trim() != name {
        return Err(input_error());
    }
    ValidTimezone::parse(name).ok_or_else(input_error)
}

/// Existing daily-log caller shares the Tool's checked civil conversion.
pub(super) fn local_date_now(timezone: ValidTimezone) -> Result<String, FirstPartyCapabilityError> {
    let now = crate::clock::now().ok_or_else(operation_error)?;
    format::render(now, Some(timezone), "%Y-%m-%d")
}
