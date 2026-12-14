//! Rust port of dragonmantank/cron-expression: parse and validate cron expressions and compute run dates with timezones and DST.
//!
//! Upstream: <https://github.com/dragonmantank/cron-expression>
//!
//! ```
//! assert_eq!(laravel_rust_cron::version(), env!("CARGO_PKG_VERSION"));
//! ```
#![forbid(unsafe_code)]
#![deny(missing_docs)]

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
