//! Python `datetime.timedelta` implementation.
//!
//! Monty stores normalized integer seconds/nanoseconds, while preserving CPython's
//! `(days, seconds, microseconds)` semantics. The retained tuple encoding and hash
//! inputs stay compatible with original interpreter dumps. The remaining calendar
//! adapter below is separate from the stored representation.

use std::{
    cmp::Ordering,
    collections::hash_map::DefaultHasher,
    fmt::{self, Write},
    hash::{Hash, Hasher},
};

use chrono::TimeDelta as ChronoTimeDelta;
use serde::de::{Error as DeserializeError, Visitor};
use smallvec::smallvec;

use crate::{
    args::{ArgValues, FromArgs, FromValue, FromValueFail, is_long_int},
    bytecode::{CallResult, VM},
    exception_private::{ExcType, ExcTypeExt, RunError, RunResult, SimpleException},
    hash::HashValue,
    heap::{Heap, HeapData, HeapId, HeapItem, HeapObjectRead, HeapReadOutput},
    intern::StaticStrings,
    types::{
        CmpOrder, LazyHeapSet, PyTrait, Type, date, datetime, long_int, str::allocate_string, tuple::allocate_tuple,
    },
    value::{EitherStr, Value},
};

/// Minimum allowed day magnitude for `timedelta`.
pub(crate) const MIN_TIMEDELTA_DAYS: i32 = -999_999_999;
/// Maximum allowed day magnitude for `timedelta`.
pub(crate) const MAX_TIMEDELTA_DAYS: i32 = 999_999_999;

const DAY_SECONDS: i32 = 86_400;
pub(crate) const SECONDS_PER_HOUR: i32 = 3_600;
pub(crate) const SECONDS_PER_MINUTE: i32 = 60;
pub(crate) const MICROSECONDS_PER_SECOND: i128 = 1_000_000;
const MILLISECONDS_PER_SECOND: i128 = 1_000;
pub(crate) const DAY_MICROSECONDS: i128 = (DAY_SECONDS as i128) * MICROSECONDS_PER_SECOND;
const HOUR_MICROSECONDS: i128 = (SECONDS_PER_HOUR as i128) * MICROSECONDS_PER_SECOND;
const MINUTE_MICROSECONDS: i128 = (SECONDS_PER_MINUTE as i128) * MICROSECONDS_PER_SECOND;

/// Normalized duration storage. Field order is also the retained hash contract:
/// the original newtype hashed signed seconds followed by nonnegative i32 nanos.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) struct TimeDelta {
    seconds: i64,
    nanoseconds: i32,
}

impl TimeDelta {
    /// Preserve the complete original stored range, including historical
    /// nanosecond values not produced by Python's microsecond constructors.
    fn from_stored_parts(seconds: i64, nanoseconds: i32) -> Option<Self> {
        // The original codec accepted +/- i64::MAX milliseconds. Its negative
        // endpoint has a nonnegative fractional remainder, rather than a signed
        // subsecond component.
        const MAX_SECONDS: i64 = i64::MAX / 1_000;
        const MAX_NANOS: i64 = (i64::MAX % 1_000) * 1_000_000;
        const MIN_SECONDS: i64 = -MAX_SECONDS - 1;
        const MIN_NANOS: i64 = 1_000_000_000 - MAX_NANOS;
        if !(MIN_SECONDS..=MAX_SECONDS).contains(&seconds)
            || !(0..1_000_000_000).contains(&nanoseconds)
            || (seconds == MAX_SECONDS && i64::from(nanoseconds) > MAX_NANOS)
            || (seconds == MIN_SECONDS && i64::from(nanoseconds) < MIN_NANOS)
        {
            return None;
        }
        Some(Self { seconds, nanoseconds })
    }
}

impl serde::Serialize for TimeDelta {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        // Keep both the outer newtype and its original positional pair. Turning
        // this into a derived named map would change persisted interpreter data.
        serializer.serialize_newtype_struct("TimeDelta", &(self.seconds, self.nanoseconds))
    }
}

