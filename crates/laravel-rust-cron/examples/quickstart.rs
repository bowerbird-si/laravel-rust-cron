//! Evaluate a schedule across a DST change and validate a custom alias in Laravel.

use laravel::{Application, validation::Validate};
use laravel_rust_cron::{CronExpression, CronRule, CronServiceProvider, jiff::ZonedDateTime};
use serde::Deserialize;

#[derive(Deserialize, Validate)]
struct Schedule {
    #[validate(required, CronRule::new())]
    expression: String,
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> laravel::Result<()> {
    let sunday = CronExpression::parse("0 1 * * 0")?;
    let before_change: ZonedDateTime = "2021-03-28T00:00:00+00:00[Europe/London]".parse()?;
    assert!(!sunday.is_due(&before_change));
    let next = sunday.next_run_date(&before_change)?;
    println!("Next run: {next}"); // 2021-03-28T02:00:00+01:00[Europe/London]

    let app = Application::configure()
        .with_providers(|providers| {
            providers.add(CronServiceProvider::new().alias("@sunday", "0 1 * * 0"));
        })
        .try_create()?;
    app.boot().await?;
    app.scope(async || {
        let input = Schedule {
            expression: "@sunday".into(),
        };
        input.validate().await
    })
    .await?;

    Ok(())
}
