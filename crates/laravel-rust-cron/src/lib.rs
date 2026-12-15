//! Cron expressions, run date calculation, and validation for Laravel for Rust.
//!
//! Upstream: <https://github.com/dragonmantank/cron-expression>
//!
//! ```
//! assert_eq!(laravel_rust_cron::version(), env!("CARGO_PKG_VERSION"));
//! ```
#![forbid(unsafe_code)]
#![deny(missing_docs)]

mod clock;
mod provider;
mod registry;
mod rule;

pub use clock::CronExpressionExt;
pub use laravel_rust_cron_core::{
    AliasRegistry, CronError, CronExpression, DEFAULT_MAX_ITERATION_COUNT, FieldPosition, MAX_ALIAS_NAME_LEN,
    MAX_EXPRESSION_LEN, MAX_FIELD_LEN, MAX_ITERATION_COUNT_LIMIT, MAX_LIST_ITEMS, MAX_MULTIPLE_RUN_DATES,
    MultipleRunOptions, RunOptions, jiff, resolve_timezone,
};
pub use provider::CronServiceProvider;
pub use registry::CronRegistry;
pub use rule::{CronRule, DEFAULT_VALIDATION_MESSAGE};

/// The version of this crate.
///
/// ```
/// assert!(!laravel_rust_cron::version().is_empty());
/// ```
pub fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

#[cfg(test)]
mod tests {
    #[test]
    fn version_is_set() {
        assert_eq!(super::version(), env!("CARGO_PKG_VERSION"));
    }
}
