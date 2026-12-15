// Ported from dragonmantank/cron-expression v3.6.1 (MIT License).
use jiff::{SignedDuration, ZonedDateTime, fmt::temporal::DateTimeParser, tz::TimeZone};

use crate::{CronError, CronExpression, FieldPosition, MAX_MULTIPLE_RUN_DATES, field::Field};
use FieldPosition::{DayOfMonth, DayOfWeek, Hour, Minute, Month};

/// Options for one run date. PHP: arguments to `CronExpression::getNextRunDate`
/// and `CronExpression::getPreviousRunDate`.
///
/// For example, `RunOptions::default().nth(1).allow_current(true)` skips one matching minute.
#[derive(Clone, Debug, Default)]
pub struct RunOptions {
    nth: usize,
    allow_current: bool,
    timezone: Option<TimeZone>,
}

impl RunOptions {
    /// Skip `nth` matching instants. For example, `nth(1)` returns the second match.
    /// PHP: the `$nth` argument to `CronExpression::getRunDate`.
    pub fn nth(mut self, nth: usize) -> Self {
        self.nth = nth;
        self
    }

    /// Include the current minute if it matches, for example `allow_current(true)`.
    /// PHP: the `$allowCurrentDate` argument to `CronExpression::getRunDate`.
    pub fn allow_current(mut self, allow: bool) -> Self {
        self.allow_current = allow;
        self
    }

    /// Evaluate in the given timezone, for example `TimeZone::UTC`.
    /// PHP: the `$timeZone` argument to `CronExpression::getRunDate`.
    pub fn timezone(mut self, timezone: TimeZone) -> Self {
        self.timezone = Some(timezone);
        self
    }
}

/// Options for a sequence. PHP: arguments to `CronExpression::getMultipleRunDates`.
///
/// For example, `MultipleRunOptions::default().invert(true)` lists earlier matches.
#[derive(Clone, Debug, Default)]
pub struct MultipleRunOptions {
    invert: bool,
    allow_current: bool,
    timezone: Option<TimeZone>,
}

impl MultipleRunOptions {
    /// Search backward with `invert(true)`. The default searches forward.
    /// PHP: the `$invert` argument to `CronExpression::getMultipleRunDates`.
    pub fn invert(mut self, invert: bool) -> Self {
        self.invert = invert;
        self
    }

    /// Include the current minute if it matches, for example `allow_current(true)`.
    /// PHP: the `$allowCurrentDate` argument to `CronExpression::getMultipleRunDates`.
    pub fn allow_current(mut self, allow: bool) -> Self {
        self.allow_current = allow;
        self
    }

    /// Evaluate in the given timezone, for example `TimeZone::UTC`.
    /// PHP: the `$timeZone` argument to `CronExpression::getMultipleRunDates`.
    pub fn timezone(mut self, timezone: TimeZone) -> Self {
        self.timezone = Some(timezone);
        self
    }
}

const MAX_TIMEZONE_NAME_LEN: usize = 128;

/// Resolve a timezone name such as `America/New_York` or a fixed offset such as `+05:45`.
/// PHP: `DateTimeZone::__construct`.
pub fn resolve_timezone(tz_name: &str) -> Result<TimeZone, CronError> {
    if tz_name.len() > MAX_TIMEZONE_NAME_LEN {
        return Err(CronError::InvalidTimezone(
            tz_name.chars().take(MAX_TIMEZONE_NAME_LEN).collect(),
        ));
    }
    DateTimeParser::new()
        .parse_time_zone(tz_name)
        .map_err(|_| CronError::InvalidTimezone(tz_name.into()))
}

impl CronExpression {
    /// Check the current local minute, ignoring seconds. For example, `@hourly` is due at 09:00:30.
    /// PHP: `CronExpression::isDue`.
    pub fn is_due(&self, current_time: &ZonedDateTime) -> bool {
        if self.max_iteration_count == 0 {
            return false;
        }
        let Some(current) = truncate_minute(current_time) else {
            return false;
        };
        if !self.field(Month).matches(&current, current.month()) {
            return false;
        }
        let dom = self.field(DayOfMonth);
        let dow = self.field(DayOfWeek);
        let day_matches = if dom.unconstrained() {
            dow.matches(&current, current.weekday().to_sunday_zero_offset())
        } else if dow.unconstrained() {
            dom.matches(&current, current.day())
        } else {
            dom.matches(&current, current.day())
                || dow.matches(&current, current.weekday().to_sunday_zero_offset())
        };
        day_matches
            && hour_matches(self.field(Hour), &current, false)
            && self.field(Minute).matches(&current, current.minute())
    }