impl<'de> serde::Deserialize<'de> for TimeDelta {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct DurationVisitor;
        impl<'de> Visitor<'de> for DurationVisitor {
            type Value = TimeDelta;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("a normalized duration pair")
            }

            fn visit_newtype_struct<D: serde::Deserializer<'de>>(
                self,
                deserializer: D,
            ) -> Result<Self::Value, D::Error> {
                let (seconds, nanoseconds) = <(i64, i32) as serde::Deserialize>::deserialize(deserializer)?;
                TimeDelta::from_stored_parts(seconds, nanoseconds)
                    .ok_or_else(|| DeserializeError::custom("TimeDelta out of bounds"))
            }
        }
        deserializer.deserialize_newtype_struct("TimeDelta", DurationVisitor)
    }
}

/// Creates a normalized timedelta value from CPython components.
pub(crate) fn new(days: i32, seconds: i32, microseconds: i32) -> RunResult<TimeDelta> {
    if !(MIN_TIMEDELTA_DAYS..=MAX_TIMEDELTA_DAYS).contains(&days) {
        return Err(SimpleException::new_msg(
            ExcType::OverflowError,
            format!("days={days}; must have magnitude <= 999999999"),
        )
        .into());
    }
    if !(0..DAY_SECONDS).contains(&seconds)
        || !(0..i32::try_from(MICROSECONDS_PER_SECOND).unwrap()).contains(&microseconds)
    {
        return Err(SimpleException::new_msg(ExcType::ValueError, "timedelta normalized fields out of range").into());
    }
    let total_microseconds =
        i128::from(days) * DAY_MICROSECONDS + i128::from(seconds) * MICROSECONDS_PER_SECOND + i128::from(microseconds);
    from_total_microseconds(total_microseconds)
}

/// Returns CPython normalized `(days, seconds, microseconds)` components.
#[must_use]
pub(crate) fn components(delta: &TimeDelta) -> (i32, i32, i32) {
    let total_microseconds = total_microseconds(delta);
    let days = total_microseconds.div_euclid(DAY_MICROSECONDS);
    let rem = total_microseconds.rem_euclid(DAY_MICROSECONDS);
    let seconds = rem / MICROSECONDS_PER_SECOND;
    let micros = rem % MICROSECONDS_PER_SECOND;
    (
        i32::try_from(days).expect("duration days fit CPython i32 day bounds"),
        i32::try_from(seconds).expect("seconds are bounded by one day"),
        i32::try_from(micros).expect("microseconds are bounded by one second"),
    )
}

/// Returns the duration as total microseconds.
#[must_use]
pub(crate) fn total_microseconds(delta: &TimeDelta) -> i128 {
    // Historical nanosecond values truncate toward zero at this boundary, just
    // like the original signed num_seconds/subsec_nanos conversion. Do not floor
    // the fractional part of a negative duration independently.
    (i128::from(delta.seconds) * 1_000_000_000 + i128::from(delta.nanoseconds)) / MILLISECONDS_PER_SECOND
}

/// Returns the duration as total whole seconds plus fractional microseconds.
#[must_use]
pub(crate) fn total_seconds(delta: &TimeDelta) -> f64 {
    total_microseconds(delta) as f64 / (MICROSECONDS_PER_SECOND as f64)
}

/// Returns total seconds only when exact (no microseconds), otherwise `None`.
#[must_use]
pub(crate) fn exact_total_seconds(delta: &TimeDelta) -> Option<i128> {
    let (days, seconds, microseconds) = components(delta);
    if microseconds == 0 {
        Some(i128::from(days) * i128::from(DAY_SECONDS) + i128::from(seconds))
    } else {
        None
    }
}

/// Temporary bridge for the existing calendar arithmetic owner. Storage and
/// checkpoint encoding no longer depend on this calendar representation.
#[must_use]
pub(crate) fn chrono_delta(delta: &TimeDelta) -> Option<ChronoTimeDelta> {
    ChronoTimeDelta::new(delta.seconds, u32::try_from(delta.nanoseconds).ok()?)
}

