//! Budget periodization vocabulary.
//!
//! A [`BudgetPeriod`] decides when an account's ledger resets. `PerInvocation`
//! is the v1 behavior (no accumulating ledger, holds only); `Rolling24h`
//! evicts reconciled spend older than 24h on every read; `Calendar { tz, unit }`
//! resets at the next calendar boundary in the user's timezone.

use brassclaw_common::ValidTimezone;
use brassclaw_host_api::Timestamp;
use time::{Date, Month, SignedDuration};

use crate::ResourceError;
use serde::{Deserialize, Serialize};

/// When an account's ledger resets.
///
/// `PerInvocation` is the v1 default: no accumulating ledger, reservation holds
/// only. `Rolling24h` evicts reconciled spend older than 24h on every read;
/// `Calendar` resets at the next calendar boundary in `tz`.
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum BudgetPeriod {
    #[default]
    PerInvocation,
    Rolling24h,
    Calendar {
        #[serde(with = "timezone_serde")]
        tz: ValidTimezone,
        unit: PeriodUnit,
    },
}

/// Calendar unit for [`BudgetPeriod::Calendar`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PeriodUnit {
    Day,
    Week,
    Month,
}

/// Graduated-intervention thresholds for a budget account.
///
/// `warn_at` and `pause_at` are utilization fractions (0.0..=1.0). Setting
/// either at or above `1.0` disables the corresponding intervention; a 100%
/// limit overrun is always a hard deny regardless.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BudgetThresholds {
    pub warn_at: f64,
    pub pause_at: f64,
}

impl BudgetThresholds {
    /// Production defaults wired by [`crate::DEFAULT_GRADUATED_THRESHOLDS`]
    /// when configuration enables graduated intervention. Disabled here so
    /// callers must opt-in.
    pub const DISABLED: Self = Self {
        warn_at: 1.0,
        pause_at: 1.0,
    };

    /// Recommended graduated defaults (warn at 75%, pause-with-approval at
    /// 90%). Wired by [`crate::DEFAULT_GRADUATED_THRESHOLDS`] for production
    /// limits; existing tests with no thresholds set continue to use
    /// [`Self::DISABLED`].
    pub const RECOMMENDED: Self = Self {
        warn_at: 0.75,
        pause_at: 0.90,
    };

    pub fn validate(self) -> Result<(), BudgetThresholdsError> {
        if !self.warn_at.is_finite() || !self.pause_at.is_finite() {
            return Err(BudgetThresholdsError::NotFinite);
        }
        if self.warn_at < 0.0 || self.pause_at < 0.0 {
            return Err(BudgetThresholdsError::Negative);
        }
        if self.pause_at < self.warn_at {
            return Err(BudgetThresholdsError::PauseBelowWarn);
        }
        Ok(())
    }
}

impl Default for BudgetThresholds {
    fn default() -> Self {
        Self::DISABLED
    }
}

/// Validation failure for [`BudgetThresholds`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum BudgetThresholdsError {
    #[error("budget thresholds must be finite")]
    NotFinite,
    #[error("budget thresholds must be non-negative")]
    Negative,
    #[error("pause_at must be greater than or equal to warn_at")]
    PauseBelowWarn,
}

/// Compute the `(period_start, period_end)` window covering `now`, where
/// `period_end` is the next instant at which the period should roll over.
///
/// Semantics by variant:
/// - [`BudgetPeriod::PerInvocation`]: `(now, maximum supported timestamp)` —
///   never rolls over; behaves like v1 (no period concept).
/// - [`BudgetPeriod::Rolling24h`]: `(now, now + 24h)` — anchored
///   24h-from-creation window; true sliding eviction is a future
///   enhancement (this is "rolling" relative to the anchor instant).
/// - [`BudgetPeriod::Calendar { tz, unit }`]: `(local_midnight_at_or_before,
///   next_local_midnight)` in `tz`.
pub fn period_bounds(
    period: &BudgetPeriod,
    now: Timestamp,
) -> Result<(Timestamp, Timestamp), ResourceError> {
    match period {
        BudgetPeriod::PerInvocation => Ok((now, maximum_timestamp()?)),
        BudgetPeriod::Rolling24h => Ok((
            now,
            now.checked_add(SignedDuration::hours(24))
                .ok_or_else(period_error)?,
        )),
        BudgetPeriod::Calendar { tz, unit } => calendar_bounds(*tz, *unit, now),
    }
}

fn maximum_timestamp() -> Result<Timestamp, ResourceError> {
    // The historical non-leap sentinel, not time's wider calendar maximum.
    "+262142-12-31T23:59:59.999999999Z"
        .parse()
        .map_err(|_| period_error())
}

fn period_error() -> ResourceError {
    ResourceError::Storage {
        reason: "budget period cannot be resolved within the supported date range".into(),
    }
}

