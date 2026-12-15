# Migrating from PHP

Map every `dragonmantank/cron-expression` v3.6.1 method, exception, and edge case to `laravel-rust-cron` and `laravel-rust-cron-core`.

## Before and after

PHP (`dragonmantank/cron-expression` 3.6.1):

```php
<?php

use Cron\CronExpression;

$cron = new CronExpression('0 1 * * 0');
$now = new DateTimeImmutable('2021-03-28 00:00:00', new DateTimeZone('Europe/London'));

$due = $cron->isDue($now, 'Europe/London');
$next = $cron->getNextRunDate($now, 0, false, 'Europe/London');
$prev = $cron->getPreviousRunDate($now, 0, false, 'Europe/London');
$batch = $cron->getMultipleRunDates(5, $now, false, true, 'Europe/London');
```

Rust (`laravel-rust-cron`):

```rust
use laravel_rust_cron::{
    CronExpression, MultipleRunOptions, RunOptions, jiff::ZonedDateTime, resolve_timezone,
};

fn evaluate_schedule() -> Result<(), Box<dyn std::error::Error>> {
    let cron = CronExpression::parse("0 1 * * 0")?;
    let london = resolve_timezone("Europe/London")?;
    let now: ZonedDateTime = "2021-03-28T00:00:00+00:00[Europe/London]".parse()?;

    let _due = cron.is_due_in(&now, &london);
    let _next = cron.next_run_date_with(&now, &RunOptions::default().timezone(london.clone()))?;
    let _prev = cron.previous_run_date_with(&now, &RunOptions::default().timezone(london.clone()))?;
    let _batch = cron.multiple_run_dates(
        5,
        &now,
        &MultipleRunOptions::default()
            .allow_current(true)
            .timezone(london),
    )?;
    Ok(())
}
```

## API mapping

| PHP (`Cron\CronExpression`) | Rust (`laravel-rust-cron`) |
| --- | --- |
| `new CronExpression($expr)` / `CronExpression::factory($expr)` | `CronExpression::parse(expr)` / `expr.parse::<CronExpression>()` |
| `CronExpression::isValidExpression($expr)` | `CronExpression::is_valid(expr)` |
| `$cron->getExpression()` / `(string) $cron` | `cron.expression()` / `cron.to_string()` |
| `$cron->getExpression($part)` | `cron.part(FieldPosition)` / `cron.part_at(usize)` |
| `$cron->getParts()` | `cron.parts()` |
| `$cron->setExpression($value)` | `cron.set_expression(value)` |
| `$cron->setPart($position, $value)` | `cron.set_part(FieldPosition, value)` / `cron.set_part_at(usize, value)` |
| `$cron->setMaxIterationCount($max)` | `cron.set_max_iteration_count(max)` / `cron.with_max_iteration_count(max)` |
| `$cron->isDue($dt, $tz)` | `cron.is_due(&dt)` / `cron.is_due_in(&dt, &tz)` / `cron.is_due_in_tz(&dt, name)` |
| `$cron->isDue()` (using wall clock) | `cron.is_due_now()` (with `CronExpressionExt` in Laravel) |
| `$cron->getNextRunDate($dt, $nth, $allow, $tz)` | `cron.next_run_date(&dt)` / `cron.next_run_date_with(&dt, &RunOptions)` |
| `$cron->getPreviousRunDate($dt, $nth, $allow, $tz)` | `cron.previous_run_date(&dt)` / `cron.previous_run_date_with(&dt, &RunOptions)` |
| `$cron->getMultipleRunDates($n, $dt, $invert, $allow, $tz)` | `cron.multiple_run_dates(n, &dt, &MultipleRunOptions)` |
| `CronExpression::registerAlias($alias, $expr)` | `AliasRegistry::register` / `CronRegistry::register` / `CronServiceProvider::alias` |
| `CronExpression::unregisterAlias($alias)` | `AliasRegistry::unregister` / `CronRegistry::unregister` |
| `CronExpression::supportsAlias($alias)` | `AliasRegistry::supports` / `CronRegistry::supports` |
| `CronExpression::getAliases()` | `AliasRegistry::aliases` / `CronRegistry::aliases` |

## Exception mapping

