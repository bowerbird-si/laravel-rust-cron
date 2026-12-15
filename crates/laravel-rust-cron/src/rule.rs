use laravel::{
    context::Context,
    validation::{Field, Rule, RuleError, ValidationRule},
};

use crate::{AliasRegistry, CronExpression, CronRegistry};

/// Default validation error template. Laravel replaces `:attribute` with the field label.
/// For example, the `schedule` field gets "The schedule must be a valid cron expression."
pub const DEFAULT_VALIDATION_MESSAGE: &str = "The :attribute must be a valid cron expression.";

/// Validate five-field cron expressions and aliases, for example `"15 9 * * MON-FRI"` or `@daily`.
/// PHP equivalent: a Laravel validation rule using `CronExpression::isValidExpression`.
///
/// The rule uses the application's [`CronRegistry`] when available and built-in aliases
/// otherwise. Set [`Self::with_aliases`] to specify the aliases for a particular rule.
/// Pair it with `required` for a mandatory field.
///
/// ```
/// use laravel::validation::{Rule, Rules};
/// use laravel_rust_cron::CronRule;
///
/// let rules = Rules::new().field("schedule", [Rule::required(), CronRule::new().into()]);
/// # let _ = rules;
/// ```
#[derive(Clone, Debug, Default)]
pub struct CronRule {
    aliases: Option<AliasRegistry>,
    message: Option<String>,
}

impl CronRule {
    /// Create a rule using the default message and the application's aliases, if available.
    pub fn new() -> Self {
        Self::default()
    }

    /// Validate with an explicit registry, for example `.with_aliases(registry.snapshot())`.
    /// PHP: use these mappings for the `CronExpression::isValidExpression` check.
    #[must_use]
    pub fn with_aliases(mut self, aliases: AliasRegistry) -> Self {
        self.aliases = Some(aliases);
        self
    }

    /// Set a message template such as `"Enter a cron schedule for :attribute."` and keep the builder.
    #[must_use]
    pub fn with_message(mut self, message: impl Into<String>) -> Self {
        self.message = Some(message.into());
        self
    }

    /// Set a message template and convert into a Laravel [`Rule`].
    /// For example, `.message("Enter a cron schedule.")`.
    #[must_use]
    pub fn message(self, message: impl Into<String>) -> Rule {
        Rule::from(self).message(message)
    }

    async fn accepts(&self, expression: &str) -> bool {
        if let Some(aliases) = &self.aliases {
            return aliases.is_valid(expression);
        }
        // Laravel 0.3 resolution requires an active context and returns an error for an absent binding.
        if Context::current().is_some()
            && let Ok(registry) = laravel::resolve::<CronRegistry>().await
        {
            return registry.is_valid(expression);
        }
        CronExpression::is_valid(expression)
    }
}

impl ValidationRule for CronRule {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        let Some(value) = field.value.filter(|value| !value.is_null()) else {
            return Ok(());
        };

        if let Some(text) = value.as_str()
            && (text.is_empty() || self.accepts(text).await)
        {
            return Ok(());
        }

        Err(field.reject(self.message.as_deref().unwrap_or(DEFAULT_VALIDATION_MESSAGE)))
    }
}

impl From<CronRule> for Rule {
    fn from(rule: CronRule) -> Self {
        Self::custom(rule)
    }
}
