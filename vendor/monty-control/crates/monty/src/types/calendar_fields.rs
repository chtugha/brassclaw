//! Private VM calendar storage. Civil math belongs to maintained `time`.
//! The extra bit and string codec represent the historical retained leap marker.
use ::time::{Date, SignedDuration, UtcDateTime};
use std::{cmp::Ordering, fmt};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct CalendarFields {
    pub(crate) fields: UtcDateTime,
    leap: bool,
}
impl CalendarFields {
    pub(crate) fn from_fields(fields: UtcDateTime) -> Option<Self> {
        (-262_143..=262_142)
            .contains(&fields.year())
            .then_some(Self { fields, leap: false })
    }
    pub(crate) fn from_timestamp(seconds: i64, nanos: u32) -> Option<Self> {
        if nanos >= 2_000_000_000 || (nanos >= 1_000_000_000 && seconds.rem_euclid(60) != 59) {
            return None;
        }
        let fields = UtcDateTime::from_unix_timestamp(seconds)
            .ok()?
            .replace_nanosecond(nanos % 1_000_000_000)
            .ok()?;
        let mut value = Self::from_fields(fields)?;
        value.leap = nanos >= 1_000_000_000;
        Some(value)
    }
    pub(crate) fn nanosecond(self) -> u32 {
        self.fields.nanosecond() + u32::from(self.leap) * 1_000_000_000
    }
    pub(crate) fn microseconds(self) -> Option<i64> {
        self.fields
            .unix_timestamp()
            .checked_mul(1_000_000)?
            .checked_add(i64::from(self.nanosecond() / 1_000))
    }
    pub(crate) fn shift(self, duration: SignedDuration) -> Option<Self> {
        const SECOND: i128 = 1_000_000_000;
        if !self.leap {
            return Self::from_fields(self.fields.checked_add(duration)?);
        }
        // Retained single-leap interpretation, independent of civil arithmetic.
        let delta = duration.whole_nanoseconds();
        let mut seconds = i128::from(self.fields.unix_timestamp());
        let mut fraction = i128::from(self.nanosecond());
        let add_seconds = delta / SECOND;
        let add_fraction = delta % SECOND;
        if add_seconds > 0 || (add_fraction > 0 && fraction >= 2 * SECOND - add_fraction) {
            fraction -= SECOND;
        } else if add_seconds < 0 {
            fraction -= SECOND;
            seconds = seconds.checked_add(1)?;
        } else {
            fraction += add_fraction;
            let fields =
                UtcDateTime::from_unix_timestamp_nanos(seconds.checked_mul(SECOND)?.checked_add(fraction % SECOND)?)
                    .ok()?;
            let mut value = Self::from_fields(fields)?;
            value.leap = fraction >= SECOND;
            return Some(value);
        }
        seconds = seconds.checked_add(add_seconds)?;
        fraction += add_fraction;
        Self::from_fields(
            UtcDateTime::from_unix_timestamp_nanos(seconds.checked_mul(SECOND)?.checked_add(fraction)?).ok()?,
        )
    }
    pub(crate) fn difference(self, other: Self) -> SignedDuration {
        let mut seconds = i128::from(self.fields.unix_timestamp()) - i128::from(other.fields.unix_timestamp());
        let left_day_second = self.fields.unix_timestamp().rem_euclid(86_400);
        let right_day_second = other.fields.unix_timestamp().rem_euclid(86_400);
        if left_day_second > right_day_second && other.leap {
            seconds += 1;
        } else if left_day_second < right_day_second && self.leap {
            seconds -= 1;
        }
        SignedDuration::nanoseconds_i128(
            seconds * 1_000_000_000 + i128::from(self.nanosecond()) - i128::from(other.nanosecond()),
        )
    }
    fn parse_retained(input: &str) -> Option<Self> {
        let mut fields = super::calendar_parse::PythonFields::default();
        if !fields.consume(input, "%Y -%m -%d T%H :%M :%S%.f ")?.is_empty() {
            return None;
        }
        fields.finish()
    }
}
impl Ord for CalendarFields {
    fn cmp(&self, other: &Self) -> Ordering {
        (self.fields.unix_timestamp(), self.nanosecond()).cmp(&(other.fields.unix_timestamp(), other.nanosecond()))
    }
}
impl PartialOrd for CalendarFields {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
impl fmt::Display for CalendarFields {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}T{:02}:{:02}:{:02}",
            self.fields.date(),
            self.fields.hour(),
            self.fields.minute(),
            self.fields.second() + u8::from(self.leap)
        )?;
        let nanos = self.fields.nanosecond();
        if nanos != 0 {
            if nanos.is_multiple_of(1_000_000) {
                write!(f, ".{:03}", nanos / 1_000_000)?;
            } else if nanos.is_multiple_of(1_000) {
                write!(f, ".{:06}", nanos / 1_000)?;
            } else {
                write!(f, ".{nanos:09}")?;
            }
        }
        Ok(())
    }
}
impl serde::Serialize for CalendarFields {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(self)
    }
}
impl<'de> serde::Deserialize<'de> for CalendarFields {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        use serde::de::Error;
        let input = <String as serde::Deserialize>::deserialize(d)?;
        Self::parse_retained(&input).ok_or_else(|| D::Error::custom("invalid retained calendar datetime"))
    }
}
fn retained_date(input: &str) -> Option<Date> {
    let mut fields = super::calendar_parse::PythonFields::default();
    if !fields.consume(input, "%Y -%m -%d ")?.is_empty() {
        return None;
    }
    fields.date()
}