/// Divides a timedelta by an integer divisor using CPython's rounding rule.
///
/// CPython rounds to the nearest microsecond with ties going to the even result,
/// rather than truncating toward zero.
#[must_use]
pub(crate) fn div_microseconds_round_ties_even(total_microseconds: i128, divisor: i128) -> i128 {
    debug_assert_ne!(divisor, 0);

    let negative = total_microseconds.is_negative() ^ divisor.is_negative();
    let numerator = total_microseconds.abs();
    let denominator = divisor.abs();
    let quotient = numerator / denominator;
    let remainder = numerator % denominator;

    let rounded = match (remainder * 2).cmp(&denominator) {
        Ordering::Less => quotient,
        Ordering::Greater => quotient + 1,
        Ordering::Equal => {
            if quotient % 2 == 0 {
                quotient
            } else {
                quotient + 1
            }
        }
    };

    if negative { -rounded } else { rounded }
}

/// Converts a chrono duration to Monty's bounded timedelta.
pub(crate) fn from_chrono(delta: ChronoTimeDelta) -> RunResult<TimeDelta> {
    from_total_microseconds(
        i128::from(delta.num_seconds()) * MICROSECONDS_PER_SECOND
            + i128::from(delta.subsec_nanos() / i32::try_from(MILLISECONDS_PER_SECOND).expect("1000 fits in i32")),
    )
}

/// Builds a normalized timedelta from an arbitrary microsecond count.
pub(crate) fn from_total_microseconds(total_microseconds: i128) -> RunResult<TimeDelta> {
    let days = total_microseconds.div_euclid(DAY_MICROSECONDS);
    if !(i128::from(MIN_TIMEDELTA_DAYS)..=i128::from(MAX_TIMEDELTA_DAYS)).contains(&days) {
        return Err(SimpleException::new_msg(
            ExcType::OverflowError,
            format!("days={days}; must have magnitude <= 999999999"),
        )
        .into());
    }

    let seconds = total_microseconds.div_euclid(MICROSECONDS_PER_SECOND);
    let micros = total_microseconds.rem_euclid(MICROSECONDS_PER_SECOND);

    let seconds = i64::try_from(seconds)
        .map_err(|_| SimpleException::new_msg(ExcType::OverflowError, "timedelta value out of range"))?;
    let nanos = i32::try_from(micros * MILLISECONDS_PER_SECOND)
        .expect("microsecond remainder is in 0..1_000_000 and fits i32 nanoseconds");

    let delta = TimeDelta::from_stored_parts(seconds, nanos)
        .ok_or_else(|| SimpleException::new_msg(ExcType::OverflowError, "timedelta value out of range"))?;
    Ok(delta)
}

/// Total microseconds of a `timedelta` divisor, or `None` if `other` is not one.
///
/// The zero check lives here so `/`, `//`, `%` and `divmod` all raise the same
/// `ZeroDivisionError` rather than each repeating it.
pub(crate) fn rhs_microseconds(other: &Value, vm: &VM<'_>) -> RunResult<Option<i128>> {
    let Value::Ref(id) = other else {
        return Ok(None);
    };
    let HeapData::TimeDelta(rhs) = vm.heap.get(*id) else {
        return Ok(None);
    };
    let total = total_microseconds(rhs);
    if total == 0 {
        return Err(ExcType::zero_division().into());
    }
    Ok(Some(total))
}

/// Wraps a `td // td` quotient as a Python int.
///
/// Dividing by `timedelta.resolution` counts every microsecond in the range, so
/// the quotient reaches ~8.6e19 and overflows `i64` — hence the `LongInt` arm.
pub(crate) fn int_from_microseconds(quotient: i128, heap: &Heap) -> Value {
    match i64::try_from(quotient) {
        Ok(quotient) => Value::Int(quotient),
        Err(_) => long_int::wide_i128_into_value(quotient, heap),
    }
}

/// Python's floor division and remainder for `i128`.
///
/// Rust's `/` truncates toward zero and `div_euclid` forces a positive
/// remainder; Python floors and gives the remainder the *divisor's* sign, so
/// `3 // -2` is `-2` remainder `-1`. Callers must reject a zero divisor first;
/// both operands are microsecond counts, far inside `i128`, so neither step
/// can overflow.
pub(crate) fn floor_div_rem(total: i128, divisor: i128) -> (i128, i128) {
    let quotient = total / divisor;
    let remainder = total % divisor;
    if remainder != 0 && (remainder < 0) != (divisor < 0) {
        (quotient - 1, remainder + divisor)
    } else {
        (quotient, remainder)
    }
}

