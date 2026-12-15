//! Compatibility parsing only; calendar search is provided by maintained Croner.
//! Syntax combinators adapted from cron 0.13.0 parsing.rs, Zack Slayton (MIT).
/*
The MIT License (MIT)

Copyright (c) 2015 Zack Slayton

Permission is hereby granted, free of charge, to any
person obtaining a copy of this software and associated
documentation files (the "Software"), to deal in the
Software without restriction, including without
limitation the rights to use, copy, modify, merge,
publish, distribute, sublicense, and/or sell copies of
the Software, and to permit persons to whom the Software
is furnished to do so, subject to the following
conditions:

The above copyright notice and this permission notice
shall be included in all copies or substantial portions
of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF
ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED
TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A
PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT
SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY
CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION
OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR
IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER
DEALINGS IN THE SOFTWARE.
*/
use nom::{
    IResult,
    branch::alt,
    bytes::complete::tag,
    character::complete::{alpha1, digit1, multispace0},
    combinator::{all_consuming, eof, map, map_res, opt},
    multi::separated_list1,
    sequence::{delimited, separated_pair, terminated, tuple},
};
use std::collections::BTreeSet;
use std::str::FromStr;
#[derive(Debug, PartialEq)]
enum Specifier {
    All,
    Point(u32),
    Range(u32, u32),
    NamedRange(String, String),
}
#[derive(Debug, PartialEq)]
enum RootSpecifier {
    Specifier(Specifier),
    Period(Specifier, u32),
    NamedPoint(String),
}
impl From<Specifier> for RootSpecifier {
    fn from(value: Specifier) -> Self {
        Self::Specifier(value)
    }
}
struct Field {
    specifiers: Vec<RootSpecifier>,
}
fn ordinal(i: &str) -> IResult<&str, u32> {
    map_res(delimited(multispace0, digit1, multispace0), u32::from_str)(i)
}

fn name(i: &str) -> IResult<&str, String> {
    map(
        delimited(multispace0, alpha1, multispace0),
        ToOwned::to_owned,
    )(i)
}

fn point(i: &str) -> IResult<&str, Specifier> {
    let (i, o) = ordinal(i)?;
    Ok((i, Specifier::Point(o)))
}

fn named_point(i: &str) -> IResult<&str, RootSpecifier> {
    let (i, n) = name(i)?;
    Ok((i, RootSpecifier::NamedPoint(n)))
}

fn period(i: &str) -> IResult<&str, RootSpecifier> {
    map(
        separated_pair(specifier, tag("/"), ordinal),
        |(start, step)| RootSpecifier::Period(start, step),
    )(i)
}

fn period_with_any(i: &str) -> IResult<&str, RootSpecifier> {
    map(
        separated_pair(specifier_with_any, tag("/"), ordinal),
        |(start, step)| RootSpecifier::Period(start, step),
    )(i)
}

fn range(i: &str) -> IResult<&str, Specifier> {
    map(
        separated_pair(ordinal, tag("-"), ordinal),
        |(start, end)| Specifier::Range(start, end),
    )(i)
}

fn named_range(i: &str) -> IResult<&str, Specifier> {
    map(separated_pair(name, tag("-"), name), |(start, end)| {
        Specifier::NamedRange(start, end)
    })(i)
}

fn all(i: &str) -> IResult<&str, Specifier> {
    let (i, _) = tag("*")(i)?;
    Ok((i, Specifier::All))
}

fn any(i: &str) -> IResult<&str, Specifier> {
    let (i, _) = tag("?")(i)?;
    Ok((i, Specifier::All))
}

fn specifier(i: &str) -> IResult<&str, Specifier> {
    alt((all, range, point, named_range))(i)
}

fn specifier_with_any(i: &str) -> IResult<&str, Specifier> {
    alt((any, specifier))(i)
}

fn root_specifier(i: &str) -> IResult<&str, RootSpecifier> {
    alt((period, map(specifier, RootSpecifier::from), named_point))(i)
}

fn root_specifier_with_any(i: &str) -> IResult<&str, RootSpecifier> {
    alt((
        period_with_any,
        map(specifier_with_any, RootSpecifier::from),
        named_point,
    ))(i)
}

fn root_specifier_list(i: &str) -> IResult<&str, Vec<RootSpecifier>> {
    let list = separated_list1(tag(","), root_specifier);
    let single_item = map(root_specifier, |spec| vec![spec]);
    delimited(multispace0, alt((list, single_item)), multispace0)(i)
}

