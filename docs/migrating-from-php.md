# Migrating from PHP

This page lists each dragonmantank/cron-expression call and its Rust equivalent, for code moving from PHP.

| PHP | Rust |
| --- | --- |
| `new CronExpression($value)` | `CronExpression::parse(value)` |
| `isValidExpression($value)` | `CronExpression::is_valid(value)` |
| `getExpression()`, `getParts()` | `expression()`, `parts()` |
| `setExpression($value)`, `setPart($position, $value)` | `set_expression(value)`, `set_part_at(position, value)` |
| `isDue($date, $zone)` | `is_due_in_tz(&date, zone)` |
| `getNextRunDate`, `getPreviousRunDate` | `next_run_date_with`, `previous_run_date_with` with `RunOptions` |
| `getMultipleRunDates` | `multiple_run_dates` with `MultipleRunOptions` |
| `registerAlias`, `unregisterAlias` | `AliasRegistry::register`, `AliasRegistry::unregister` |

## Differences from PHP

- `LW` selects the last Monday through Friday of the month. Check existing `LW` schedules when migrating from PHP 3.6.1, which can select a date near the start of a month. [Upstream issue #168](https://github.com/dragonmantank/cron-expression/issues/168).
- The core has five fixed fields. Evaluate rules from a custom PHP field factory in the calling application.
- Failed edits leave the schedule intact. An instant that satisfies both day fields counts as one match when skipping matches with `RunOptions::nth`.
- Expressions, fields, aliases, lists and searches have upper bounds. The [README](../README.md#differences-from-php) lists the limits.
