// Ported from dragonmantank/cron-expression v3.6.1 (MIT License).
//! Parse and evaluate PHP-style cron schedules without a framework.
//!
//! PHP: `CronExpression`.
//!
//! ```
//! use laravel_rust_cron_core::{CronExpression, jiff::ZonedDateTime};
//!
//! let cron = CronExpression::parse("15 9 * * MON-FRI")?;
//! let now: ZonedDateTime = "2026-02-02T08:30:00Z[UTC]".parse()?;
//! assert_eq!(cron.next_run_date(&now)?.hour(), 9);
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
#![forbid(unsafe_code)]
#![deny(missing_docs)]

mod aliases;
mod field;
mod schedule;

use std::{fmt, str::FromStr};

pub use aliases::AliasRegistry;
pub use jiff;
pub use schedule::{MultipleRunOptions, RunOptions, resolve_timezone};

use field::Field;

/// Default search budget. PHP: `CronExpression::$maxIterationCount` (1000).
pub const DEFAULT_MAX_ITERATION_COUNT: usize = 1000;
/// Upper bound for PHP's `CronExpression::setMaxIterationCount` (100,000).
pub const MAX_ITERATION_COUNT_LIMIT: usize = 100_000;
/// Input byte limit for PHP's `CronExpression::setExpression` (1024).
pub const MAX_EXPRESSION_LEN: usize = 1024;
/// Field byte limit for PHP's `CronExpression::setPart` (256).
pub const MAX_FIELD_LEN: usize = 256;
/// List item limit for PHP's `AbstractField::validate` (128).
pub const MAX_LIST_ITEMS: usize = 128;
/// Name byte limit, including the `@`, for PHP's `CronExpression::registerAlias` (64).
pub const MAX_ALIAS_NAME_LEN: usize = 64;
/// Result count limit for PHP's `CronExpression::getMultipleRunDates` (10,000).
pub const MAX_MULTIPLE_RUN_DATES: usize = 10_000;

/// Position of a field in a five-part expression. PHP: `CronExpression` field constants.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(usize)]
pub enum FieldPosition {
    /// Minute, as in `15 * * * *`. PHP: `CronExpression::MINUTE`.
    Minute = 0,
    /// Hour, as in `* 9 * * *`. PHP: `CronExpression::HOUR`.
    Hour = 1,
    /// Day of month, as in `* * 15 * *`. PHP: `CronExpression::DAY`.
    DayOfMonth = 2,
    /// Month, as in `* * * JAN *`. PHP: `CronExpression::MONTH`.
    Month = 3,
    /// Day of week, as in `* * * * MON`. PHP: `CronExpression::WEEKDAY`.
    DayOfWeek = 4,
}

impl FieldPosition {
    const ALL: [Self; 5] = [
        Self::Minute,
        Self::Hour,
        Self::DayOfMonth,
        Self::Month,
        Self::DayOfWeek,
    ];

    /// Return the zero-based index used by PHP's `CronExpression::getExpression`.
    /// For example, `FieldPosition::Hour.index()` is 1.
    pub const fn index(self) -> usize {
        self as usize
    }

    /// Convert a PHP `CronExpression::getExpression` index to a field position.
    /// For example, `FieldPosition::from_index(5)` is `None`.
    pub const fn from_index(index: usize) -> Option<Self> {
        if index < Self::ALL.len() {
            Some(Self::ALL[index])
        } else {
            None
        }
    }
}

