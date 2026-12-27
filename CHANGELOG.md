# Changelog

All notable changes to this package. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow the package standards'
versioning rules: while the version is `0.x`, a minor release may break, a patch never does.

## [Unreleased]

## [0.4.0] - 2026-12-27

Requires `laravel-rust` 0.7 (was 0.5).

### Changed

- **Breaking:** requires `laravel-rust` 0.7 (was 0.5).

### Migration from 0.3
Update both dependencies if you use the Laravel adapter.
Before:

```toml
[dependencies]
laravel-rust = "0.5"
laravel-rust-cron = "0.3"
```

After:

```toml
[dependencies]
laravel-rust = "0.7"
laravel-rust-cron = "0.4"
```

If you use only `laravel-rust-cron-core`, update it to `"0.4"`. The core crate remains independent of Laravel.

## [0.3.0] - 2026-12-23

Requires `laravel-rust` 0.5 (was 0.4).

### Changed

- **Breaking:** requires `laravel-rust` 0.5 (was 0.4).

### Added

- A Discord community badge, a "Questions and help" contact in the issue chooser and `SUPPORT.md`.

### Fixed

- The install commands in the README and the getting-started guide name the current version.

### Migration from 0.2

Update both dependencies if you use the Laravel adapter.

Before:

```toml
[dependencies]
laravel-rust = "0.4"
laravel-rust-cron = "0.2"
```

After:

```toml
[dependencies]
laravel-rust = "0.5"
laravel-rust-cron = "0.3"
```

If you use only `laravel-rust-cron-core`, update it to `"0.3"`. The core crate remains independent of Laravel.

## [0.2.0] - 2026-12-17

Requires `laravel-rust` 0.4 (was 0.3).

### Changed

- **Breaking:** requires `laravel-rust` 0.4 (was 0.3).

### Migration from 0.1

Update both dependencies if you use the Laravel adapter.

Before:

```toml
[dependencies]
laravel-rust = "0.3"
laravel-rust-cron = "0.1"
```

After:

```toml
[dependencies]
laravel-rust = "0.4"
laravel-rust-cron = "0.2"
```

If you use only `laravel-rust-cron-core`, update it to `"0.2"`. The core crate remains independent of Laravel.

## [0.1.0] - 2026-12-15

Requires `laravel-rust` 0.3 for `laravel-rust-cron`. `laravel-rust-cron-core` is framework-free.

### Added

- Framework-free `laravel-rust-cron-core` crate porting `dragonmantank/cron-expression` v3.6.1 on `jiff` 1.x: five-field cron parsing, validation, `@`-macros, `L`/`W`/`LW`/`#`/`?` modifiers, day-of-month/day-of-week union semantics, scoped `AliasRegistry`, and bounded parsing/search limits.
- Timezone and DST evaluation (`is_due`, `next_run_date`, `previous_run_date`, `multiple_run_dates`) across spring-forward gaps, fall-back folds, midnight transitions, and 30- or 45-minute offsets, verified against 183 PHP 8.5 fixtures.
- Laravel for Rust 0.3 adapter crate (`laravel-rust-cron`) providing `CronRule`, `CronServiceProvider`, `CronRegistry`, and `CronExpressionExt` bound to `laravel::now()` and `Application::travel_to`.
- User documentation in `docs/` (`getting-started`, `expressions`, `timezones-and-dst`, `cookbook`, `migrating-from-php`, `troubleshooting`, and `home.toml`).
