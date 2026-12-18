//! Retained Trigger grammar and UTC search, without cron's calendar dependency.
//! The caller still owns admission, its clock and the minimum fire cadence.
use std::cmp::Ordering;

use brassclaw_host_api::Timestamp;
use chrono::{Datelike, TimeZone, Timelike, Utc};
use croner::parser::{CronParser, Seconds, Year};
use croner::{CivilDate, CivilDateTime, CivilTime, CronDateTime, Resolution, Weekday};

mod grammar;

pub(super) struct Schedule(croner::Cron);

impl Schedule {
    pub(super) fn parse(normalized: &str) -> Option<Self> {
        let selected = grammar::expand_normalized(normalized)?;
        CronParser::builder()
            .seconds(Seconds::Required)
            .year(Year::Required)
            .alternative_weekdays(true)
            .dom_and_dow(true)
            .build()
            .parse(&selected)
            .ok()
            .map(Self)
    }

    pub(super) fn next_after(&self, after: Timestamp) -> Option<Timestamp> {
        // cron 0.13 starts at after + one elapsed second, then searches civil
        // fields. Keep its treatment of fractions and Chrono leap-second data.
        let initial = after.checked_add_signed(chrono::Duration::seconds(1))?;
        if initial.year() < 0 || initial.year() > 2100 {
            return None;
        }
        let initial = if initial.year() < 1970 {
            Utc.with_ymd_and_hms(1970, 1, 1, 0, 0, 0).single()?
        } else {
            initial
        };
        self.0
            .find_next_occurrence(&UtcSearchTime(initial), true)
            .ok()
            .map(|value| value.0)
    }
}

#[derive(Clone)]
struct UtcSearchTime(Timestamp);

impl CronDateTime for UtcSearchTime {
    fn to_civil(&self) -> CivilDateTime {
        CivilDateTime::new(
            CivilDate::from_parts_unchecked(self.0.year(), self.0.month(), self.0.day()),
            CivilTime::from_parts_unchecked(self.0.hour(), self.0.minute(), self.0.second()),
        )
    }

    fn civil_weekday(&self) -> Weekday {
        Weekday::from_days_from_sunday(self.0.weekday().num_days_from_sunday())
    }

    fn resolve_civil(
        &self,
        civil: CivilDateTime,
    ) -> Result<Resolution<Self>, croner::errors::CronError> {
        let date = civil.date();
        let time = civil.time();
        Utc.with_ymd_and_hms(
            date.year(),
            date.month(),
            date.day(),
            time.hour(),
            time.minute(),
            time.second(),
        )
        .single()
        .map(|value| Resolution::Single(Self(value)))
        .ok_or(croner::errors::CronError::InvalidDate)
    }

    fn checked_add_seconds(&self, seconds: i64) -> Option<Self> {
        self.0
            .checked_add_signed(chrono::Duration::try_seconds(seconds)?)
            .map(Self)
    }

    fn cmp_instant(&self, other: &Self) -> Ordering {
        self.0.cmp(&other.0)
    }
}

#[cfg(test)]
mod tests;
