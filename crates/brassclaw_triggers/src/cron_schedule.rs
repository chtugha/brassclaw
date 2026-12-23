//! Retained Trigger grammar and UTC search, without cron's calendar dependency.
//! The caller still owns admission, its clock and the minimum fire cadence.
use std::cmp::Ordering;

use brassclaw_host_api::Timestamp;
use croner::parser::{CronParser, Seconds, Year};
use croner::{CivilDate, CivilDateTime, CivilTime, CronDateTime, Resolution, Weekday};
use time::{Date, Month, Time, UtcDateTime};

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
        let initial = after.checked_add_nanos(1_000_000_000)?;
        if initial.as_utc().year() < 0 || initial.as_utc().year() > 2100 {
            return None;
        }
        let initial = if initial.as_utc().year() < 1970 {
            Timestamp::from_timestamp(0, 0)?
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
            CivilDate::from_parts_unchecked(
                self.0.as_utc().year(),
                u32::from(u8::from(self.0.as_utc().month())),
                u32::from(self.0.as_utc().day()),
            ),
            CivilTime::from_parts_unchecked(
                u32::from(self.0.as_utc().hour()),
                u32::from(self.0.as_utc().minute()),
                u32::from(self.0.as_utc().second()),
            ),
        )
    }

    fn civil_weekday(&self) -> Weekday {
        Weekday::from_days_from_sunday(u32::from(
            self.0.as_utc().weekday().number_days_from_sunday(),
        ))
    }

    fn resolve_civil(
        &self,
        civil: CivilDateTime,
    ) -> Result<Resolution<Self>, croner::errors::CronError> {
        let date = civil.date();
        let time = civil.time();
        let value = (|| {
            let date = Date::from_calendar_date(
                date.year(),
                Month::try_from(u8::try_from(date.month()).ok()?).ok()?,
                u8::try_from(date.day()).ok()?,
            )
            .ok()?;
            let time = Time::from_hms(
                u8::try_from(time.hour()).ok()?,
                u8::try_from(time.minute()).ok()?,
                u8::try_from(time.second()).ok()?,
            )
            .ok()?;
            Timestamp::from_unix_nanos(UtcDateTime::new(date, time).unix_timestamp_nanos())
        })();
        value
            .map(|value| Resolution::Single(Self(value)))
            .ok_or(croner::errors::CronError::InvalidDate)
    }

    fn checked_add_seconds(&self, seconds: i64) -> Option<Self> {
        self.0
            .checked_add_nanos(i128::from(seconds) * 1_000_000_000)
            .map(Self)
    }

    fn cmp_instant(&self, other: &Self) -> Ordering {
        self.0.cmp(&other.0)
    }
}

#[cfg(test)]
mod tests;
