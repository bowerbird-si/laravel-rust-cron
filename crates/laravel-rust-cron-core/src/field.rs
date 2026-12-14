// Ported from dragonmantank/cron-expression v3.6.1 (MIT License).
use jiff::{Span, ZonedDateTime, civil::Date};

use crate::{CronError, FieldPosition, MAX_FIELD_LEN, MAX_LIST_ITEMS};
use FieldPosition::{DayOfMonth, DayOfWeek, Hour, Minute, Month};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Field {
    pub(super) text: String,
    rules: Vec<Rule>,
    // PHP expands hour and minute fields separately when choosing the next jump.
    pub(super) targets: Vec<i8>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Rule {
    Any,
    Values {
        first: i8,
        last: i8,
        step: i8,
        sunday_seven: bool,
    },
    LastDay,
    LastWeekday,
    NearestWeekday(i8),
    LastOccurrence(i8),
    NthOccurrence {
        weekday: i8,
        nth: i8,
    },
}

impl Field {
    pub(super) fn parse(position: FieldPosition, text: &str) -> Result<Self, CronError> {
        // A 129-item list of one-byte values is 257 bytes, so check the
        // list ceiling first without scanning beyond the field length limit.
        let separators = text
            .bytes()
            .take(MAX_FIELD_LEN + 1)
            .filter(|&b| b == b',')
            .count();
        if separators >= MAX_LIST_ITEMS {
            return Err(CronError::TooManyListItems(position));
        }
        if text.len() > MAX_FIELD_LEN {
            return Err(CronError::FieldTooLong(position));
        }
        let mut items: Vec<_> = text.split(',').collect();
        let invalid = || CronError::InvalidField {
            position,
            value: text.into(),
        };
        if (position == DayOfMonth && items.len() > 1 && text.contains(['L', 'W']))
            || (text.contains('?') && !(text == "?" && matches!(position, DayOfMonth | DayOfWeek)))
        {
            return Err(invalid());
        }
        if position == Minute {
            // PHP's regular sort compares numbers numerically and other pairs as strings.
            // Insertion sort handles the mixed comparison without requiring a total order.
            for index in 1..items.len() {
                let mut current = index;
                while current > 0 && minute_item_less(items[current], items[current - 1]) {
                    items.swap(current, current - 1);
                    current -= 1;
                }
            }
        }
        let mut rules = Vec::with_capacity(items.len());
        let mut targets = Vec::new();
        for item in items {
            let rule = Rule::parse(position, item).ok_or_else(invalid)?;
            if matches!(position, Hour | Minute) && text != "*" {
                if let Some((_, step)) = item.split_once('/')
                    && let Some(step) = parse_step(step)
                    && step >= i64::from(bounds(position).1)
                {
                    // The jump uses >= rangeEnd, while satisfaction uses > rangeEnd.
                    targets.push(wrapped_step(position, step));
                } else {
                    match rule {
                        Rule::Values {
                            first, last, step, ..
                        } => {
                            targets.extend((first..=last).step_by(step as usize));
                        }
                        Rule::Any => targets.push(0), // PHP casts an individual list's "*" to 0.
                        _ => {}
                    }
                }
            }
            rules.push(rule);
        }
        Ok(Self {
            text: text.into(),
            rules,
            targets,
        })
    }

    pub(super) fn unconstrained(&self) -> bool {
        matches!(self.text.as_str(), "*" | "?")
    }

    pub(super) fn matches(&self, date: &ZonedDateTime, value: i8) -> bool {
        self.rules.iter().any(|rule| rule.matches(date, value))
    }
}

impl Rule {
    fn parse(position: FieldPosition, item: &str) -> Option<Self> {
        if matches!(item, "*" | "?") {
            return Some(Self::Any);
        }
        if position == DayOfMonth {
            match item {
                "L" => return Some(Self::LastDay),
                "LW" => return Some(Self::LastWeekday),
                _ => {}
            }
            if let Some(day) = item.strip_suffix('W') {
                return Some(Self::NearestWeekday(field_value(position, day)?));
            }
        }
        if position == DayOfWeek {
            if let Some(weekday) = item.strip_suffix('L') {
                return Some(Self::LastOccurrence(field_value(position, weekday)? % 7));
            }
            if let Some((weekday, nth)) = item.split_once('#') {
                let nth = numeric_value(nth, 1, 5)?;
                let weekday = if weekday == "0" {
                    7
                } else {
                    field_value(position, weekday)?
                };
                return Some(Self::NthOccurrence { weekday, nth });
            }
        }
        let (range, step) = match item.split_once('/') {
            Some((range, step)) => (range, Some(parse_step(step)?)),
            None => (item, None),
        };
        let (min, max) = bounds(position);
        let mut sunday_seven = false;
        let (first, last) = if range == "*" {
            (min, max)
        } else if let Some((from, to)) = range.split_once('-') {
            let mut first = field_value(position, from)?;
            let mut last = field_value(position, to)?;
            if position == DayOfWeek {
                if from == "7" {
                    first = 0;
                    sunday_seven = to.contains('7');
                } else if to == "0" {
                    last = 7;
                    sunday_seven = true;
                } else {
                    sunday_seven = from.contains('7') || to.contains('7');
                }
            }
            if step.is_some() {
                // isInIncrementsOfRanges casts endpoints before converting literals.
                if literal(position, from).is_some() {
                    first = 0;
                }
                if literal(position, to).is_some() {
                    last = 0;
                }
                if !(min..=max).contains(&first) || !(min..=max).contains(&last) {
                    return Some(Self::Values {
                        first: 1,
                        last: 0,
                        step: 1,
                        sunday_seven,
                    });
                }
            }
            (first, last)
        } else {
            if step.is_some() {
                return None;
            }
            let value = field_value(position, range)?;
            sunday_seven =
                position == DayOfWeek && (range.contains('7') || literal(position, range) == Some(7));
            (value, value)
        };
        if let Some(step) = step {
            if position == DayOfWeek && item.split_once('/').is_some_and(|(_, raw)| raw.contains('7')) {
                sunday_seven = true;
            }
            if first <= last && step > i64::from(max) {
                let value = wrapped_step(position, step);
                return Some(Self::Values {
                    first: value,
                    last: value,
                    step: 1,
                    sunday_seven,
                });
            }
            let step = step.unsigned_abs().min(i8::MAX as u64) as i8;
            return Some(Self::Values {
                first,
                last,
                step,
                sunday_seven,
            });
        }
        Some(Self::Values {
            first,
            last,
            step: 1,
            sunday_seven,
        })
    }

    fn matches(&self, date: &ZonedDateTime, value: i8) -> bool {
        match *self {
            Self::Any => true,
            Self::Values {
                first,
                last,
                step,
                sunday_seven,
            } => {
                let value = if sunday_seven && value == 0 { 7 } else { value };
                (first..=last).contains(&value) && (value - first) % step == 0
            }
            Self::LastDay => date.day() == date.days_in_month(),
            Self::LastWeekday => nearest_weekday(date.date(), date.days_in_month()),
            Self::NearestWeekday(day) => nearest_weekday(date.date(), day),
            Self::LastOccurrence(weekday) => value == weekday && date.days_in_month() - date.day() < 7,
            Self::NthOccurrence { weekday, nth } => {
                date.weekday().to_monday_one_offset() == weekday && (date.day() - 1) / 7 + 1 == nth
            }
        }
    }
}

fn nearest_weekday(date: Date, day: i8) -> bool {
    let first = date.first_of_month();
    let Ok(target) = first.checked_add(Span::new().days(day - 1)) else {
        return false;
    };
    if target.weekday().to_monday_one_offset() < 6 {
        return date.day() == target.day();
    }
    [-1, 1, -2, 2]
        .into_iter()
        .map(|offset| day + offset)
        .filter(|adjusted| (1..=target.days_in_month()).contains(adjusted))
        .filter_map(|adjusted| first.with().day(adjusted).build().ok())
        .find(|candidate| candidate.weekday().to_monday_one_offset() < 6)
        .is_some_and(|candidate| candidate == date)
}

fn bounds(position: FieldPosition) -> (i8, i8) {
    match position {
        Minute => (0, 59),
        Hour => (0, 23),
        DayOfMonth => (1, 31),
        Month => (1, 12),
        DayOfWeek => (0, 7),
    }
}

fn wrapped_step(position: FieldPosition, step: i64) -> i8 {
    let (min, max) = bounds(position);
    min + (step % i64::from(max - min + 1)) as i8
}

fn field_value(position: FieldPosition, value: &str) -> Option<i8> {
    let (min, max) = bounds(position);
    literal(position, value).or_else(|| {
        if value.contains('.') || value.starts_with('-') {
            return None;
        }
        numeric_value(value, min, max)
    })
}

fn literal(position: FieldPosition, value: &str) -> Option<i8> {
    let names: &[&str] = match position {
        Month => &[
            "JAN", "FEB", "MAR", "APR", "MAY", "JUN", "JUL", "AUG", "SEP", "OCT", "NOV", "DEC",
        ],
        DayOfWeek => &["MON", "TUE", "WED", "THU", "FRI", "SAT", "SUN"],
        _ => return None,
    };
    names
        .iter()
        .position(|name| name.eq_ignore_ascii_case(value))
        .map(|index| (index + 1) as i8)
}

fn numeric_value(value: &str, min: i8, max: i8) -> Option<i8> {
    if value.is_empty() || !value.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let number = value.parse::<u16>().ok()?;
    (u16::try_from(min).ok()?..=u16::try_from(max).ok()?)
        .contains(&number)
        .then_some(number as i8)
}

fn parse_step(value: &str) -> Option<i64> {
    if value.is_empty() || value.starts_with('0') || !value.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    value.parse::<i64>().ok().filter(|&step| step > 0)
}

fn minute_item_less(left: &str, right: &str) -> bool {
    match (left.parse::<u32>(), right.parse::<u32>()) {
        (Ok(left), Ok(right)) => left < right,
        _ => left < right,
    }
}
