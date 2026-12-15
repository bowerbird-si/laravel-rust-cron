# Cron expressions and aliases

Learn the five cron fields, range and step rules, special modifiers (`L`, `W`, `LW`, `#`, `?`), built-in and custom aliases, and input bounds.

## Five-field format

Expressions consist of five whitespace-separated fields (spaces or tabs):

```text
*   *   *   *   *
-   -   -   -   -
|   |   |   |   +----- day of week (0-7, Sunday = 0 or 7, or MON-SUN)
|   |   |   +--------- month (1-12 or JAN-DEC)
|   |   +------------- day of month (1-31, L, <day>W, LW, ?)
|   +----------------- hour (0-23)
+--------------------- minute (0-59)
```

Month names (`JAN` through `DEC`) and weekday names (`MON` through `SUN`) are ASCII case-insensitive. Leading zeros such as `00` and `01` are accepted. Six-field and seven-field expressions (including a year field) are rejected with `CronError::InvalidPosition(5)`.

## Operators and modifiers

| Syntax | Allowed fields | Meaning |
| --- | --- | --- |
| `*` | All five | Match every value in the field range. |
| `?` | Day of month or day of week | Wildcard alias; cannot appear in minute, hour, month, or in both day fields at once. |
| `a,b,c` | All five | Comma-separated list of values, ranges, or stepped ranges. |
| `a-b` | All five | Inclusive range, including literal ranges like `MON-FRI` or `JAN-MAR`. |
| `*/n`, `a-b/n` | All five | Every `n`th value in the range. Numeric bases without a dash (such as `0/5` or `1/10`) and zero or negative steps are rejected. |
| `L` | Day of month | Last calendar day of the month (28, 29, 30, or 31). |
| `<day>W` | Day of month | Nearest weekday (Monday–Friday) to `<day>` without crossing the month boundary when `<day>` exists in the month (when `<day>` exceeds a short month's length, weekday rollovers match PHP while weekend rollovers skip the month instead of throwing). Cannot be combined in a comma list. |
| `LW` | Day of month | Last weekday (Monday–Friday) of the month. |
| `<dow>L` | Day of week | Last occurrence of that weekday in the month (for example `5L`, `FRIL`, `0L`, `7L`). |
| `<dow>#<nth>` | Day of week | The `nth` occurrence (`1`–`5`) of that weekday in the month (for example `MON#1`, `5#2`, `SUN#3`). Lists such as `MON#1,MON#3` are supported. |

### Day-of-month and day-of-week union

When both day-of-month and day-of-week are restricted (neither `*` nor `?`), the expression matches dates that satisfy **either** field, matching Vixie cron and PHP. For example, `0 0 13 * 3` runs on the 13th of every month and on every Wednesday. When a single date satisfies both fields, `RunOptions::nth` counts that instant once.

### Large steps

Steps larger than a field's upper bound follow `dragonmantank/cron-expression` wrap-around rules: for example `*/123` in the month field matches month `4` (`1 + (123 % 12)`), and `0-59/65` in the minute field matches minute `5`.

## Built-in and custom aliases

Seven built-in `@`-macros are resolved case-insensitively by `CronExpression::parse`:

| Macro | Equivalent five-field expression |
| --- | --- |
| `@yearly`, `@annually` | `0 0 1 1 *` |
| `@monthly` | `0 0 1 * *` |
| `@weekly` | `0 0 * * 0` |
| `@daily`, `@midnight` | `0 0 * * *` |
| `@hourly` | `0 * * * *` |

Use `AliasRegistry` (core crate) or `CronRegistry` / `CronServiceProvider` (Laravel adapter) to register custom aliases without global mutable state:

```rust
use laravel_rust_cron_core::{AliasRegistry, CronError};

fn custom_aliases() -> Result<(), CronError> {
    let mut registry = AliasRegistry::new();
    registry.register("@every_five", "*/5 * * * *")?;
    registry.register("@nightly", "@daily")?;

    assert!(registry.supports("@EVERY_FIVE"));
    assert_eq!(registry.parse("@nightly")?.expression(), "0 0 * * *");
    assert!(registry.unregister("@every_five")?);
    assert!(!registry.unregister("@every_five")?);
    Ok(())
}
```

Custom alias names must start with `@` followed by ASCII letters, digits, or underscores (`^@[A-Za-z0-9_]+$`), are matched ASCII case-insensitively, and cannot overwrite or unregister built-in aliases. Registering an alias that points to another alias stores its canonical five-field expression.

## Inspecting and mutating expressions

Read fields with `expression()`, `parts()`, `part(FieldPosition)`, or `part_at(usize)`. Replace expressions or individual fields atomically with `set_expression`, `set_part`, or `set_part_at`; if validation fails, the existing expression stays unchanged.

## Bounded parsing and search limits

To keep untrusted inputs bounded in memory and CPU time, the parser and schedule search enforce fixed ceilings:

| Constant | Value | Error when exceeded |
| --- | --- | --- |
| `MAX_EXPRESSION_LEN` | `1024` bytes | `CronError::ExpressionTooLong` |
| `MAX_FIELD_LEN` | `256` bytes | `CronError::FieldTooLong(FieldPosition)` |
| `MAX_LIST_ITEMS` | `128` items | `CronError::TooManyListItems(FieldPosition)` |
| `MAX_ALIAS_NAME_LEN` | `64` bytes | `CronError::InvalidAliasName` |
| `DEFAULT_MAX_ITERATION_COUNT` | `1000` steps | `CronError::ImpossibleExpression` |
| `MAX_ITERATION_COUNT_LIMIT` | `100_000` steps | `CronError::InvalidMaxIterationCount` |
| `MAX_MULTIPLE_RUN_DATES` | `10_000` dates | `CronError::InvalidMultipleRunCount` |

Raise the per-expression search budget up to `MAX_ITERATION_COUNT_LIMIT` with `set_max_iteration_count` or `with_max_iteration_count` when querying sparse schedules far into the future.