pub(crate) mod date_wire {
    use super::{Date, retained_date};
    use std::borrow::Borrow;
    pub(crate) fn serialize<S: serde::Serializer>(value: impl Borrow<Date>, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(value.borrow())
    }
    pub(crate) fn deserialize<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Date, D::Error> {
        use serde::de::Error;
        let input = <String as serde::Deserialize>::deserialize(d)?;
        retained_date(&input).ok_or_else(|| D::Error::custom("invalid retained calendar date"))
    }
}

#[cfg(test)]
mod retained_calendar_reference_tests {
    use super::*;
    use crate::types::date::Date as StoredDate;
    use flate2::read::GzDecoder;
    use minicbor_serde::{Deserializer, Serializer};
    use serde::de::DeserializeOwned;
    use serde_json::Value;
    use std::{
        collections::hash_map::DefaultHasher,
        hash::{Hash, Hasher},
        io::{BufRead, BufReader},
    };

    fn encoded(value: &impl serde::Serialize) -> Vec<u8> {
        let mut bytes = Vec::new();
        value.serialize(&mut Serializer::new(&mut bytes)).unwrap();
        bytes
    }
    fn original_rows(bytes: &[u8]) -> impl Iterator<Item = Value> + '_ {
        BufReader::new(GzDecoder::new(bytes))
            .lines()
            .map(|line| serde_json::from_str(&line.unwrap()).unwrap())
    }
    fn compare_wire<T: DeserializeOwned + serde::Serialize>(text: &str, expected: &Value) -> Option<T> {
        let actual = serde_json::from_value::<T>(serde_json::json!(text));
        assert_eq!(actual.is_ok(), !expected.is_null(), "{text:?}");
        let actual = actual.ok()?;
        assert_eq!(serde_json::to_value(&actual).unwrap(), expected["json"], "{text:?}");
        let cbor: Vec<u8> = serde_json::from_value(expected["cbor"].clone()).unwrap();
        assert_eq!(encoded(&actual), cbor, "{text:?}");
        let restored = T::deserialize(&mut Deserializer::new(&cbor)).unwrap();
        assert_eq!(serde_json::to_value(restored).unwrap(), expected["json"], "{text:?}");
        Some(actual)
    }
    fn key(value: CalendarFields) -> (i64, u32, i32) {
        (value.fields.unix_timestamp(), value.nanosecond(), value.fields.year())
    }
    fn original_key(value: &Value) -> CalendarFields {
        let (seconds, nanos, _): (i64, u32, i32) = serde_json::from_value(value.clone()).unwrap();
        CalendarFields::from_timestamp(seconds, nanos).unwrap()
    }
    #[test]
    fn retained_calendar_keeps_original_json_cbor_reader_and_date_hash() {
        let mut count = 0;
        for row in original_rows(include_bytes!("../../tests/fixtures/calendar-wire-original.jsonl.gz")) {
            let text = row["input"].as_str().unwrap();
            let expected = &row["value"];
            match row["kind"].as_str().unwrap() {
                "date" => {
                    if let Some(date) = compare_wire::<StoredDate>(text, expected) {
                        let mut hasher = DefaultHasher::new();
                        date.hash(&mut hasher);
                        assert_eq!(hasher.finish(), expected["hash"].as_u64().unwrap(), "{text:?}");
                    }
                }
                "datetime" => {
                    if let Some(date) = compare_wire::<CalendarFields>(text, expected) {
                        let fields: (i64, u32, i32) = serde_json::from_value(expected["fields"].clone()).unwrap();
                        assert_eq!(key(date), fields, "{text:?}");
                    }
                }
                other => panic!("unexpected original row {other}"),
            }
            count += 1;
        }
        assert_eq!(count, 5390);
    }
    #[test]
    fn maintained_calendar_keeps_original_fractional_leap_arithmetic_and_difference() {
        let mut count = 0;
        for row in original_rows(include_bytes!(
            "../../tests/fixtures/calendar-arithmetic-original.jsonl.gz"
        )) {
            match row["kind"].as_str().unwrap() {
                "shift" => {
                    let value = original_key(&row["input"]);
                    let seconds = row["seconds"].as_i64().unwrap();
                    let nano = row["nanoseconds"].as_u64().unwrap();
                    let duration =
                        SignedDuration::nanoseconds_i128(i128::from(seconds) * 1_000_000_000 + i128::from(nano));
                    let add: Option<(i64, u32, i32)> = serde_json::from_value(row["add"].clone()).unwrap();
                    let subtract: Option<(i64, u32, i32)> = serde_json::from_value(row["subtract"].clone()).unwrap();
                    assert_eq!(value.shift(duration).map(key), add, "{row}");
                    assert_eq!(value.shift(-duration).map(key), subtract, "{row}");
                }
                "difference" => {
                    let value = original_key(&row["left"]).difference(original_key(&row["right"]));
                    let expected = row["nanoseconds"].as_str().unwrap().parse::<i128>().unwrap();
                    assert_eq!(value.whole_nanoseconds(), expected, "{row}");
                }
                other => panic!("unexpected original row {other}"),
            }
            count += 1;
        }
        let counts: Value =
            serde_json::from_str(include_str!("../../tests/fixtures/calendar-original-counts.json")).unwrap();
        assert_eq!(count, counts["arithmetic_rows"].as_u64().unwrap());
        assert!(count > 4000);
    }
}