    /// Check the current minute in a supplied zone, for example `TimeZone::UTC`.
    /// PHP: `CronExpression::isDue` with `$timeZone`.
    pub fn is_due_in(&self, current_time: &ZonedDateTime, tz: &TimeZone) -> bool {
        self.is_due(&current_time.with_time_zone(tz.clone()))
    }

    /// Check the current minute in a named zone such as `Europe/Brussels`.
    /// PHP: `CronExpression::isDue` with `$timeZone`.
    pub fn is_due_in_tz(&self, current_time: &ZonedDateTime, tz_name: &str) -> Result<bool, CronError> {
        Ok(self.is_due_in(current_time, &resolve_timezone(tz_name)?))
    }

    /// Find the next match after the current minute. For example, `@hourly` advances 09:00 to 10:00.
    /// PHP: `CronExpression::getNextRunDate`.
    pub fn next_run_date(&self, current_time: &ZonedDateTime) -> Result<ZonedDateTime, CronError> {
        self.next_run_date_with(current_time, &RunOptions::default())
    }

    /// Find a future match using options such as `RunOptions::default().nth(1)`.
    /// PHP: `CronExpression::getNextRunDate`.
    pub fn next_run_date_with(
        &self,
        current_time: &ZonedDateTime,
        options: &RunOptions,
    ) -> Result<ZonedDateTime, CronError> {
        self.run_date_with(current_time, options, false)
    }

    /// Find the previous match before the current minute. For example, `@hourly` takes 09:00 to 08:00.
    /// PHP: `CronExpression::getPreviousRunDate`.
    pub fn previous_run_date(&self, current_time: &ZonedDateTime) -> Result<ZonedDateTime, CronError> {
        self.previous_run_date_with(current_time, &RunOptions::default())
    }

    /// Find a past match using options such as `RunOptions::default().nth(1)`.
    /// PHP: `CronExpression::getPreviousRunDate`.
    pub fn previous_run_date_with(
        &self,
        current_time: &ZonedDateTime,
        options: &RunOptions,
    ) -> Result<ZonedDateTime, CronError> {
        self.run_date_with(current_time, options, true)
    }

    /// Collect up to `total` matches, stopping early if no further match can be found.
    /// For example, request 3 with `MultipleRunOptions::default()` for the next three matches.
    /// PHP: `CronExpression::getMultipleRunDates`.
    pub fn multiple_run_dates(
        &self,
        total: usize,
        current_time: &ZonedDateTime,
        options: &MultipleRunOptions,
    ) -> Result<Vec<ZonedDateTime>, CronError> {
        if total > MAX_MULTIPLE_RUN_DATES {
            return Err(CronError::InvalidMultipleRunCount(total));
        }

        let mut dates = Vec::new();
        let initial = in_zone(current_time, options.timezone.as_ref());
        let Some(initial) = truncate_minute(&initial) else {
            return Ok(dates);
        };
        for index in 0..total {
            let from = dates.last().unwrap_or(&initial);
            let Some(date) = self.run_date(from, 0, index == 0 && options.allow_current, options.invert)
            else {
                break;
            };
            dates.push(date);
        }
        Ok(dates)
    }

    fn run_date_with(
        &self,
        current_time: &ZonedDateTime,
        options: &RunOptions,
        invert: bool,
    ) -> Result<ZonedDateTime, CronError> {
        let current = in_zone(current_time, options.timezone.as_ref());
        truncate_minute(&current)
            .and_then(|current| self.run_date(&current, options.nth, options.allow_current, invert))
            .ok_or(CronError::ImpossibleExpression)
    }

