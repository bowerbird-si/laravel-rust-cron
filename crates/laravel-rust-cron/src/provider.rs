use std::sync::Arc;

use laravel::{
    container::{Container, Registrar},
    foundation::ServiceProvider,
};

use crate::{AliasRegistry, CronRegistry};

/// Register one shared [`CronRegistry`] per Laravel application.
///
/// Custom aliases are registered in declaration order. An invalid mapping, including
/// a duplicate alias, stops the application from booting.
///
/// ```
/// use laravel::Application;
/// use laravel_rust_cron::CronServiceProvider;
///
/// let builder = Application::configure().with_providers(|providers| {
///     providers.add(CronServiceProvider::new().alias("@backup", "0 3 * * *"));
/// });
/// # let _ = builder;
/// ```
#[derive(Clone, Debug, Default)]
#[non_exhaustive]
pub struct CronServiceProvider {
    aliases: Vec<(String, String)>,
}

impl CronServiceProvider {
    /// Create a provider that installs built-in aliases such as `@daily`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Configure an alias for startup, for example `.alias("@backup", "0 3 * * *")`.
    /// PHP: `CronExpression::registerAlias` during application startup.
    #[must_use]
    pub fn alias(mut self, alias: impl Into<String>, expression: impl Into<String>) -> Self {
        self.aliases.push((alias.into(), expression.into()));
        self
    }
}

impl ServiceProvider for CronServiceProvider {
    fn register(&self, app: &mut Registrar) {
        let aliases: Arc<[(String, String)]> = self.aliases.clone().into();
        app.singleton(move |_| {
            let aliases = Arc::clone(&aliases);
            async move {
                let mut registry = AliasRegistry::new();
                for (alias, expression) in aliases.iter() {
                    registry
                        .register(alias, expression)
                        .map_err(|error| laravel::abort_with(500, error.to_string()))?;
                }
                Ok(CronRegistry::from_aliases(registry))
            }
        });
    }

    async fn boot(&self, app: &Container) -> laravel::Result<()> {
        app.resolve::<CronRegistry>().await?;
        Ok(())
    }
}
