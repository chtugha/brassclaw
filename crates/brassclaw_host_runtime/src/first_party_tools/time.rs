use brassclaw_common::ValidTimezone;
use brassclaw_extensions::{CapabilityManifest, ExtensionError};
use brassclaw_host_api::{EffectKind, PermissionMode};
use chrono::format::{Fixed, Item, StrftimeItems};
use chrono::{DateTime, Datelike, FixedOffset, NaiveDate, NaiveDateTime, Timelike, Utc};
use serde_json::{Value, json};

use crate::FirstPartyCapabilityError;

use super::{first_party_capability_manifest, input_error, resource_profile};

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
    let now = Utc::now();
    let mut output = json!({
        "iso": now.to_rfc3339(),
        "utc_iso": now.to_rfc3339(),
        "unix": now.timestamp(),
        "unix_millis": now.timestamp_millis()
    });
    if let Some((tz, name)) = optional_timezone(input, &["timezone"])? {
        output["local_iso"] = Value::String(local_datetime(now, tz)?.to_rfc3339());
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
        "output": local_datetime(dt, target_tz)?.to_rfc3339(),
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
    // Caller-supplied directives can fail; ToString would panic on fmt::Error.
    let mut formatted = String::new();
    let mut output = if let Some((tz, name)) = output_tz {
        let local = local_datetime(dt, tz)?;
        let local_type = tz
            .tz()
            .find_local_time_type(dt.timestamp())
            .map_err(|_| input_error())?;
        // FixedOffset retains the instant and numeric offset. Named-zone %Z
        // must still use the designation for this instant, including aliases.
        let items = StrftimeItems::new(fmt).map(|item| match item {
            Item::Fixed(Fixed::TimezoneName) => Item::Literal(local_type.time_zone_designation()),
            item => item,
        });
        local
            .format_with_items(items)
            .write_to(&mut formatted)
            .map_err(|_| input_error())?;
        json!({
            "formatted": formatted,
            "timezone": name
        })
    } else {
        dt.format(fmt)
            .write_to(&mut formatted)
            .map_err(|_| input_error())?;
        json!({ "formatted": formatted })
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
        "seconds": diff.num_seconds(),
        "minutes": diff.num_minutes(),
        "hours": diff.num_hours(),
        "days": diff.num_days()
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
) -> Result<DateTime<Utc>, FirstPartyCapabilityError> {
    if let Ok(dt) = DateTime::parse_from_rfc3339(input) {
        return Ok(dt.with_timezone(&Utc));
    }
    if let Some(naive) = parse_naive_datetime(input) {
        let Some(timezone) = timezone else {
            return Err(input_error());
        };
        return local_to_utc(naive, *timezone);
    }
    Err(input_error())
}

fn parse_naive_datetime(input: &str) -> Option<NaiveDateTime> {
    const DATETIME_FORMATS: &[&str] = &[
        "%Y-%m-%d %H:%M:%S%.f",
        "%Y-%m-%dT%H:%M:%S%.f",
        "%Y-%m-%d %H:%M",
        "%Y-%m-%dT%H:%M",
    ];

    for format in DATETIME_FORMATS {
        if let Ok(value) = NaiveDateTime::parse_from_str(input, format) {
            return Some(value);
        }
    }

    NaiveDate::parse_from_str(input, "%Y-%m-%d")
        .ok()
        .and_then(|date| date.and_hms_opt(0, 0, 0))
}

pub(super) fn parse_timezone(name: &str) -> Result<ValidTimezone, FirstPartyCapabilityError> {
    // The primitive's existing input contract does not trim caller strings.
    if name.trim() != name {
        return Err(input_error());
    }
    ValidTimezone::parse(name).ok_or_else(input_error)
}

pub(super) fn local_datetime(
    utc: DateTime<Utc>,
    timezone: ValidTimezone,
) -> Result<DateTime<FixedOffset>, FirstPartyCapabilityError> {
    let local_type = timezone
        .tz()
        .find_local_time_type(utc.timestamp())
        .map_err(|_| input_error())?;
    let offset = FixedOffset::east_opt(local_type.ut_offset()).ok_or_else(input_error)?;
    // Chrono's formatting accesses local time infallibly. Check its representable
    // bounds before constructing a value at the UTC date range's edges.
    utc.naive_utc()
        .checked_add_offset(offset)
        .ok_or_else(input_error)?;
    Ok(DateTime::from_naive_utc_and_offset(utc.naive_utc(), offset))
}

fn local_to_utc(
    naive: NaiveDateTime,
    timezone: ValidTimezone,
) -> Result<DateTime<Utc>, FirstPartyCapabilityError> {
    let found = tz::DateTime::find(
        naive.year(),
        naive.month().try_into().map_err(|_| input_error())?,
        naive.day().try_into().map_err(|_| input_error())?,
        naive.hour().try_into().map_err(|_| input_error())?,
        naive.minute().try_into().map_err(|_| input_error())?,
        naive.second().try_into().map_err(|_| input_error())?,
        naive.nanosecond() % 1_000_000_000,
        timezone.tz(),
    )
    .map_err(|_| input_error())?;
    // unique() accepts exactly one Normal result; folds, skipped dates and
    // missing transitions remain input failures, with no earliest/latest guess.
    let local = found.unique().ok_or_else(input_error)?;
    let offset =
        FixedOffset::east_opt(local.local_time_type().ut_offset()).ok_or_else(input_error)?;
    // Preserve Chrono's existing leap-second representation and checked offset
    // arithmetic instead of reinterpreting a leap nanosecond as a new instant.
    let utc = naive.checked_sub_offset(offset).ok_or_else(input_error)?;
    Ok(DateTime::from_naive_utc_and_offset(utc, Utc))
}
