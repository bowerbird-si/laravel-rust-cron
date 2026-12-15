# Timezones and DST

Evaluate cron expressions in any IANA timezone or fixed UTC offset, handle spring-forward and fall-back transitions, and bind schedules to Laravel's clock.

## Timezone resolution

`laravel-rust-cron-core` bundles the IANA timezone database via `jiff`, so timezone lookups do not depend on host system files.

Every evaluation method accepts a `jiff::ZonedDateTime`. By default it evaluates in that timestamp's timezone. To evaluate in another zone:

- pass a `jiff::tz::TimeZone` via `is_due_in`, `RunOptions::timezone`, or `MultipleRunOptions::timezone`;
- or resolve a zone name or fixed offset (such as `"Europe/London"`, `"America/New_York"`, or `"+05:45"`) with `resolve_timezone` or `is_due_in_tz`.

```rust
use laravel_rust_cron_core::{CronExpression, RunOptions, jiff::ZonedDateTime, resolve_timezone};

fn evaluate_in_new_york() -> Result<ZonedDateTime, Box<dyn std::error::Error>> {
    let cron = CronExpression::parse("0 7 * * *")?;
    let london_instant: ZonedDateTime = "2017-10-17T10:00:00+01:00[Europe/London]".parse()?;
    let ny = resolve_timezone("America/New_York")?;

    let prev = cron.previous_run_date_with(
        &london_instant,
        &RunOptions::default().allow_current(true).timezone(ny),
    )?;
    assert_eq!(prev.to_string(), "2017-10-16T07:00:00-04:00[America/New_York]");
    Ok(prev)
}
```

Seconds and subseconds are truncated to `:00` before matching. With `allow_current(false)` (the default), the current truncated minute is skipped even if it matches.

## DST transition rules

DST behavior matches `dragonmantank/cron-expression` v3.6.1 under PHP 8.5:

- **Spring-forward (nonexistent hour):** When clocks jump forward by one hour (for example `Europe/London` `01:00` -> `02:00+01:00` or `America/Winnipeg` `02:00` -> `03:00-05:00`), a job scheduled in the skipped hour runs during the first existing hour after the gap (`0 1 * * 0` runs at `02:00+01:00`, `15 2 * * 0` runs at `03:15-05:00`).
- **Fall-back (repeated hour):** When clocks repeat an hour (for example `Europe/London` `01:00+01:00` followed by `01:00+00:00`), a job scheduled for that hour is due at both instants, and `next_run_date` advances chronologically from the first occurrence to the second.
- **Midnight transitions:** Timezones whose transitions occur at `00:00` (such as `America/Asuncion`) preserve monotonic ordering in both directions.
- **Sub-hour transitions and offsets:** Half-hour DST shifts (`Australia/Lord_Howe`, ±30 minutes) and non-whole-hour offsets (`America/St_Johns`, `Asia/Kathmandu`, `Pacific/Chatham`, `Pacific/Kiritimati`, `Pacific/Niue`) are tested against the PHP fixtures.

## Scheduling options

`RunOptions` configures `next_run_date_with` and `previous_run_date_with`:

- `.nth(n)` skips `n` matching instants (`0` returns the first match).
- `.allow_current(true)` returns the truncated input minute if it matches.
- `.timezone(tz)` converts the input instant into `tz` before searching.

`MultipleRunOptions` configures `multiple_run_dates(total, current_time, options)`:

- `.invert(true)` collects previous runs in reverse chronological order.
- `.allow_current(true)` includes the truncated input minute as the first result if it matches.
- `.timezone(tz)` evaluates and returns dates in `tz`.
- If a later run hits the iteration limit, `multiple_run_dates` stops early and returns the dates found so far.

## Laravel clock integration

In `laravel-rust-cron`, import `CronExpressionExt` to evaluate against `laravel::now()`, which honors `Application::travel_to` in tests:

- `is_due_now()`, `is_due_now_in(&tz)`, `is_due_now_in_tz(name)`
- `next_run_from_now()`, `next_run_from_now_with(&options)`
- `previous_run_from_now()`, `previous_run_from_now_with(&options)`
- `multiple_runs_from_now(total, &options)`

These methods read Laravel's task-local application context and must run inside a request handler, job, command, or `app.scope(...)`.
