//! Original leap arithmetic promoted from the qualified r1168 prerequisite.
//! Calendar/range conversion still belongs to the maintained UTC type.

use super::Timestamp;

impl Timestamp {
    pub fn checked_add_nanos(self, delta: i128) -> Option<Self> {
        const SECOND: i128 = 1_000_000_000;
        let mut seconds = i128::from(self.utc.unix_timestamp());
        let mut fraction = i128::from(self.utc.nanosecond()) + if self.leap { SECOND } else { 0 };
        let add_seconds = delta / SECOND;
        let add_fraction = delta % SECOND;
        if self.leap {
            if add_seconds > 0 || (add_fraction > 0 && fraction >= 2 * SECOND - add_fraction) {
                fraction -= SECOND;
            } else if add_seconds < 0 {
                fraction -= SECOND;
                seconds = seconds.checked_add(1)?;
            } else {
                fraction += add_fraction;
                let mut result = Self::from_unix_nanos(
                    seconds
                        .checked_mul(SECOND)?
                        .checked_add(fraction % SECOND)?,
                )?;
                result.leap = fraction >= SECOND;
                return Some(result);
            }
        }
        seconds = seconds.checked_add(add_seconds)?;
        fraction += add_fraction;
        Self::from_unix_nanos(seconds.checked_mul(SECOND)?.checked_add(fraction)?)
    }

    pub fn checked_sub_nanos(self, delta: i128) -> Option<Self> {
        self.checked_add_nanos(delta.checked_neg()?)
    }

    pub fn signed_nanos_since(self, other: Self) -> i128 {
        const SECOND: i128 = 1_000_000_000;
        let mut seconds =
            i128::from(self.utc.unix_timestamp()) - i128::from(other.utc.unix_timestamp());
        let left_day_second = self.utc.unix_timestamp().rem_euclid(86_400);
        let right_day_second = other.utc.unix_timestamp().rem_euclid(86_400);
        if left_day_second > right_day_second && other.leap {
            seconds += 1;
        } else if left_day_second < right_day_second && self.leap {
            seconds -= 1;
        }
        let fraction = i128::from(self.utc.nanosecond()) + if self.leap { SECOND } else { 0 };
        let other_fraction =
            i128::from(other.utc.nanosecond()) + if other.leap { SECOND } else { 0 };
        seconds * SECOND + fraction - other_fraction
    }
}
