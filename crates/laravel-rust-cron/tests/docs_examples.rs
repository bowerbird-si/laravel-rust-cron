//! Compile-and-assert backing tests for every snippet in docs/*.md and docs/home.toml.

use laravel::{Application, config::Env, validation::Validate};
use laravel_rust_cron::{
    AliasRegistry, CronError, CronExpression, CronExpressionExt, CronRegistry, CronRule, CronServiceProvider,
    MultipleRunOptions, RunOptions, jiff::ZonedDateTime, resolve_timezone,
};
use serde::Deserialize;

#[test]
fn docs_getting_started_next_sunday_run() -> Result<(), Box<dyn std::error::Error>> {
    let cron = CronExpression::parse("0 1 * * 0")?;
    let before: ZonedDateTime = "2021-03-28T00:00:00+00:00[Europe/London]".parse()?;

    assert!(!cron.is_due(&before));
    let next = cron.next_run_date(&before)?;
    assert_eq!(next.to_string(), "2021-03-28T02:00:00+01:00[Europe/London]");
    Ok(())
}

#[derive(Deserialize, Validate)]
struct ScheduleForm {
    #[validate(required, CronRule::new())]
    expression: String,
}

#[tokio::test]
async fn docs_getting_started_validate_custom_alias() -> laravel::Result<()> {
    let app = Application::configure()
        .replace_env(Env::default())
        .with_providers(|providers| {
            providers.add(CronServiceProvider::new().alias("@sunday", "0 1 * * 0"));
        })
        .try_create()?;
    app.boot().await?;

    app.scope(async || {
        let form = ScheduleForm {
            expression: "@sunday".into(),
        };
        form.validate().await?;
        Ok(())
    })
    .await
}

#[test]
fn docs_expressions_custom_aliases() -> Result<(), CronError> {
    let mut registry = AliasRegistry::new();
    registry.register("@every_five", "*/5 * * * *")?;
    registry.register("@nightly", "@daily")?;

    assert!(registry.supports("@EVERY_FIVE"));
    assert_eq!(registry.parse("@nightly")?.expression(), "0 0 * * *");
    assert!(registry.unregister("@every_five")?);
    assert!(!registry.unregister("@every_five")?);
    Ok(())
}

#[test]
fn docs_timezones_evaluate_in_new_york() -> Result<(), Box<dyn std::error::Error>> {
    let cron = CronExpression::parse("0 7 * * *")?;
    let london_instant: ZonedDateTime = "2017-10-17T10:00:00+01:00[Europe/London]".parse()?;
    let ny = resolve_timezone("America/New_York")?;

    let prev = cron.previous_run_date_with(
        &london_instant,
        &RunOptions::default().allow_current(true).timezone(ny),
    )?;
    assert_eq!(prev.to_string(), "2017-10-16T07:00:00-04:00[America/New_York]");
    Ok(())
}

#[derive(Deserialize, Validate)]
struct CreateJobSchedule {
    #[validate(
        required,
        CronRule::new().with_message("Enter a valid cron schedule for :attribute.")
    )]
    schedule: String,
}

#[tokio::test]
async fn docs_cookbook_validate_schedule_input() -> laravel::Result<()> {
    let app = Application::configure()
        .replace_env(Env::default())
        .with_providers(|providers| {
            providers.add(
                CronServiceProvider::new()
                    .alias("@business_hours", "0 9-17 * * MON-FRI")
                    .alias("@month_end", "0 18 LW * *"),
            );
        })
        .try_create()?;
    app.boot().await?;

    let canonical = app
        .scope(async || {
            let form = CreateJobSchedule {
                schedule: "@business_hours".into(),
            };
            form.validate().await?;

            let registry = laravel::resolve::<CronRegistry>().await?;
            let parsed = registry
                .parse(&form.schedule)
                .map_err(|error| laravel::abort_with(422, error.to_string()))?;
            Ok::<String, laravel::Error>(parsed.expression())
        })
        .await?;
    assert_eq!(canonical, "0 9-17 * * MON-FRI");
    Ok(())
}

#[test]
fn docs_cookbook_preview_runs_across_chicago_fall_back() -> Result<(), Box<dyn std::error::Error>> {
    let from: ZonedDateTime = "2025-11-02T00:00:00-05:00[America/Chicago]".parse()?;
    let cron = CronExpression::parse("30 */1 * * *")?;
    let tz = resolve_timezone("America/Chicago")?;
    let options = MultipleRunOptions::default().allow_current(true).timezone(tz);

    let runs: Vec<String> = cron
        .multiple_run_dates(4, &from, &options)?
        .into_iter()
        .map(|dt| dt.to_string())
        .collect();
    assert_eq!(
        runs,
        vec![
            "2025-11-02T00:30:00-05:00[America/Chicago]",
            "2025-11-02T01:30:00-05:00[America/Chicago]",
            "2025-11-02T01:30:00-06:00[America/Chicago]",
            "2025-11-02T02:30:00-06:00[America/Chicago]",
        ]
    );
    Ok(())
}

#[tokio::test]
async fn docs_cookbook_test_london_schedule() -> Result<(), Box<dyn std::error::Error>> {
    let app = Application::configure()
        .replace_env(Env::default())
        .try_create()?;

    let frozen: ZonedDateTime = "2026-07-06T08:15:42+00:00[UTC]".parse()?;
    app.travel_to(frozen.timestamp());

    app.scope(async || {
        let cron = CronExpression::parse("15 9 * * MON-FRI")?;
        let london = resolve_timezone("Europe/London")?;

        assert!(cron.is_due_now_in(&london));
        assert!(!cron.is_due_now());

        let next = cron.next_run_from_now_with(&RunOptions::default().timezone(london))?;
        assert_eq!(next.to_string(), "2026-07-07T09:15:00+01:00[Europe/London]");
        Ok::<(), Box<dyn std::error::Error>>(())
    })
    .await
}

#[test]
fn docs_cookbook_sparse_annual_runs() -> Result<(), Box<dyn std::error::Error>> {
    let from: ZonedDateTime = "2015-04-28T00:00:00+00:00[UTC]".parse()?;
    let cron = CronExpression::parse("0 0 12 1 *")?.with_max_iteration_count(2000)?;
    let runs = cron.multiple_run_dates(9, &from, &MultipleRunOptions::default().allow_current(true))?;
    assert_eq!(runs.len(), 9);
    assert_eq!(runs[0].year(), 2016);
    assert_eq!(runs[8].year(), 2024);
    Ok(())
}