/// Allocates a `timedelta` from a microsecond count known to be in range.
///
/// Used for the class constants (`resolution`, `min`, `max`) and by
/// `utcoffset()`; anything derived from user input must go through [`new`] or
/// [`from_total_microseconds`] so the overflow is reported rather than panicked.
pub(crate) fn allocate_micros(total_microseconds: i128, heap: &Heap) -> Value {
    let delta = from_total_microseconds(total_microseconds).expect("caller guarantees an in-range timedelta");
    Value::Ref(heap.allocate(HeapData::TimeDelta(delta)))
}

/// Creates a `timedelta` from constructor arguments.
///
/// Supports positional `(days, seconds, microseconds)` and keyword arguments
/// `days`, `seconds`, `microseconds`, `milliseconds`, `minutes`, `hours`, `weeks`.
pub(crate) fn init(vm: &mut VM<'_>, args: ArgValues) -> RunResult<Value> {
    let TimedeltaArgs {
        days,
        seconds,
        microseconds,
        milliseconds,
        minutes,
        hours,
        weeks,
    } = TimedeltaArgs::from_args(args, vm)?;

    let total_microseconds = checked_component(weeks, 7 * DAY_MICROSECONDS)?
        + checked_component(days, DAY_MICROSECONDS)?
        + checked_component(hours, HOUR_MICROSECONDS)?
        + checked_component(minutes, MINUTE_MICROSECONDS)?
        + checked_component(seconds, MICROSECONDS_PER_SECOND)?
        + checked_component(milliseconds, MILLISECONDS_PER_SECOND)?
        + microseconds.0;

    let delta = from_total_microseconds(total_microseconds)?;
    Ok(Value::Ref(vm.heap.allocate(HeapData::TimeDelta(delta))))
}

/// Argument shape for `timedelta(days=0, seconds=0, microseconds=0, *, milliseconds=0, minutes=0, hours=0, weeks=0)`.
///
/// CPython accepts the first three as positional-or-keyword and the rest as
/// keyword-only. All default to 0 so an empty `timedelta()` is legal.
#[derive(FromArgs)]
#[from_args(name = "timedelta")]
struct TimedeltaArgs {
    #[from_args(default)]
    days: DeltaComponent,
    #[from_args(default)]
    seconds: DeltaComponent,
    #[from_args(default)]
    microseconds: DeltaComponent,
    #[from_args(kw_only, default)]
    milliseconds: DeltaComponent,
    #[from_args(kw_only, default)]
    minutes: DeltaComponent,
    #[from_args(kw_only, default)]
    hours: DeltaComponent,
    #[from_args(kw_only, default)]
    weeks: DeltaComponent,
}

/// One `timedelta(...)` constructor component, held as `i128` so the
/// microsecond-normalisation arithmetic in [`init`] cannot wrap.
///
/// Carries its own `FromValue` impl (rather than a generic `i128` one)
/// because the overflow semantics are timedelta-specific: CPython's
/// accumulator converts each component through C int, so ints wider than
/// i64 raise `OverflowError: Python int too large to convert to C int`
/// even though they would fit in i128.
#[derive(Clone, Copy, Default)]
struct DeltaComponent(i128);

impl FromValue for DeltaComponent {
    const EXPECTED_TYPE_NAME: Option<&'static str> = Some("int");

    fn from_value(value: Value, vm: &mut VM<'_>) -> Result<Self, FromValueFail> {
        let result = match value {
            Value::Bool(b) => Ok(Self(i128::from(b))),
            Value::Int(i) => Ok(Self(i128::from(i))),
            _ if is_long_int(&value, vm) => Err(FromValueFail::Raise(ExcType::overflow_c_int())),
            _ => Err(FromValueFail::WrongType),
        };
        value.drop_with(vm);
        result
    }