/// Parse and scheduling errors. PHP: exceptions raised by `CronExpression`.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum CronError {
    /// The input exceeds the byte limit imposed on PHP's `CronExpression::setExpression`.
    #[error("CRON expression exceeds {MAX_EXPRESSION_LEN} bytes")]
    ExpressionTooLong,
    /// A part exceeds the byte limit imposed on PHP's `CronExpression::setPart`.
    #[error("CRON field at {0:?} exceeds {MAX_FIELD_LEN} bytes")]
    FieldTooLong(FieldPosition),
    /// A comma list exceeds the limit imposed on PHP's `AbstractField::validate`.
    #[error("CRON field at {0:?} exceeds {MAX_LIST_ITEMS} list items")]
    TooManyListItems(FieldPosition),
    /// The expression has an invalid part count or invalid use of `?`.
    /// PHP: `CronExpression::setExpression`, for example `* * * ? *`.
    #[error("{0} is not a valid CRON expression")]
    InvalidExpression(String),
    /// PHP: `CronExpression::setPart` rejects a value such as minute `60`.
    #[error("Invalid CRON field value {value} at position {}", position.index())]
    InvalidField {
        /// PHP's `$position`, for example `FieldPosition::Minute`.
        position: FieldPosition,
        /// PHP's `$value`, for example `"60"`.
        value: String,
    },
    /// PHP: `FieldFactory::getField` rejects unsupported indices such as 5.
    #[error("{} is not a valid position", .0.saturating_add(1))]
    InvalidPosition(usize),
    /// PHP: `DateTimeZone::__construct` rejects an unknown name such as `Mars/Olympus`.
    #[error("Invalid timezone {0}")]
    InvalidTimezone(String),
    /// The requested budget exceeds the limit for PHP's `CronExpression::setMaxIterationCount`.
    #[error("Iteration count {0} exceeds {MAX_ITERATION_COUNT_LIMIT}")]
    InvalidMaxIterationCount(usize),
    /// The requested total exceeds the limit for PHP's `CronExpression::getMultipleRunDates`.
    #[error("Run count {0} exceeds {MAX_MULTIPLE_RUN_DATES}")]
    InvalidMultipleRunCount(usize),
    /// PHP: `CronExpression::getRunDate` cannot find a match, for example February 31.
    #[error("Impossible CRON expression")]
    ImpossibleExpression,
    /// PHP: `CronExpression::registerAlias` rejects names such as `"daily"`.
    #[error(
        "The alias `{0}` is invalid. It must start with an `@` character and contain alphanumeric (letters, numbers, regardless of case) plus underscore (_)."
    )]
    InvalidAliasName(String),
    /// PHP: `CronExpression::registerAlias` rejects expressions such as `"foobar"`.
    #[error("The expression `{0}` is invalid")]
    InvalidAliasExpression(String),
    /// PHP: `CronExpression::registerAlias` rejects a duplicate such as `@DAILY`.
    #[error("The alias `{0}` is already registered.")]
    AliasAlreadyRegistered(String),
    /// PHP: `CronExpression::unregisterAlias` cannot remove a built-in such as `@daily`.
    #[error("The alias `{0}` is a built-in alias; it can not be unregistered.")]
    BuiltInAlias(String),
}

/// A parsed five-field cron expression. PHP: `CronExpression`.
///
/// For example, use `CronExpression::parse("0 9 * * MON")` for Mondays at 09:00.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CronExpression {
    fields: [Field; 5],
    max_iteration_count: usize,
}

impl CronExpression {
    /// The seven aliases in PHP's `CronExpression::MAPPINGS`, including `@hourly`.
    pub const BUILTIN_MAPPINGS: [(&'static str, &'static str); 7] = [
        ("@yearly", "0 0 1 1 *"),
        ("@annually", "0 0 1 1 *"),
        ("@monthly", "0 0 1 * *"),
        ("@weekly", "0 0 * * 0"),
        ("@daily", "0 0 * * *"),
        ("@midnight", "0 0 * * *"),
        ("@hourly", "0 * * * *"),
    ];

    /// Parse five fields or a built-in alias such as `@weekly`.
    /// PHP: `CronExpression::__construct` and `CronExpression::factory`.
    pub fn parse(expression: &str) -> Result<Self, CronError> {
        check_expression_len(expression.len())?;
        let source = Self::BUILTIN_MAPPINGS
            .iter()
            .find_map(|&(alias, value)| alias.eq_ignore_ascii_case(expression).then_some(value));
        Self::parse_fields(source.unwrap_or(expression))
    }

    /// Parse using a registry that can hold custom aliases such as `@backup`.
    /// PHP: `CronExpression::__construct` after `CronExpression::registerAlias`.
    pub fn parse_with_aliases(expression: &str, aliases: &AliasRegistry) -> Result<Self, CronError> {
        check_expression_len(expression.len())?;
        Self::parse_fields(aliases.get(expression).unwrap_or(expression))
    }

    /// Check whether an expression such as `"0 9 * * MON"` parses.
    /// PHP: `CronExpression::isValidExpression`.
    pub fn is_valid(expression: &str) -> bool {
        Self::parse(expression).is_ok()
    }

    /// Check whether an expression or custom alias such as `@backup` parses.
    /// PHP: `CronExpression::isValidExpression` after `CronExpression::registerAlias`.
    pub fn is_valid_with_aliases(expression: &str, aliases: &AliasRegistry) -> bool {
        Self::parse_with_aliases(expression, aliases).is_ok()
    }

