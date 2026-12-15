# Cookbook

End-to-end recipes for validating user schedules in Laravel, previewing upcoming DST runs, testing with Laravel's clock, and running schedules in a standalone CLI.

## Validate user-supplied schedules with custom aliases

**Goal:** Accept both five-field cron expressions and application-defined `@`-aliases in a Laravel form request while rejecting malformed or oversized input.

**Setup:** Register `CronServiceProvider` with your aliases during application setup. No extra dependencies beyond `laravel-rust-cron` and `serde`.

**Complete code:**

```rust
use laravel::{Application, validation::Validate};
use laravel_rust_cron::{CronRegistry, CronRule, CronServiceProvider};
use serde::Deserialize;

#[derive(Deserialize, Validate)]
struct CreateJobSchedule {
    #[validate(required, CronRule::new().with_message("Enter a valid cron schedule for :attribute."))]
    schedule: String,
}

async fn validate_schedule_input(raw: &str) -> laravel::Result<String> {
    let app = Application::configure()
        .with_providers(|providers| {
            providers.add(
                CronServiceProvider::new()
                    .alias("@business_hours", "0 9-17 * * MON-FRI")
                    .alias("@month_end", "0 18 LW * *"),
            );
        })
        .try_create()?;
    app.boot().await?;

    app.scope(async || {
        let form = CreateJobSchedule {
            schedule: raw.into(),
        };
        form.validate().await?;

        let registry = laravel::resolve::<CronRegistry>().await?;
        let parsed = registry
            .parse(&form.schedule)
            .map_err(|error| laravel::abort_with(422, error.to_string()))?;
        Ok(parsed.expression())
    })
    .await
}
```

**How it works and pitfalls:**

- `CronServiceProvider` validates every configured alias during `app.boot()`. A typo in a startup alias stops boot with an error instead of failing later in production.
- `CronRule::new()` reads the application's `CronRegistry` inside `app.scope(...)` and falls back to built-in aliases outside an application context. Pair it with `required` so blank strings are not treated as optional.
- If a form must allow only one specific subset of aliases instead of the shared app registry, pass `.with_aliases(custom_registry)`.

## Preview upcoming runs in a user's timezone across DST

**Goal:** Show a user the next four scheduled timestamps in their chosen IANA timezone, including across daylight saving transitions.

**Setup:** Uses `laravel-rust-cron` (or `laravel-rust-cron-core`) and `jiff::ZonedDateTime`.

**Complete code:**

```rust
use laravel_rust_cron::{
    CronError, CronExpression, MultipleRunOptions, jiff::ZonedDateTime, resolve_timezone,
};

fn preview_runs(
    expression: &str,
    from: &ZonedDateTime,
    user_timezone: &str,
    count: usize,
) -> Result<Vec<String>, CronError> {
    let cron = CronExpression::parse(expression)?;
    let tz = resolve_timezone(user_timezone)?;
    let options = MultipleRunOptions::default()
        .allow_current(true)
        .timezone(tz);

    let runs = cron.multiple_run_dates(count, from, &options)?;
    Ok(runs.into_iter().map(|dt| dt.to_string()).collect())
}
```

**How it works and pitfalls:**

- Passing `"30 */1 * * *"` from `"2025-11-02T00:00:00-05:00[America/Chicago]"` with `count = 4` returns `00:30-05:00`, `01:30-05:00`, `01:30-06:00`, and `02:30-06:00` in order.
- Unknown timezone strings fail with `CronError::InvalidTimezone`, and names longer than 128 bytes are rejected and truncated before allocation.
- `count` is capped at `MAX_MULTIPLE_RUN_DATES` (`10_000`) to prevent unbounded loops from untrusted query parameters.

## Test due checks deterministically with Laravel's test clock

**Goal:** Verify that a scheduled task reports due at the exact expected minute in a local timezone without depending on the wall clock.

**Setup:** Uses `Application::travel_to` from `laravel-rust` 0.3 and the `CronExpressionExt` trait from `laravel-rust-cron`.

**Complete code:**

```rust
use laravel::{Application, config::Env};
use laravel_rust_cron::{CronExpression, CronExpressionExt, RunOptions, jiff::ZonedDateTime, resolve_timezone};

async fn test_london_schedule() -> Result<(), Box<dyn std::error::Error>> {
    let app = Application::configure()
        .replace_env(Env::default())
        .try_create()?;

    let frozen: ZonedDateTime = "2026-07-06T08:15:42+00:00[UTC]".parse()?;
    app.travel_to(frozen.timestamp());

    app.scope(async || {
        let cron = CronExpression::parse("15 9 * * MON-FRI")?;
        let london = resolve_timezone("Europe/London")?;

        // 08:15:42 UTC is 09:15:42+01:00 in Europe/London (seconds are ignored).
        assert!(cron.is_due_now_in(&london));
        assert!(!cron.is_due_now());

        let next = cron.next_run_from_now_with(&RunOptions::default().timezone(london))?;
        assert_eq!(next.to_string(), "2026-07-07T09:15:00+01:00[Europe/London]");
        Ok::<(), Box<dyn std::error::Error>>(())
    })
    .await
}
```

**How it works and pitfalls:**

- `laravel::now()` returns UTC. Pass a `TimeZone` via `is_due_now_in` or `RunOptions::timezone` when the schedule is defined in a non-UTC zone.
- `CronExpressionExt` methods must run inside `app.scope(...)` (or a request/job context); calling them without an active Laravel context panics in `laravel::now()`.

## Compute sparse schedules in a standalone worker without Laravel

**Goal:** Compute the next nine annual runs of a sparse schedule in a CLI or background worker with zero web-framework dependencies.

**Setup:** Depend only on `laravel-rust-cron-core`.

**Complete code:**

```rust
use laravel_rust_cron_core::{
    CronError, CronExpression, MultipleRunOptions, jiff::ZonedDateTime,
};

fn upcoming_annual_runs(from: &ZonedDateTime) -> Result<Vec<ZonedDateTime>, CronError> {
    let cron = CronExpression::parse("0 0 12 1 *")?.with_max_iteration_count(2000)?;
    cron.multiple_run_dates(9, from, &MultipleRunOptions::default().allow_current(true))
}
```

**How it works and pitfalls:**

- The default `DEFAULT_MAX_ITERATION_COUNT` (`1000`) matches PHP and prevents impossible dates such as `0 0 31 2 *` from spinning forever.
- Raising the budget with `with_max_iteration_count(2000)` lets sparse schedules succeed while still staying under `MAX_ITERATION_COUNT_LIMIT` (`100_000`).
