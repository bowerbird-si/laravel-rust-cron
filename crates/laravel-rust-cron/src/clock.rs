use crate::{
    CronError, CronExpression, MultipleRunOptions, RunOptions,
    jiff::{ZonedDateTime, tz::TimeZone},
    resolve_timezone,
};

mod private {
    pub trait Sealed {}
    impl Sealed for crate::CronExpression {}
}

/// Evaluate a cron expression against Laravel's clock, including its test clock.
///
/// Import this trait to add the methods to [`CronExpression`]. The clock uses UTC by
/// default. Use a timezone argument or scheduling option to evaluate local time.
///
/// All methods that read the clock must run inside a Laravel application context,
/// such as during a request or in [`laravel::Application::scope`]. They panic if
/// there is no active context.
///
/// ```
/// use laravel_rust_cron::{CronError, CronExpression, CronExpressionExt};
///
/// fn hourly_is_due() -> Result<bool, CronError> {
///     Ok(CronExpression::parse("@hourly")?.is_due_now())
/// }
/// ```
pub trait CronExpressionExt: private::Sealed + Send + Sync {
    /// Check whether the expression is due in Laravel's current UTC minute.
    /// PHP: `CronExpression::isDue()`, for example with `@hourly` at 09:00 UTC.
    fn is_due_now(&self) -> bool;

    /// Check whether the expression is due in the supplied zone, such as `TimeZone::UTC`.
    /// PHP: `CronExpression::isDue` with `$timeZone`.
    fn is_due_now_in(&self, tz: &TimeZone) -> bool;

    /// Check whether the expression is due in a zone such as `Europe/London`.
    /// PHP: `CronExpression::isDue` with `$timeZone`.
    ///
    /// Returns [`CronError::InvalidTimezone`] if the zone name is invalid.
    fn is_due_now_in_tz(&self, tz_name: &str) -> Result<bool, CronError>;

    /// Find the next run after Laravel's current minute.
    /// PHP: `CronExpression::getNextRunDate()`, for example with `@daily` to find tomorrow at midnight.
    fn next_run_from_now(&self) -> Result<ZonedDateTime, CronError>;

    /// Find a future run with options such as `RunOptions::default().nth(1)`.
    /// PHP: `CronExpression::getNextRunDate` with options.
    fn next_run_from_now_with(&self, options: &RunOptions) -> Result<ZonedDateTime, CronError>;

    /// Find the previous run before Laravel's current minute.
    /// PHP: `CronExpression::getPreviousRunDate()`, for example with `@hourly` to find the previous hour.
    fn previous_run_from_now(&self) -> Result<ZonedDateTime, CronError>;

    /// Find a past run with options such as `RunOptions::default().allow_current(true)`.
    /// PHP: `CronExpression::getPreviousRunDate` with options.
    fn previous_run_from_now_with(&self, options: &RunOptions) -> Result<ZonedDateTime, CronError>;

    /// Collect up to `total` runs, for example the next three with `MultipleRunOptions::default()`.
    /// PHP: `CronExpression::getMultipleRunDates`.
    fn multiple_runs_from_now(
        &self,
        total: usize,
        options: &MultipleRunOptions,
    ) -> Result<Vec<ZonedDateTime>, CronError>;
}

impl CronExpressionExt for CronExpression {
    fn is_due_now(&self) -> bool {
        self.is_due(&laravel::now())
    }

    fn is_due_now_in(&self, tz: &TimeZone) -> bool {
        self.is_due_in(&laravel::now(), tz)
    }

    fn is_due_now_in_tz(&self, tz_name: &str) -> Result<bool, CronError> {
        Ok(self.is_due_now_in(&resolve_timezone(tz_name)?))
    }

    fn next_run_from_now(&self) -> Result<ZonedDateTime, CronError> {
        self.next_run_date(&laravel::now())
    }

    fn next_run_from_now_with(&self, options: &RunOptions) -> Result<ZonedDateTime, CronError> {
        self.next_run_date_with(&laravel::now(), options)
    }

    fn previous_run_from_now(&self) -> Result<ZonedDateTime, CronError> {
        self.previous_run_date(&laravel::now())
    }

    fn previous_run_from_now_with(&self, options: &RunOptions) -> Result<ZonedDateTime, CronError> {
        self.previous_run_date_with(&laravel::now(), options)
    }

    fn multiple_runs_from_now(
        &self,
        total: usize,
        options: &MultipleRunOptions,
    ) -> Result<Vec<ZonedDateTime>, CronError> {
        self.multiple_run_dates(total, &laravel::now(), options)
    }
}