fn calendar_bounds(
    timezone: ValidTimezone,
    unit: PeriodUnit,
    now: Timestamp,
) -> Result<(Timestamp, Timestamp), ResourceError> {
    let local_type = timezone
        .tz()
        .find_local_time_type(now.timestamp())
        .map_err(|_| period_error())?;
    let local_date = now
        .checked_add(SignedDuration::seconds(i64::from(local_type.ut_offset())))
        .ok_or_else(period_error)?
        .as_utc()
        .date();
    let (start_date, end_date) = match unit {
        PeriodUnit::Day => (
            local_date,
            local_date
                .checked_add(SignedDuration::days(1))
                .ok_or_else(period_error)?,
        ),
        PeriodUnit::Week => {
            let days = i64::from(local_date.weekday().number_days_from_monday());
            let start = local_date
                .checked_sub(SignedDuration::days(days))
                .ok_or_else(period_error)?;
            (
                start,
                start
                    .checked_add(SignedDuration::days(7))
                    .ok_or_else(period_error)?,
            )
        }
        PeriodUnit::Month => {
            let start = Date::from_calendar_date(local_date.year(), local_date.month(), 1)
                .map_err(|_| period_error())?;
            let (year, month) = if local_date.month() == Month::December {
                (local_date.year() + 1, Month::January)
            } else {
                (
                    local_date.year(),
                    Month::try_from(u8::from(local_date.month()) + 1)
                        .map_err(|_| period_error())?,
                )
            };
            let end = Date::from_calendar_date(year, month, 1).map_err(|_| period_error())?;
            (start, end)
        }
    };
    let start = calendar_midnight(timezone, start_date)?.unwrap_or(now);
    let end = match calendar_midnight(timezone, end_date)? {
        Some(end) => end,
        None => now
            .checked_add(SignedDuration::days(1))
            .ok_or_else(period_error)?,
    };
    Ok((start, end))
}

fn calendar_midnight(
    timezone: ValidTimezone,
    date: Date,
) -> Result<Option<Timestamp>, ResourceError> {
    let found = tz::DateTime::find(
        date.year(),
        u8::from(date.month()),
        date.day(),
        0,
        0,
        0,
        0,
        timezone.tz(),
    )
    .map_err(|_| period_error())?;
    let mut first = None;
    let mut skipped = false;
    for result in found.into_inner() {
        match result {
            tz::datetime::FoundDateTimeKind::Normal(local) => {
                let utc =
                    Timestamp::from_timestamp(local.unix_time(), 0).ok_or_else(period_error)?;
                first = Some(first.map_or(utc, |prior: Timestamp| prior.min(utc)));
            }
            tz::datetime::FoundDateTimeKind::Skipped { .. } => skipped = true,
        }
    }
    // Preserve the existing actual-gap policy (start=now, end=now+one day),
    // and earliest normal instant for a fold. A parser/range/lookup error must
    // never be mistaken for that historical gap fallback or clear spent usage.
    if first.is_some() || skipped {
        Ok(first)
    } else {
        Err(period_error())
    }
}

/// True when `current_end` is in the past relative to `now`, indicating the
/// ledger needs to be advanced to a fresh window.
pub fn period_has_rolled_over(current_end: Timestamp, now: Timestamp) -> bool {
    now >= current_end
}

mod timezone_serde {
    use brassclaw_common::ValidTimezone;
    use serde::{Deserialize, Deserializer, Serializer};

    pub(super) fn serialize<S: Serializer>(tz: &ValidTimezone, ser: S) -> Result<S::Ok, S::Error> {
        ser.serialize_str(tz.name())
    }

