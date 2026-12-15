# Getting started

Install laravel-rust-cron, evaluate your first cron expression across a timezone transition, and register custom aliases with Laravel for Rust.

## Prerequisites

- Rust 1.99 or newer (edition 2024).
- `laravel-rust` 0.3 if you use the Laravel adapter crate (`laravel-rust-cron`). For framework-free projects, depend only on `laravel-rust-cron-core`.

## Installation

Add the Laravel adapter to your `Cargo.toml`:

```toml
[dependencies]
laravel-rust-cron = { git = "https://github.com/bowerbird-si/laravel-rust-cron" }
```

Or add the framework-free core crate alone:

```toml
[dependencies]
laravel-rust-cron-core = { git = "https://github.com/bowerbird-si/laravel-rust-cron" }
```

## Parse and evaluate a schedule

`CronExpression::parse` validates a five-field cron string or a built-in `@`-macro. Pass a `jiff::ZonedDateTime` to `is_due`, `next_run_date`, `previous_run_date`, or `multiple_run_dates`:

```rust
use laravel_rust_cron::{CronExpression, jiff::ZonedDateTime};

fn next_sunday_run() -> Result<ZonedDateTime, Box<dyn std::error::Error>> {
    let cron = CronExpression::parse("0 1 * * 0")?;
    let before: ZonedDateTime = "2021-03-28T00:00:00+00:00[Europe/London]".parse()?;

    assert!(!cron.is_due(&before));
    let next = cron.next_run_date(&before)?;
    assert_eq!(next.to_string(), "2021-03-28T02:00:00+01:00[Europe/London]");
    Ok(next)
}
```

`Europe/London` springs forward from `01:00+00:00` to `02:00+01:00` on `2021-03-28`, so `0 1 * * 0` runs at `02:00+01:00` instead of being dropped.

## Set up Laravel validation and custom aliases

Register `CronServiceProvider` on your application when you want shared custom `@`-aliases across validation rules and handlers:

```rust
use laravel::{Application, validation::Validate};
use laravel_rust_cron::{CronRule, CronServiceProvider};
use serde::Deserialize;

#[derive(Deserialize, Validate)]
struct ScheduleForm {
    #[validate(required, CronRule::new())]
    expression: String,
}

async fn validate_custom_alias() -> laravel::Result<()> {
    let app = Application::configure()
        .with_providers(|providers| {
            providers.add(CronServiceProvider::new().alias("@sunday", "0 1 * * 0"));
        })
        .try_create()?;
    app.boot().await?;

    app.scope(async || {
        let form = ScheduleForm {
            expression: "@sunday".into(),
        };
        form.validate().await?;
        Ok(())
    })
    .await
}
```

`CronRule::new()` reads the application's `CronRegistry` when `CronServiceProvider` is registered and falls back to built-in aliases otherwise. Invalid configured aliases fail during `app.boot()`.

## Next

- Read [Cron expressions and aliases](expressions.md) for every field modifier and parsing bound.
- Read [Timezones and DST](timezones-and-dst.md) for DST transition rules and Laravel clock helpers.
- Read the [Cookbook](cookbook.md) for end-to-end recipes.