    fn parse_fields(expression: &str) -> Result<Self, CronError> {
        let parts: Vec<_> = expression
            .split(|c: char| c.is_ascii_whitespace() || c == '\u{b}')
            .filter(|part| !part.is_empty())
            .collect();
        if parts.len() < 5
            || [0, 1, 3].into_iter().any(|i| parts[i] == "?")
            || (parts[2] == "?" && parts[4] == "?")
        {
            return Err(CronError::InvalidExpression(expression.into()));
        }
        let fields = [
            Field::parse(FieldPosition::Minute, parts[0])?,
            Field::parse(FieldPosition::Hour, parts[1])?,
            Field::parse(FieldPosition::DayOfMonth, parts[2])?,
            Field::parse(FieldPosition::Month, parts[3])?,
            Field::parse(FieldPosition::DayOfWeek, parts[4])?,
        ];
        if parts.len() > fields.len() {
            return Err(CronError::InvalidPosition(fields.len()));
        }
        Ok(Self {
            fields,
            max_iteration_count: DEFAULT_MAX_ITERATION_COUNT,
        })
    }

    /// Return all fields joined by single spaces, such as `"0 9 * * MON"`.
    /// PHP: `CronExpression::getExpression()`.
    pub fn expression(&self) -> String {
        self.to_string()
    }

    /// Read one field, for example `FieldPosition::Hour`.
    /// PHP: `CronExpression::getExpression($part)`.
    pub fn part(&self, position: FieldPosition) -> &str {
        &self.fields[position.index()].text
    }

    /// Read a zero-based field, returning `None` for indices such as 5.
    /// PHP: `CronExpression::getExpression($part)`.
    pub fn part_at(&self, position: usize) -> Option<&str> {
        FieldPosition::from_index(position).map(|pos| self.part(pos))
    }

    /// Return the five field strings in order, for example `["0", "9", "*", "*", "MON"]`.
    /// PHP: `CronExpression::getParts`.
    pub fn parts(&self) -> [&str; 5] {
        FieldPosition::ALL.map(|position| self.part(position))
    }

    /// Replace the fields with an expression such as `"15 9 * * MON"`, atomically on error.
    /// PHP: `CronExpression::setExpression`.
    pub fn set_expression(&mut self, expression: &str) -> Result<&mut Self, CronError> {
        check_expression_len(expression.len())?;
        self.fields = Self::parse_fields(expression)?.fields;
        Ok(self)
    }

    /// Replace one field, for example set `FieldPosition::Hour` to `"9"`, atomically on error.
    /// PHP: `CronExpression::setPart`.
    pub fn set_part(&mut self, position: FieldPosition, value: &str) -> Result<&mut Self, CronError> {
        let field = Field::parse(position, value)?;
        let mut parts = self.parts();
        parts[position.index()] = value;
        if parts[2] == "?" && parts[4] == "?" {
            return Err(CronError::InvalidExpression(parts.join(" ")));
        }
        check_expression_len(parts.iter().map(|part| part.len()).sum::<usize>() + 4)?;
        self.fields[position.index()] = field;
        Ok(self)
    }

    /// Replace a field by zero-based index, for example index 1 selects the hour.
    /// PHP: `CronExpression::setPart`.
    pub fn set_part_at(&mut self, position: usize, value: &str) -> Result<&mut Self, CronError> {
        self.set_part(
            FieldPosition::from_index(position).ok_or(CronError::InvalidPosition(position))?,
            value,
        )
    }

    /// Read the search budget, initially 1000. PHP: `CronExpression::$maxIterationCount`.
    pub fn max_iteration_count(&self) -> usize {
        self.max_iteration_count
    }

    /// Set the search budget, for example 2000. A budget of zero disables the search.
    /// PHP: `CronExpression::setMaxIterationCount`.
    pub fn set_max_iteration_count(&mut self, max: usize) -> Result<&mut Self, CronError> {
        if max > MAX_ITERATION_COUNT_LIMIT {
            return Err(CronError::InvalidMaxIterationCount(max));
        }
        self.max_iteration_count = max;
        Ok(self)
    }

    /// Build an expression with a search budget such as 2000.
    /// PHP: `CronExpression::setMaxIterationCount`.
    pub fn with_max_iteration_count(mut self, max: usize) -> Result<Self, CronError> {
        self.set_max_iteration_count(max)?;
        Ok(self)
    }
}

impl fmt::Display for CronExpression {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let [minute, hour, dom, month, dow] = self.parts();
        write!(formatter, "{minute} {hour} {dom} {month} {dow}")
    }
}

impl FromStr for CronExpression {
    type Err = CronError;

    fn from_str(expression: &str) -> Result<Self, Self::Err> {
        Self::parse(expression)
    }
}

fn check_expression_len(len: usize) -> Result<(), CronError> {
    if len > MAX_EXPRESSION_LEN {
        return Err(CronError::ExpressionTooLong);
    }
    Ok(())
}