    fn run_date(
        &self,
        current: &ZonedDateTime,
        nth: usize,
        allow_current: bool,
        invert: bool,
    ) -> Option<ZonedDateTime> {
        if nth >= self.max_iteration_count {
            return None;
        }
        if self.field(DayOfMonth).unconstrained() {
            let mut budget = self.max_iteration_count;
            return self.search(current, nth, allow_current, invert, DayOfWeek, &mut budget);
        }
        if self.field(DayOfWeek).unconstrained() {
            let mut budget = self.max_iteration_count;
            return self.search(current, nth, allow_current, invert, DayOfMonth, &mut budget);
        }

        // Merge the two run sequences by instant so an overlap consumes one match.
        // Share a bounded iteration budget per sub-expression so large `nth` stays bounded.
        let mut dom_budget = self.max_iteration_count;
        let mut dow_budget = self.max_iteration_count;
        let mut dom = self.search(current, 0, allow_current, invert, DayOfMonth, &mut dom_budget);
        let mut dow = self.search(current, 0, allow_current, invert, DayOfWeek, &mut dow_budget);
        for index in 0..=nth {
            let date = match (&dom, &dow) {
                (Some(dom), Some(dow)) if (dom > dow) == invert => dom,
                (Some(_), Some(dow)) => dow,
                (Some(dom), None) => dom,
                (None, Some(dow)) => dow,
                (None, None) => return None,
            };
            if index == nth {
                return Some(date.clone());
            }
            let date = date.clone();
            if dom.as_ref() == Some(&date) {
                dom = self.search(&date, 0, false, invert, DayOfMonth, &mut dom_budget);
            }
            if dow.as_ref() == Some(&date) {
                dow = self.search(&date, 0, false, invert, DayOfWeek, &mut dow_budget);
            }
        }
        None
    }

    fn field(&self, position: FieldPosition) -> &Field {
        &self.fields[position.index()]
    }

    fn search(
        &self,
        current: &ZonedDateTime,
        mut nth: usize,
        allow_current: bool,
        invert: bool,
        day_field: FieldPosition,
        budget: &mut usize,
    ) -> Option<ZonedDateTime> {
        let mut date = current.clone();
        let day = self.field(day_field);
        let month = self.field(Month);
        let hour = self.field(Hour);
        let minute = self.field(Minute);
        while *budget > 0 {
            *budget -= 1;
            let day_value = if day_field == DayOfMonth {
                date.day()
            } else {
                date.weekday().to_sunday_zero_offset()
            };
            if !month.matches(&date, date.month()) {
                date = move_calendar(&date, invert, true)?;
            } else if !day.matches(&date, day_value) {
                date = move_calendar(&date, invert, false)?;
            } else if !hour_matches(hour, &date, invert) {
                date = move_hour(hour, &date, invert)?;
            } else if !minute.matches(&date, date.minute()) || (!allow_current && date == *current) {
                date = move_minute(minute, &date, invert)?;
            } else {
                // A timezone change can put a field jump on the wrong side of the starting instant.
                // Keep moving in the requested direction before counting any such match.
                if (invert && date > *current) || (!invert && date < *current) {
                    date = shift(current, if invert { -60 } else { 60 })?;
                    continue;
                }
                if nth == 0 {
                    return Some(date);
                }
                nth -= 1;
                date = move_minute(minute, &date, invert)?;
            }
        }
        None
    }
}

fn in_zone(date: &ZonedDateTime, timezone: Option<&TimeZone>) -> ZonedDateTime {
    match timezone {
        Some(zone) => date.with_time_zone(zone.clone()),
        None => date.clone(),
    }
}

fn truncate_minute(date: &ZonedDateTime) -> Option<ZonedDateTime> {
    date.with().second(0).subsec_nanosecond(0).build().ok()
}

fn shift(date: &ZonedDateTime, seconds: i32) -> Option<ZonedDateTime> {
    date.checked_add(SignedDuration::from_secs(i64::from(seconds)))
        .ok()
}

fn move_calendar(date: &ZonedDateTime, invert: bool, month: bool) -> Option<ZonedDateTime> {
    let day = if month && invert {
        date.date().first_of_month().yesterday().ok()?
    } else if month {
        date.date().last_of_month().tomorrow().ok()?
    } else if invert {
        date.date().yesterday().ok()?
    } else {
        date.date().tomorrow().ok()?
    };
    let time = if invert { (23, 59) } else { (0, 0) };
    date.with().date(day).hour(time.0).minute(time.1).build().ok()
}