    pub(super) fn deserialize<'de, D: Deserializer<'de>>(de: D) -> Result<ValidTimezone, D::Error> {
        let raw = String::deserialize(de)?;
        if raw.trim() != raw {
            return Err(serde::de::Error::custom("invalid IANA timezone"));
        }
        ValidTimezone::parse(&raw).ok_or_else(|| serde::de::Error::custom("invalid IANA timezone"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn per_invocation_end_never_rolls_over() {
        let now = "2026-05-21T12:30:00Z".parse::<Timestamp>().unwrap();
        let (start, end) = period_bounds(&BudgetPeriod::PerInvocation, now).unwrap();
        assert_eq!(start, now);
        assert_eq!(end, maximum_timestamp().unwrap());
    }

    #[test]
    fn rolling_24h_window_extends_forward_from_now() {
        let now = "2026-05-21T12:30:00Z".parse::<Timestamp>().unwrap();
        let (start, end) = period_bounds(&BudgetPeriod::Rolling24h, now).unwrap();
        assert_eq!(end.signed_duration_since(start), SignedDuration::hours(24));
        assert_eq!(start, now);
    }

    #[test]
    fn calendar_day_resets_at_local_midnight() {
        let tz = ValidTimezone::parse("America/Los_Angeles").unwrap();
        let now = "2026-05-21T23:59:00Z".parse::<Timestamp>().unwrap();
        let (start, end) = period_bounds(
            &BudgetPeriod::Calendar {
                tz,
                unit: PeriodUnit::Day,
            },
            now,
        )
        .unwrap();
        // In LA on 2026-05-21 23:59 UTC ≈ 16:59 PDT; window is 2026-05-21 to 2026-05-22 local.
        assert_eq!(start, "2026-05-21T07:00:00Z".parse::<Timestamp>().unwrap());
        assert_eq!(end, "2026-05-22T07:00:00Z".parse::<Timestamp>().unwrap());
        assert_eq!(end.signed_duration_since(start), SignedDuration::days(1));
    }

    #[test]
    fn calendar_month_handles_end_of_year_rollover() {
        let tz = ValidTimezone::parse("UTC").unwrap();
        let now = "2026-12-15T10:00:00Z".parse::<Timestamp>().unwrap();
        let (start, end) = period_bounds(
            &BudgetPeriod::Calendar {
                tz,
                unit: PeriodUnit::Month,
            },
            now,
        )
        .unwrap();
        assert_eq!(start.as_utc().year(), 2026);
        assert_eq!(u8::from(start.as_utc().month()), 12);
        assert_eq!(end.as_utc().year(), 2027);
        assert_eq!(u8::from(end.as_utc().month()), 1);
    }

    #[test]
    fn thresholds_validation_rejects_pause_below_warn() {
        let bad = BudgetThresholds {
            warn_at: 0.9,
            pause_at: 0.5,
        };
        assert!(matches!(
            bad.validate(),
            Err(BudgetThresholdsError::PauseBelowWarn)
        ));
    }

    #[test]
    fn thresholds_validation_rejects_negative() {
        let bad = BudgetThresholds {
            warn_at: -0.1,
            pause_at: 0.5,
        };
        assert!(matches!(
            bad.validate(),
            Err(BudgetThresholdsError::Negative)
        ));
    }

    #[test]
    fn budget_period_round_trips_through_serde() {
        let period = BudgetPeriod::Calendar {
            tz: ValidTimezone::parse("America/New_York").unwrap(),
            unit: PeriodUnit::Week,
        };
        let json = serde_json::to_string(&period).unwrap();
        let back: BudgetPeriod = serde_json::from_str(&json).unwrap();
        assert_eq!(period, back);
    }

    #[test]
    fn rolling_24h_round_trips_through_serde() {
        let period = BudgetPeriod::Rolling24h;
        let json = serde_json::to_string(&period).unwrap();
        let back: BudgetPeriod = serde_json::from_str(&json).unwrap();
        assert_eq!(period, back);
    }

    #[test]
    fn calendar_wire_keeps_exact_old_names_and_rejects_trimmed_or_unknown_names() {
        let names = include_str!("../../brassclaw_common/tests/fixtures/timezone-names-0.10.4.txt");
        for name in names.lines() {
            let wire = serde_json::json!({"kind":"calendar", "tz":name, "unit":"week"});
            let period: BudgetPeriod = serde_json::from_value(wire.clone()).unwrap();
            assert_eq!(serde_json::to_value(period).unwrap(), wire, "{name}");
        }
        for name in [" UTC ", "utc", "america/new_york", "Factory", ""] {
            assert!(
                serde_json::from_value::<BudgetPeriod>(serde_json::json!({
                    "kind":"calendar", "tz":name, "unit":"day"
                }))
                .is_err(),
                "{name}"
            );
        }
    }

    #[test]
    fn calendar_day_keeps_dst_windows_and_actual_midnight_gap_policy() {
        for (zone, instant, start, end) in [
            (
                "America/New_York",
                "2026-03-08T12:00:00Z",
                "2026-03-08T05:00:00Z",
                "2026-03-09T04:00:00Z",
            ),
            (
                "America/New_York",
                "2026-11-01T12:00:00Z",
                "2026-11-01T04:00:00Z",
                "2026-11-02T05:00:00Z",
            ),
            (
                "America/Havana",
                "2026-11-01T12:00:00Z",
                "2026-11-01T04:00:00Z",
                "2026-11-02T05:00:00Z",
            ),
            (
                "America/Havana",
                "2026-03-08T12:00:00Z",
                "2026-03-08T12:00:00Z",
                "2026-03-09T04:00:00Z",
            ),
        ] {
            let parse = |s: &str| Timestamp::parse_rfc3339(s).unwrap();
            let period = BudgetPeriod::Calendar {
                tz: ValidTimezone::parse(zone).unwrap(),
                unit: PeriodUnit::Day,
            };
            assert_eq!(
                period_bounds(&period, parse(instant)).unwrap(),
                (parse(start), parse(end)),
                "{zone}: {instant}"
            );
        }
    }

    #[test]
    fn unrepresentable_budget_bounds_are_errors_not_reset_windows() {
        let utc = ValidTimezone::parse("UTC").unwrap();
        for period in [
            BudgetPeriod::Rolling24h,
            BudgetPeriod::Calendar {
                tz: utc,
                unit: PeriodUnit::Day,
            },
            BudgetPeriod::Calendar {
                tz: utc,
                unit: PeriodUnit::Week,
            },
            BudgetPeriod::Calendar {
                tz: utc,
                unit: PeriodUnit::Month,
            },
        ] {
            assert!(matches!(
                period_bounds(&period, maximum_timestamp().unwrap()),
                Err(ResourceError::Storage { .. })
            ));
        }
    }
}
