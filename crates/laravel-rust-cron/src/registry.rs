use std::{
    collections::BTreeMap,
    sync::{Arc, RwLock, RwLockReadGuard, RwLockWriteGuard},
};

use crate::{AliasRegistry, CronError, CronExpression};

/// Shared cron aliases for dependency injection. Clones reference the same registry.
///
/// PHP: `CronExpression::$registeredAliases`. Each Laravel application can have its own registry.
///
/// ```
/// use laravel_rust_cron::CronRegistry;
///
/// let registry = CronRegistry::new();
/// registry.register("@backup", "0 3 * * *")?;
/// assert!(registry.clone().is_valid("@backup"));
/// # Ok::<(), laravel_rust_cron::CronError>(())
/// ```
#[derive(Clone, Debug, Default)]
pub struct CronRegistry {
    aliases: Arc<RwLock<AliasRegistry>>,
}

impl CronRegistry {
    /// Create a shared registry with built-in aliases such as `@daily`.
    /// PHP: the initial value of `CronExpression::$registeredAliases`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Share an existing set of aliases, such as a [`Self::snapshot`] from another registry.
    /// PHP: initialize `CronExpression::$registeredAliases` with custom mappings.
    pub fn from_aliases(aliases: AliasRegistry) -> Self {
        Self {
            aliases: Arc::new(RwLock::new(aliases)),
        }
    }

    /// Register a name such as `@backup` for `"0 3 * * *"`.
    /// PHP: `CronExpression::registerAlias`.
    pub fn register(&self, alias: &str, expression: &str) -> Result<(), CronError> {
        self.write().register(alias, expression)
    }

    /// Remove a custom alias such as `@backup`. Return `false` if it was absent.
    /// PHP: `CronExpression::unregisterAlias`.
    pub fn unregister(&self, alias: &str) -> Result<bool, CronError> {
        self.write().unregister(alias)
    }

    /// Test whether a case-insensitive alias such as `@DAILY` is registered.
    /// PHP: `CronExpression::supportsAlias`.
    pub fn supports(&self, alias: &str) -> bool {
        self.read().supports(alias)
    }

    /// Copy an alias mapping, for example `@hourly` maps to `"0 * * * *"`.
    /// PHP: lookup in `CronExpression::getAliases`.
    pub fn get(&self, alias: &str) -> Option<String> {
        self.read().get(alias).map(str::to_owned)
    }

    /// Copy all mappings, keyed by lower-case names such as `@daily`.
    /// PHP: `CronExpression::getAliases`.
    pub fn aliases(&self) -> BTreeMap<String, String> {
        self.read().aliases().clone()
    }

    /// Parse a five-field expression or an alias such as `@backup`.
    /// PHP: `CronExpression::__construct`.
    pub fn parse(&self, expression: &str) -> Result<CronExpression, CronError> {
        self.read().parse(expression)
    }

    /// Check whether an expression or an alias such as `@backup` parses.
    /// PHP: `CronExpression::isValidExpression`.
    pub fn is_valid(&self, expression: &str) -> bool {
        self.read().is_valid(expression)
    }

    /// Copy the current aliases into an independent registry, for example for a validation rule.
    /// PHP: copy the mappings from `CronExpression::getAliases`.
    pub fn snapshot(&self) -> AliasRegistry {
        self.read().clone()
    }

    fn read(&self) -> RwLockReadGuard<'_, AliasRegistry> {
        self.aliases.read().unwrap_or_else(|error| error.into_inner())
    }

    fn write(&self) -> RwLockWriteGuard<'_, AliasRegistry> {
        self.aliases.write().unwrap_or_else(|error| error.into_inner())
    }
}