fn hour_matches(field: &Field, date: &ZonedDateTime, invert: bool) -> bool {
    if field.matches(date, date.hour()) {
        return true;
    }

    let timestamp = date.timestamp();
    let tz = date.time_zone();
    let Some(after) = timestamp.checked_add(SignedDuration::from_nanos(1)).ok() else {
        return false;
    };
    let Some(transition) = tz.preceding(after).next() else {
        return false;
    };
    if transition.timestamp().as_second() <= timestamp.as_second() - 3600 {
        return false;
    }

    let (Some(before), Some(after)) = (shift(date, -3600), shift(date, 3600)) else {
        return false;
    };
    let change = after.offset().seconds() - before.offset().seconds();
    if change >= 3600 {
        field.matches(date, date.hour() - 1)
    } else if !invert && change <= -3600 {
        field.matches(date, date.hour() + 1)
    } else {
        false
    }
}

fn target(values: &[i8], current: i8, invert: bool) -> Option<i8> {
    for pair in values.windows(2) {
        let lower = pair[0];
        let upper = pair[1];
        if invert && lower < current && current <= upper {
            return Some(lower);
        }
        if !invert && lower <= current && current < upper {
            return Some(upper);
        }
    }
    if invert {
        values.last().copied()
    } else {
        values.first().copied()
    }
}

fn move_minute(field: &Field, date: &ZonedDateTime, invert: bool) -> Option<ZonedDateTime> {
    if field.unconstrained() {
        return shift(date, if invert { -60 } else { 60 });
    }
    let target = i32::from(target(&field.targets, date.minute(), invert)?);
    let mut date = date.clone();
    let minute = i32::from(date.minute());
    if invert && minute <= target {
        date = shift(&date, -(minute + 1) * 60)?;
    } else if !invert && minute >= target {
        date = shift(&date, (60 - minute) * 60)?;
        // A short DST change can skip the target minute in the new hour.
        if i32::from(date.minute()) > target {
            return Some(date);
        }
    }
    shift(&date, (target - i32::from(date.minute())) * 60)
}

fn move_hour(field: &Field, date: &ZonedDateTime, invert: bool) -> Option<ZonedDateTime> {
    let target = target(&field.targets, date.hour(), invert)?;
    let mut next = date.clone();
    let hour = i32::from(date.hour());
    let wraps = if invert {
        date.hour() <= target
    } else {
        date.hour() >= target
    };
    if wraps {
        let (hours, expected_hour, expected_date) = if invert {
            (-(hour + 1), 23, date.date().yesterday().ok()?)
        } else {
            (24 - hour, 0, date.date().tomorrow().ok()?)
        };
        next = shift(&next, hours * 3600)?;
        if next.date() != expected_date && next.hour() != expected_hour {
            next = shift(&next, date.offset().seconds() - next.offset().seconds())?;
        }
    }
    if !(!invert && wraps && next.hour() > target) {
        next = shift(&next, i32::from(target - next.hour()) * 3600)?;
    }
    let tz = date.time_zone();
    if tz.to_offset_info(date.timestamp()).dst().is_std()
        && tz.to_offset_info(next.timestamp()).dst().is_dst()
        && next.hour() != target
        && let Some(earlier) = shift(&next, -3600)
        && earlier.hour() == target
    {
        next = earlier;
    }

    next = set_hour_minute(&next, next.hour(), invert)?;
    if (!invert && next <= *date) || (invert && next >= *date) {
        next = shift(&next, if invert { -3600 } else { 3600 })?;
    }
    if invert && (next.hour() == target - 1 || (target == 0 && next.hour() == 23)) {
        next = shift(&next, 3600)?;
        // A short offset change can overshoot the target hour.
        if next.hour() != target {
            next = set_hour_minute(&next, target, true)?;
        }
    }
    Some(next)
}

fn set_hour_minute(date: &ZonedDateTime, hour: i8, invert: bool) -> Option<ZonedDateTime> {
    date.with()
        .hour(hour)
        .minute(if invert { 59 } else { 0 })
        .build()
        .ok()
}