    fn type_error(got: &str) -> RunError {
        ExcType::type_error_not_integer(got)
    }
}

fn checked_component(value: DeltaComponent, unit_microseconds: i128) -> RunResult<i128> {
    value.0.checked_mul(unit_microseconds).ok_or_else(|| {
        SimpleException::new_msg(ExcType::OverflowError, "timedelta argument overflow while normalizing").into()
    })
}

/// Formats a `TimeDelta` as its Python `repr()` string, e.g. `"datetime.timedelta(days=1, seconds=3600)"`.
///
/// Shared by `TimeDelta::py_repr_fmt` and `timezone.rs` for formatting offsets.
#[must_use]
pub(crate) fn format_repr(delta: &TimeDelta) -> String {
    let (days, seconds, microseconds) = components(delta);
    if days == 0 && seconds == 0 && microseconds == 0 {
        return "datetime.timedelta(0)".to_owned();
    }

    let mut repr = String::from("datetime.timedelta(");
    let mut first = true;
    if days != 0 {
        write!(repr, "days={days}").expect("writing to String cannot fail");
        first = false;
    }
    if seconds != 0 {
        if !first {
            repr.push_str(", ");
        }
        write!(repr, "seconds={seconds}").expect("writing to String cannot fail");
        first = false;
    }
    if microseconds != 0 {
        if !first {
            repr.push_str(", ");
        }
        write!(repr, "microseconds={microseconds}").expect("writing to String cannot fail");
    }
    repr.push(')');
    repr
}

impl HeapItem for TimeDelta {
    fn py_dec_ref_ids(&mut self, _stack: &mut Vec<HeapId>) {}
}