fn root_specifier_list_with_any(i: &str) -> IResult<&str, Vec<RootSpecifier>> {
    let list = separated_list1(tag(","), root_specifier_with_any);
    let single_item = map(root_specifier_with_any, |spec| vec![spec]);
    delimited(multispace0, alt((list, single_item)), multispace0)(i)
}

fn field(i: &str) -> IResult<&str, Field> {
    let (i, specifiers) = root_specifier_list(i)?;
    Ok((i, Field { specifiers }))
}

fn field_with_any(i: &str) -> IResult<&str, Field> {
    let (i, specifiers) = root_specifier_list_with_any(i)?;
    Ok((i, Field { specifiers }))
}

fn named_ordinal(value: &str, field: usize) -> Option<(u32, bool)> {
    if !value.is_empty() && value.bytes().all(|b| b.is_ascii_digit()) {
        return value.parse().ok().map(|n| (n, false));
    }
    if !value.bytes().all(|b| b.is_ascii_alphabetic()) {
        return None;
    }
    let name = value.to_ascii_lowercase();
    let number = match (field, name.as_str()) {
        (4, "jan" | "january") => 1,
        (4, "feb" | "february") => 2,
        (4, "mar" | "march") => 3,
        (4, "apr" | "april") => 4,
        (4, "may") => 5,
        (4, "jun" | "june") => 6,
        (4, "jul" | "july") => 7,
        (4, "aug" | "august") => 8,
        (4, "sep" | "september") => 9,
        (4, "oct" | "october") => 10,
        (4, "nov" | "november") => 11,
        (4, "dec" | "december") => 12,
        (5, "sun" | "sunday") => 1,
        (5, "mon" | "monday") => 2,
        (5, "tue" | "tues" | "tuesday") => 3,
        (5, "wed" | "wednesday") => 4,
        (5, "thu" | "thurs" | "thursday") => 5,
        (5, "fri" | "friday") => 6,
        (5, "sat" | "saturday") => 7,
        _ => return None,
    };
    Some((number, true))
}

fn specifier_range(value: Specifier, field: usize, min: u32, max: u32) -> Option<(u32, u32)> {
    match value {
        Specifier::All => Some((min, max)),
        Specifier::Point(n) => Some((n, n)),
        Specifier::Range(a, b) => Some((a, b)),
        Specifier::NamedRange(a, b) => {
            Some((named_ordinal(&a, field)?.0, named_ordinal(&b, field)?.0))
        }
    }
}
fn expand(value: Field, field: usize, min: u32, max: u32) -> Result<String, ()> {
    let mut values = BTreeSet::new();
    for value in value.specifiers {
        let (first, last, step) = match value {
            RootSpecifier::NamedPoint(name) => {
                let n = named_ordinal(&name, field).ok_or(())?.0;
                (n, n, 1)
            }
            RootSpecifier::Specifier(spec) => {
                let (a, b) = specifier_range(spec, field, min, max).ok_or(())?;
                (a, b, 1)
            }
            RootSpecifier::Period(spec, step) => {
                if step == 0 || step > max {
                    return Err(());
                }
                let (a, b) = match spec {
                    Specifier::Point(n) => (n, max),
                    other => specifier_range(other, field, min, max).ok_or(())?,
                };
                (a, b, step)
            }
        };
        if first < min || last > max || first > last {
            return Err(());
        }
        values.extend((first..=last).step_by(step as usize));
    }
    if values.is_empty() {
        return Err(());
    }
    Ok(values
        .into_iter()
        .map(|n| n.to_string())
        .collect::<Vec<_>>()
        .join(","))
}
fn longhand(i: &str) -> IResult<&str, String> {
    let fields = tuple((
        map_res(field, |f| expand(f, 0, 0, 59)),
        map_res(field, |f| expand(f, 1, 0, 59)),
        map_res(field, |f| expand(f, 2, 0, 23)),
        map_res(field_with_any, |f| expand(f, 3, 1, 31)),
        map_res(field, |f| expand(f, 4, 1, 12)),
        map_res(field_with_any, |f| expand(f, 5, 1, 7)),
        opt(map_res(field, |f| expand(f, 6, 1970, 2100))),
    ));
    map(terminated(fields, eof), |(s, m, h, d, mo, w, y)| {
        [
            s,
            m,
            h,
            d,
            mo,
            w,
            y.unwrap_or_else(|| {
                (1970..=2100)
                    .map(|n| n.to_string())
                    .collect::<Vec<_>>()
                    .join(",")
            }),
        ]
        .join(" ")
    })(i)
}
pub(super) fn expand_normalized(expression: &str) -> Option<String> {
    if expression.split_whitespace().count() != 7 {
        return None;
    }
    all_consuming(longhand)(expression)
        .ok()
        .map(|(_, value)| value)
}