| PHP exception | Rust `CronError` variant |
| --- | --- |
| `InvalidArgumentException` on expression or `?` | `CronError::InvalidExpression` |
| `InvalidArgumentException` on field value | `CronError::InvalidField` |
| `InvalidArgumentException` on position `>= 5` | `CronError::InvalidPosition` |
| `RuntimeException("Impossible CRON expression")` | `CronError::ImpossibleExpression` |
| `LogicException` on alias name, expression, duplicate, or built-in | `CronError::InvalidAliasName`, `InvalidAliasExpression`, `AliasAlreadyRegistered`, `BuiltInAlias` |
| `DateInvalidTimeZoneException` / `Exception` | `CronError::InvalidTimezone` |

## Differences from PHP

1. **`LW` in day-of-month (`field.dom.last_weekday`):** Rust evaluates `LW` as the last weekday (Monday–Friday) of the month, matching upstream's README. In PHP `dragonmantank/cron-expression` v3.6.1, `'L'` is cast to `0`, rolling into the prior month (for example, `0 10 LW * *` from `2026-02-01` returns `2026-02-02` in PHP v3.6.1 vs `2026-02-27` here; see [dragonmantank/cron-expression#168](https://github.com/dragonmantank/cron-expression/issues/168)). Audit any existing PHP `LW` schedules before migrating.
2. **`<day>W` in short months (`field.dom.nearest_weekday`):** For any day that exists in the month, `<day>W` matches PHP. When `<day>` exceeds a short month's length and its rolled-over date lands on a weekend (for example `0 0 31W * *` from `2019-02-01T00:00:00Z`), PHP v3.6.1 throws `RuntimeException('Unable to return nearest weekday')`, whereas Rust skips the month and advances to `2019-03-29T00:00:00Z`.
3. **No runtime `FieldFactoryInterface` or standalone field classes (`field.custom_factory`):** Expressions parse into a typed five-field representation rather than exposing PHP's runtime field factory or standalone helpers (`AbstractField::getRangeForExpression`, `HoursField::getPastTransition`). Evaluate custom non-cron constraints in your application around `CronExpression`.
4. **Scoped alias registries instead of global statics:** PHP stores custom aliases in a global static array on `CronExpression`. Rust uses an explicit `AliasRegistry` (or `CronRegistry` registered via `CronServiceProvider` per Laravel application), avoiding cross-test interference. Registering an alias that references another alias stores the resolved five-field expression.
5. **Midnight DST transitions across month boundaries:** Daily schedules crossing a midnight spring-forward on a month boundary (for example `0 1 * * *` in `America/Asuncion` on `2023-10-01`) advance to the first existing hour (`01:00-03:00`) instead of failing with `ImpossibleExpression`.
6. **Consistent budgets, stricter `?`, and stepped `6-0/2`:** `set_max_iteration_count` applies to all expressions, including `?` and combined DOM+DOW schedules (PHP recreates sub-expressions with the default `1000` budget). `?` is rejected inside comma lists such as `1,?`. Stepped day-of-week `6-0/2` maps `0` to Sunday (`7`) and evaluates cleanly to Saturday instead of throwing `OutOfRangeException`.
7. **Deduplicated DOM+DOW overlap on `nth`:** When both day-of-month and day-of-week are constrained and a single instant satisfies both, `RunOptions::nth` counts that instant once instead of twice.
8. **Bounded inputs and search limits:** Expressions are capped at `1024` bytes, fields at `256` bytes, comma lists at `128` items, alias names at `64` bytes, timezone names at `128` bytes, iteration budgets at `100_000`, and `multiple_run_dates` counts at `10_000`. Signed steps (`*/-5`, `*/+5`) and non-digit numbers (`1e1`, `+5`) are rejected at parse time instead of throwing at evaluation time.

## Migration traps

- **Implicit server timezone:** PHP defaults to `date_default_timezone_get()` when `$currentTime` is a string. Rust requires an explicit `ZonedDateTime` (in core) or uses `laravel::now()` in UTC (in the adapter), so always pass the target `TimeZone` explicitly when a schedule belongs to a local zone.
- **Mutating `setExpression` / `setPart`:** Failed mutations leave the existing `CronExpression` untouched, avoiding partial updates.