/// `HeapRead`-based dispatch for `TimeDelta`, enabling the `HeapReadOutput` enum to
/// delegate `PyTrait` calls to heap-resident timedeltas.
impl<'h> PyTrait<'h> for HeapObjectRead<'h, TimeDelta> {
    fn py_type(&self, _vm: &VM<'h>) -> Type {
        Type::TimeDelta
    }

    fn py_len(&self, _vm: &VM<'h>) -> Option<usize> {
        None
    }

    fn py_eq_impl(&self, other: &Value, vm: &mut VM<'h>) -> RunResult<Option<bool>> {
        let Some(HeapReadOutput::TimeDelta(other)) = other.read_heap(vm) else {
            return Ok(None);
        };
        Ok(Some(
            total_microseconds(self.get(vm.heap)) == total_microseconds(other.get(vm.heap)),
        ))
    }

    fn py_hash(&self, vm: &mut VM<'h>) -> RunResult<Option<HashValue>> {
        let mut hasher = DefaultHasher::new();
        self.get(vm.heap).hash(&mut hasher);
        Ok(Some(HashValue::new(hasher.finish())))
    }

    fn py_cmp(&self, other: &Self, vm: &mut VM<'h>) -> RunResult<CmpOrder> {
        Ok(CmpOrder::Ordered(
            total_microseconds(self.get(vm.heap)).cmp(&total_microseconds(other.get(vm.heap))),
        ))
    }

    fn py_bool(&self, vm: &mut VM<'h>) -> RunResult<bool> {
        Ok(total_microseconds(self.get(vm.heap)) != 0)
    }

    fn py_repr_fmt(&self, f: &mut impl Write, vm: &mut VM<'h>, _heap_ids: &mut LazyHeapSet) -> RunResult<()> {
        f.write_str(&format_repr(self.get(vm.heap)))?;
        Ok(())
    }

    fn py_str(&self, vm: &mut VM<'h>) -> RunResult<Value> {
        let (days, seconds, microseconds) = components(self.get(vm.heap));
        let hours = seconds / SECONDS_PER_HOUR;
        let minutes = (seconds % SECONDS_PER_HOUR) / SECONDS_PER_MINUTE;
        let second = seconds % SECONDS_PER_MINUTE;
        let time = if microseconds == 0 {
            format!("{hours}:{minutes:02}:{second:02}")
        } else {
            format!("{hours}:{minutes:02}:{second:02}.{microseconds:06}")
        };

        let s = if days == 0 {
            time
        } else {
            let day_word = if days.abs() == 1 { "day" } else { "days" };
            format!("{days} {day_word}, {time}")
        };
        Ok(allocate_string(s, vm.heap))
    }

    /// `-delta` — `from_total_microseconds` is fallible, though no in-range
    /// value can overflow it here: the bounds are `±999999999` days, so every
    /// negation lands back inside them.
    fn py_neg_impl(&self, vm: &mut VM<'h>) -> RunResult<Option<Value>> {
        let negated = from_total_microseconds(-total_microseconds(self.get(vm.heap)))?;
        Ok(Some(Value::Ref(vm.heap.allocate(HeapData::TimeDelta(negated)))))
    }

    /// `+delta` is the identity, so hand back this same immutable value. The
    /// caller owns the result, hence the extra reference.
    fn py_pos_impl(&self, vm: &mut VM<'h>) -> RunResult<Option<Value>> {
        Ok(Some(self.clone_value(vm.heap)))
    }

    fn py_add_impl(&self, other: &Value, vm: &mut VM<'h>) -> RunResult<Option<Value>> {
        match other.read_heap(vm) {
            Some(HeapReadOutput::Date(other)) => Ok(date::py_add(*other.get(vm.heap), *self.get(vm.heap), vm.heap)),
            Some(HeapReadOutput::DateTime(other)) => {
                let other = other.get(vm.heap).clone();
                let value = *self.get(vm.heap);
                Ok(datetime::py_add(&other, &value, vm.heap))
            }
            Some(HeapReadOutput::TimeDelta(other)) => {
                let total = total_microseconds(self.get(vm.heap)).checked_add(total_microseconds(other.get(vm.heap)));
                let Some(total) = total else { return Ok(None) };
                let Ok(result) = from_total_microseconds(total) else {
                    return Ok(None);
                };
                Ok(Some(Value::Ref(vm.heap.allocate(HeapData::TimeDelta(result)))))
            }
            _ => Ok(None),
        }
    }

    fn py_sub_impl(&self, other: &Value, vm: &mut VM<'h>) -> RunResult<Option<Value>> {
        let Some(HeapReadOutput::TimeDelta(other)) = other.read_heap(vm) else {
            return Ok(None);
        };
        let total = total_microseconds(self.get(vm.heap)).checked_sub(total_microseconds(other.get(vm.heap)));
        let Some(total) = total else { return Ok(None) };
        let Ok(result) = from_total_microseconds(total) else {
            return Ok(None);
        };
        Ok(Some(Value::Ref(vm.heap.allocate(HeapData::TimeDelta(result)))))
    }

    fn py_mul_impl(&self, other: &Value, vm: &mut VM<'h>) -> RunResult<Option<Value>> {
        let multiplier = match other {
            Value::Int(value) => i128::from(*value),
            Value::Bool(value) => i128::from(*value),
            _ => return Ok(None),
        };
        let total = total_microseconds(self.get(vm.heap))
            .checked_mul(multiplier)
            .ok_or_else(|| SimpleException::new_msg(ExcType::OverflowError, "timedelta multiplication overflow"))?;
        let result = from_total_microseconds(total)?;
        Ok(Some(Value::Ref(vm.heap.allocate(HeapData::TimeDelta(result)))))
    }

    fn py_rmul_impl(&self, other: &Value, vm: &mut VM<'h>) -> RunResult<Option<Value>> {
        self.py_mul_impl(other, vm)
    }

    fn py_truediv_impl(&self, other: &Value, vm: &mut VM<'h>) -> RunResult<Option<Value>> {
        // `td / td` is a plain ratio, so it yields a float rather than a duration.
        if let Some(rhs) = rhs_microseconds(other, vm)? {
            let ratio = total_microseconds(self.get(vm.heap)) as f64 / rhs as f64;
            return Ok(Some(Value::Float(ratio)));
        }
        let divisor = match other {
            Value::Int(0) | Value::Bool(false) => return Err(ExcType::zero_division().into()),
            Value::Int(value) => i128::from(*value),
            Value::Bool(true) => 1,
            _ => return Ok(None),
        };
        let total = total_microseconds(self.get(vm.heap));
        let result = div_microseconds_round_ties_even(total, divisor);
        let result = from_total_microseconds(result)?;
        Ok(Some(Value::Ref(vm.heap.allocate(HeapData::TimeDelta(result)))))
    }

    fn py_floordiv_impl(&self, other: &Value, vm: &mut VM<'h>) -> RunResult<Option<Value>> {
        // `td // td` counts whole divisors, so it yields an int.
        if let Some(rhs) = rhs_microseconds(other, vm)? {
            let (quotient, _) = floor_div_rem(total_microseconds(self.get(vm.heap)), rhs);
            return Ok(Some(int_from_microseconds(quotient, vm.heap)));
        }
        let divisor = match other {
            Value::Int(0) | Value::Bool(false) => return Err(ExcType::zero_division().into()),
            Value::Int(value) => i128::from(*value),
            Value::Bool(true) => 1,
            _ => return Ok(None),
        };
        let total = total_microseconds(self.get(vm.heap));
        let (quotient, _) = floor_div_rem(total, divisor);
        let result = from_total_microseconds(quotient)?;
        Ok(Some(Value::Ref(vm.heap.allocate(HeapData::TimeDelta(result)))))
    }

    fn py_mod_impl(&self, other: &Value, vm: &mut VM<'h>) -> RunResult<Option<Value>> {
        // Only defined against another timedelta; `td % int` is a TypeError in
        // CPython, so anything else falls through to the caller's error.
        let Some(rhs) = rhs_microseconds(other, vm)? else {
            return Ok(None);
        };
        let (_, remainder) = floor_div_rem(total_microseconds(self.get(vm.heap)), rhs);
        let result = from_total_microseconds(remainder)?;
        Ok(Some(Value::Ref(vm.heap.allocate(HeapData::TimeDelta(result)))))
    }

    fn py_divmod_impl(&self, other: &Value, vm: &mut VM<'h>) -> RunResult<Option<Value>> {
        // Like `%`, only defined against another timedelta. It pairs the whole
        // count `//` yields with the duration `%` leaves over.
        let Some(rhs) = rhs_microseconds(other, vm)? else {
            return Ok(None);
        };
        let (quotient, remainder) = floor_div_rem(total_microseconds(self.get(vm.heap)), rhs);
        let quotient = int_from_microseconds(quotient, vm.heap);
        let remainder = allocate_micros(remainder, vm.heap);
        Ok(Some(allocate_tuple(smallvec![quotient, remainder], vm.heap)))
    }

    fn py_call_attr(&mut self, vm: &mut VM<'h>, attr: &EitherStr, args: ArgValues) -> RunResult<CallResult> {
        if attr.static_string(vm.interns) == Some(StaticStrings::TotalSeconds) {
            // Copy the TimeDelta to release the HeapRead borrow before checking args
            let td = *self.get(vm.heap);
            args.check_zero_args("timedelta.total_seconds", vm.heap)?;
            return Ok(CallResult::Value(Value::Float(total_seconds(&td))));
        }
        Err(ExcType::attribute_error_method(Type::TimeDelta, attr, args, vm))
    }

    fn py_getattr(&self, attr: &EitherStr, vm: &mut VM<'h>) -> RunResult<Option<CallResult>> {
        let (days, seconds, microseconds) = components(self.get(vm.heap));
        match attr.static_string(vm.interns) {
            Some(StaticStrings::Days) => Ok(Some(CallResult::Value(Value::Int(i64::from(days))))),
            Some(StaticStrings::Seconds) => Ok(Some(CallResult::Value(Value::Int(i64::from(seconds))))),
            Some(StaticStrings::Microseconds) => Ok(Some(CallResult::Value(Value::Int(i64::from(microseconds))))),
            _ => Ok(None),
        }
    }
}

