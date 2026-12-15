// Ported from dragonmantank/cron-expression v3.6.1 (MIT License).
use std::collections::BTreeMap;

use crate::{CronError, CronExpression, MAX_ALIAS_NAME_LEN, MAX_EXPRESSION_LEN};

/// An independent registry of built-in and custom aliases.
/// PHP: `CronExpression::$registeredAliases`. For example, register `@backup` for `"0 3 * * *"`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AliasRegistry {
    aliases: BTreeMap<String, String>,
}

impl Default for AliasRegistry {
    fn default() -> Self {
        Self {
            aliases: CronExpression::BUILTIN_MAPPINGS
                .into_iter()
                .map(|(alias, expression)| (alias.into(), expression.into()))
                .collect(),
        }
    }
}

impl AliasRegistry {
    /// Create a registry with the built-in aliases, including `@daily`.
    /// PHP: the initial value of `CronExpression::$registeredAliases`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Register a name such as `@backup_1` for a valid expression.
    /// PHP: `CronExpression::registerAlias`.
    pub fn register(&mut self, alias: &str, expression: &str) -> Result<(), CronError> {
        if expression.len() > MAX_EXPRESSION_LEN {
            return Err(CronError::ExpressionTooLong);
        }
        let parsed = self
            .parse(expression)
            .map_err(|_| CronError::InvalidAliasExpression(expression.into()))?;
        if alias.len() > MAX_ALIAS_NAME_LEN {
            return Err(CronError::InvalidAliasName(
                alias.chars().take(MAX_ALIAS_NAME_LEN).collect(),
            ));
        }
        if !alias.strip_prefix('@').is_some_and(|name| {
            !name.is_empty() && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
        }) {
            return Err(CronError::InvalidAliasName(alias.into()));
        }
        let key = alias.to_ascii_lowercase();
        if self.aliases.contains_key(&key) {
            return Err(CronError::AliasAlreadyRegistered(alias.into()));
        }
        self.aliases.insert(key, parsed.expression());
        Ok(())
    }

    /// Remove an alias such as `@backup`. Return `false` if it was absent.
    /// PHP: `CronExpression::unregisterAlias`.
    pub fn unregister(&mut self, alias: &str) -> Result<bool, CronError> {
        if CronExpression::BUILTIN_MAPPINGS
            .iter()
            .any(|&(name, _)| name.eq_ignore_ascii_case(alias))
        {
            return Err(CronError::BuiltInAlias(alias.into()));
        }
        Ok(alias.len() <= MAX_ALIAS_NAME_LEN && self.aliases.remove(&alias.to_ascii_lowercase()).is_some())
    }

    /// Test whether a case-insensitive name such as `@DAILY` is registered.
    /// PHP: `CronExpression::supportsAlias`.
    pub fn supports(&self, alias: &str) -> bool {
        self.get(alias).is_some()
    }

    /// Read one alias mapping, for example `@hourly` maps to `"0 * * * *"`.
    /// PHP: lookup in `CronExpression::getAliases`.
    pub fn get(&self, alias: &str) -> Option<&str> {
        if alias.len() > MAX_ALIAS_NAME_LEN {
            return None;
        }
        self.aliases.get(&alias.to_ascii_lowercase()).map(String::as_str)
    }

    /// Access all mappings, keyed by lower-case names such as `@daily`.
    /// PHP: `CronExpression::getAliases`.
    pub fn aliases(&self) -> &BTreeMap<String, String> {
        &self.aliases
    }

    /// Parse an expression or a registered alias such as `@backup`.
    /// PHP: `CronExpression::__construct`.
    pub fn parse(&self, expression: &str) -> Result<CronExpression, CronError> {
        CronExpression::parse_with_aliases(expression, self)
    }

    /// Test whether an expression or registered alias such as `@backup` parses.
    /// PHP: `CronExpression::isValidExpression`.
    pub fn is_valid(&self, expression: &str) -> bool {
        CronExpression::is_valid_with_aliases(expression, self)
    }
}
