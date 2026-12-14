//! Validated IANA timezone type.

use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, sync::LazyLock};

struct TimezoneDefinition {
    name: &'static str,
    zone: tz::TimeZone,
}

// Only immutable packaged definitions are shared. Parsing never consults the
// host's zoneinfo/configuration and never retains caller data in this map.
static TIMEZONES: LazyLock<BTreeMap<&'static str, TimezoneDefinition>> = LazyLock::new(|| {
    jiff_tzdb::available()
        // TZDB's unknown-location placeholder was not an accepted timezone.
        // Do not turn it into a valid user setting with an apparent UTC offset.
        .filter(|name| *name != "Factory")
        .filter_map(|name| {
            let (_, bytes) = jiff_tzdb::get(name)?;
            let zone = tz::TimeZone::from_tz_data(bytes).ok()?;
            Some((name, TimezoneDefinition { name, zone }))
        })
        .collect()
});

/// A validated IANA timezone.
///
/// Retains an immutable parsed TZif definition and its exact IANA name.
/// Use `ValidTimezone::parse()` to create — it returns
/// `None` for empty or unrecognized timezone strings.
#[derive(Clone, Copy)]
pub struct ValidTimezone(&'static TimezoneDefinition);

impl ValidTimezone {
    /// Parse an IANA timezone string. Returns `None` for empty or invalid input.
    pub fn parse(s: &str) -> Option<Self> {
        let trimmed = s.trim();
        if trimmed.is_empty() {
            return None;
        }
        // The bundled lookup is case-insensitive; our existing wire contract
        // is not. The exact-name index preserves that distinction and aliases.
        TIMEZONES.get(trimmed).map(Self)
    }

    /// The underlying immutable parsed timezone, independent of host zoneinfo.
    pub fn tz(&self) -> tz::TimeZoneRef<'static> {
        self.0.zone.as_ref()
    }

    /// The IANA name (e.g. "America/New_York").
    pub fn name(&self) -> &str {
        self.0.name
    }
}

impl PartialEq for ValidTimezone {
    fn eq(&self, other: &Self) -> bool {
        self.name() == other.name()
    }
}

impl Eq for ValidTimezone {}

impl std::fmt::Debug for ValidTimezone {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("ValidTimezone").field(&self.name()).finish()
    }
}

impl std::fmt::Display for ValidTimezone {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.name())
    }
}

impl Serialize for ValidTimezone {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.name().serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for ValidTimezone {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let s = String::deserialize(deserializer)?;
        Self::parse(&s)
            .ok_or_else(|| serde::de::Error::custom(format!("invalid IANA timezone: '{s}'")))
    }
}

/// Lenient deserializer for `Option<ValidTimezone>`.
///
/// Use with `#[serde(default, deserialize_with = "...")]` on fields that may
/// contain invalid timezone strings from historical data. Invalid or empty
/// values deserialize as `None` instead of failing the whole record. Each
/// drop is logged at `debug!` so a typo in fresh user config is at least
/// observable in the logs even though the record loads.
pub fn deserialize_option_lenient<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<ValidTimezone>, D::Error> {
    let opt: Option<String> = Option::deserialize(deserializer)?;
    match opt {
        Some(s) => match ValidTimezone::parse(&s) {
            Some(tz) => Ok(Some(tz)),
            None => {
                tracing::debug!(
                    raw = %s,
                    "lenient deserializer dropped invalid IANA timezone string to None"
                );
                Ok(None)
            }
        },
        None => Ok(None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_valid_timezone() {
        let tz = ValidTimezone::parse("America/New_York").unwrap();
        assert_eq!(tz.name(), "America/New_York");
    }

    #[test]
    fn parse_with_whitespace() {
        let tz = ValidTimezone::parse("  Europe/London  ").unwrap();
        assert_eq!(tz.name(), "Europe/London");
    }

    #[test]
    fn parse_empty_returns_none() {
        assert!(ValidTimezone::parse("").is_none());
        assert!(ValidTimezone::parse("   ").is_none());
    }

    #[test]
    fn parse_invalid_returns_none() {
        assert!(ValidTimezone::parse("NotATimezone").is_none());
        assert!(ValidTimezone::parse("US/FakeCity").is_none());
        assert!(ValidTimezone::parse("Factory").is_none());
    }

    #[test]
    fn historical_timezone_names_keep_their_exact_wire_identity() {
        // Exact names accepted by the previously shipped chrono-tz 0.10.4.
        // This fixture is data, not a dependency on its old implementation.
        let names = include_str!("../tests/fixtures/timezone-names-0.10.4.txt");
        assert_eq!(names.lines().count(), 597);
        for name in names.lines() {
            let zone = ValidTimezone::parse(name).unwrap_or_else(|| panic!("lost alias {name}"));
            assert_eq!(zone.name(), name);
            let encoded = serde_json::to_string(&zone).unwrap();
            assert_eq!(encoded, serde_json::to_string(name).unwrap());
            assert_eq!(
                serde_json::from_str::<ValidTimezone>(&encoded).unwrap(),
                zone
            );
            assert!(zone.tz().find_local_time_type(0).is_ok(), "{name}");
        }
    }

    #[test]
    fn timezone_names_remain_case_sensitive() {
        assert!(ValidTimezone::parse("america/new_york").is_none());
        assert!(ValidTimezone::parse("EUROPE/LONDON").is_none());
        assert_eq!(
            ValidTimezone::parse(" US/Eastern ").unwrap().name(),
            "US/Eastern"
        );
    }

    #[test]
    fn serde_roundtrip() {
        let tz = ValidTimezone::parse("Asia/Tokyo").unwrap();
        let json = serde_json::to_string(&tz).unwrap();
        assert_eq!(json, "\"Asia/Tokyo\"");
        let back: ValidTimezone = serde_json::from_str(&json).unwrap();
        assert_eq!(back, tz);
    }

    #[test]
    fn deserialize_invalid_fails() {
        let result: Result<ValidTimezone, _> = serde_json::from_str("\"NotReal\"");
        assert!(result.is_err());
    }

    #[test]
    fn lenient_deserialize_valid() {
        #[derive(serde::Deserialize)]
        struct T {
            #[serde(default, deserialize_with = "super::deserialize_option_lenient")]
            tz: Option<ValidTimezone>,
        }
        let t: T = serde_json::from_str(r#"{"tz":"America/Chicago"}"#).unwrap();
        assert_eq!(t.tz.unwrap().name(), "America/Chicago");
    }

    #[test]
    fn lenient_deserialize_invalid_becomes_none() {
        #[derive(serde::Deserialize)]
        struct T {
            #[serde(default, deserialize_with = "super::deserialize_option_lenient")]
            tz: Option<ValidTimezone>,
        }
        let t: T = serde_json::from_str(r#"{"tz":"NotReal"}"#).unwrap();
        assert!(t.tz.is_none(), "invalid timezone should become None");
    }

    #[test]
    fn lenient_deserialize_null_becomes_none() {
        #[derive(serde::Deserialize)]
        struct T {
            #[serde(default, deserialize_with = "super::deserialize_option_lenient")]
            tz: Option<ValidTimezone>,
        }
        let t: T = serde_json::from_str(r#"{"tz":null}"#).unwrap();
        assert!(t.tz.is_none());
    }

    #[test]
    fn lenient_deserialize_missing_becomes_none() {
        #[derive(serde::Deserialize)]
        struct T {
            #[serde(default, deserialize_with = "super::deserialize_option_lenient")]
            tz: Option<ValidTimezone>,
        }
        let t: T = serde_json::from_str(r#"{}"#).unwrap();
        assert!(t.tz.is_none());
    }
}