#[cfg(test)]
mod stored_duration_compatibility_tests {
    use std::mem::size_of;

    use super::*;

    // The original storage/newtype shape, retained as the differential oracle
    // while calendar arithmetic still uses the explicit Chrono adapter.
    #[derive(Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
    #[serde(rename = "TimeDelta")]
    struct OriginalTimeDelta(ChronoTimeDelta);

    fn hash(value: &impl Hash) -> u64 {
        let mut hasher = DefaultHasher::new();
        value.hash(&mut hasher);
        hasher.finish()
    }

    fn encode(value: &impl serde::Serialize) -> Vec<u8> {
        let mut bytes = Vec::new();
        value
            .serialize(&mut minicbor_serde::Serializer::new(&mut bytes))
            .unwrap();
        bytes
    }

    fn compare_original(seconds: i64, nanoseconds: i32) {
        let old = u32::try_from(nanoseconds)
            .ok()
            .and_then(|nanos| ChronoTimeDelta::new(seconds, nanos));
        let current = TimeDelta::from_stored_parts(seconds, nanoseconds);
        assert_eq!(current.is_some(), old.is_some(), "{seconds}/{nanoseconds}");
        let wire = serde_json::to_string(&(seconds, nanoseconds)).unwrap();
        assert_eq!(serde_json::from_str::<OriginalTimeDelta>(&wire).is_ok(), old.is_some());
        assert_eq!(serde_json::from_str::<TimeDelta>(&wire).is_ok(), old.is_some());
        if let (Some(old), Some(current)) = (old, current) {
            let original = OriginalTimeDelta(old);
            assert_eq!(hash(&current), hash(&original));
            assert_eq!(
                serde_json::to_string(&current).unwrap(),
                serde_json::to_string(&original).unwrap()
            );
            let before = encode(&original);
            let after = encode(&current);
            assert_eq!(after, before);
            let decoded =
                <TimeDelta as serde::Deserialize>::deserialize(&mut minicbor_serde::Deserializer::new(&before))
                    .unwrap();
            assert_eq!(decoded, current);
            let decoded =
                <OriginalTimeDelta as serde::Deserialize>::deserialize(&mut minicbor_serde::Deserializer::new(&after))
                    .unwrap();
            assert_eq!(decoded, original);
            assert_eq!(chrono_delta(&current), Some(old));
            assert_eq!(
                total_microseconds(&current),
                i128::from(old.num_seconds()) * MICROSECONDS_PER_SECOND + i128::from(old.subsec_nanos() / 1_000),
            );
        }
    }

