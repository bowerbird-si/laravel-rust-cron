# Troubleshooting

Diagnose and fix common parsing, scheduling, timezone, and Laravel integration errors in `laravel-rust-cron`.

## Error reference

| Error variant | Cause | Fix |
| --- | --- | --- |
| `CronError::ExpressionTooLong` | Expression exceeds `MAX_EXPRESSION_LEN` (`1024` bytes). | Trim whitespace or reject oversized user input before parsing. |
| `CronError::FieldTooLong(pos)` | One field exceeds `MAX_FIELD_LEN` (`256` bytes). | Simplify long lists using ranges or steps (for example `0-59/5` instead of listing every minute). |
| `CronError::TooManyListItems(pos)` | A comma list has more than `MAX_LIST_ITEMS` (`128` entries). | Replace repeated entries with ranges or stepped ranges. |
| `CronError::InvalidExpression(expr)` | Fewer than five parts, `?` in minute/hour/month, or `?` in both day-of-month and day-of-week. | Supply five fields and use `?` in at most one day field. |
| `CronError::InvalidField { position, value }` | Out-of-range value, numeric step base (`0/5`, `1/10`), zero/negative step (`*/0`, `*/-5`), float (`1.5`), `L`/`W` inside a day-of-month list (`5W,L`), or invalid `#` occurrence outside `1..=5`. | Use `*/5` or `0-59/5` for stepped ranges, keep `L`/`W` standalone in day-of-month, and verify field bounds in [Cron expressions and aliases](expressions.md). |
| `CronError::InvalidPosition(pos)` | More than five fields (such as a six-field expression with a year or seconds field) or `set_part_at(pos, ...)` with `pos >= 5`. | Drop the seconds or year field; only standard five-field cron expressions are supported. |
| `CronError::InvalidTimezone(name)` | Unrecognized IANA zone name, malformed UTC offset, or name longer than 128 bytes. | Pass a valid IANA name such as `"Europe/London"` or an offset such as `"+05:45"`. |
| `CronError::InvalidMaxIterationCount(n)` | `set_max_iteration_count(n)` exceeded `MAX_ITERATION_COUNT_LIMIT` (`100_000`). | Pass a value in `0..=100_000`. |
| `CronError::InvalidMultipleRunCount(n)` | `multiple_run_dates(n, ...)` exceeded `MAX_MULTIPLE_RUN_DATES` (`10_000`). | Paginate requests by passing the last returned timestamp as the next `current_time` with `allow_current(false)`. |
| `CronError::ImpossibleExpression` | No match was found within `max_iteration_count` (for example `0 0 31 2 *`, `max_iteration_count == 0`, or a sparse schedule with a large `nth`). | Verify the calendar date exists (like Feb 31), or raise the budget with `with_max_iteration_count(2000)` for valid sparse schedules. |
| `CronError::InvalidAliasName` | Alias does not match `^@[A-Za-z0-9_]+$` or exceeds `MAX_ALIAS_NAME_LEN` (`64` bytes). | Start custom aliases with `@` and use ASCII letters, digits, and underscores only. |
| `CronError::InvalidAliasExpression` | Expression passed to `register` failed cron validation. | Fix the target cron string (or register any referenced custom alias first). |
| `CronError::AliasAlreadyRegistered` | Alias already exists (checked ASCII case-insensitively, including built-ins). | Choose a distinct name or unregister the custom alias first. |
| `CronError::BuiltInAlias` | Attempted to `unregister` one of the seven built-in macros (`@yearly`, `@annually`, `@monthly`, `@weekly`, `@daily`, `@midnight`, `@hourly`). | Built-in macros are permanent; only custom aliases can be unregistered. |

## Frequently asked questions

### Why did `0 1 * * 0` run at `02:00+01:00` in `Europe/London` on 2021-03-28?

On 2021-03-28, `Europe/London` jumped from `00:59+00:00` straight to `02:00+01:00`, so `01:00` never occurred. Matching `dragonmantank/cron-expression` v3.6.1, schedules targeting a skipped spring-forward hour run in the first existing hour after the jump instead of being missed.

### Why did `is_due` return `true` when seconds were non-zero?

Cron schedules have minute resolution. Both `is_due` and the run-date search truncate seconds and subseconds to `:00` before matching, matching PHP's `CronExpression::isDue`.

### Why did `CronExpressionExt` panic outside a request?

`CronExpressionExt` methods (`is_due_now`, `next_run_from_now`, etc.) read `laravel::now()`, which requires an active Laravel application context. Run them inside a handler, job, command, or `app.scope(...)`, or pass an explicit `ZonedDateTime` to the core methods (`is_due`, `next_run_date`) instead.

### Why did `CronRule` reject my custom `@alias`?

Check that `CronServiceProvider` is registered on the `Application` and that validation runs inside `app.scope(...)` (or pass `.with_aliases(registry.snapshot())` directly to `CronRule`). Without an active provider, `CronRule` recognizes only the seven built-in macros.

### Reporting security issues

See the [security policy](../SECURITY.md) for how to report a vulnerability privately.