    #[test]
    fn integer_duration_preserves_original_codec_hash_bounds_and_fractional_truncation() {
        const MAX_SECONDS: i64 = i64::MAX / 1_000;
        assert_eq!(size_of::<TimeDelta>(), size_of::<OriginalTimeDelta>());
        for seconds in [
            i64::MIN,
            -MAX_SECONDS - 2,
            -MAX_SECONDS - 1,
            -86_399_999_913_600,
            -86_400,
            -2,
            -1,
            0,
            1,
            86_400,
            86_399_999_999_999,
            MAX_SECONDS,
            MAX_SECONDS + 1,
            i64::MAX,
        ] {
            for nanos in [
                i32::MIN,
                -1,
                0,
                1,
                999,
                1_000,
                192_999_999,
                193_000_000,
                807_000_000,
                807_000_001,
                999_999_999,
                1_000_000_000,
                i32::MAX,
            ] {
                compare_original(seconds, nanos);
            }
        }
        let mut sample = 0x4d4f_4e54_5900_bc05_u64;
        for _ in 0..4_096 {
            sample = sample.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
            let seconds = i64::try_from(sample % 172_799_999_999_999).unwrap() - 86_399_999_999_999;
            sample = sample.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
            let nanos = i32::try_from(sample % 1_000_000_000).unwrap();
            compare_original(seconds, nanos);
        }
    }

    #[test]
    fn integer_duration_preserves_original_malformed_tuple_refusals() {
        for wire in [
            "null",
            "{}",
            "[]",
            "[0]",
            "[0,0,0]",
            "[0,null]",
            "[0,0.5]",
            "[0,2147483648]",
            "[9223372036854775808,0]",
        ] {
            assert!(serde_json::from_str::<OriginalTimeDelta>(wire).is_err(), "{wire}");
            assert!(serde_json::from_str::<TimeDelta>(wire).is_err(), "{wire}");
        }
    }
}
