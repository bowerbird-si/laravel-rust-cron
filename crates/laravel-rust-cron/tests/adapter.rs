//! Integration tests for the Laravel cron adapter.

use std::{sync::Barrier, thread};

use laravel::{
    Application,
    config::Env,
    validation::{Rule, Rules, ValidationError},
};
use laravel_rust_cron::{
    AliasRegistry, CronError, CronExpression, CronExpressionExt, CronRegistry, CronRule, CronServiceProvider,
    DEFAULT_VALIDATION_MESSAGE, MAX_MULTIPLE_RUN_DATES, MultipleRunOptions, RunOptions, jiff::ZonedDateTime,
    resolve_timezone,
};
use serde_json::{Map, Value, json};

const WEEKDAYS: &str = "15 9 * * MON-FRI";

fn application(provider: Option<CronServiceProvider>) -> Application {
    Application::configure()
        .replace_env(Env::default())
        .with_providers(|providers| {
            if let Some(provider) = provider {
                providers.add(provider);
            }
        })
        .create()
}

fn date(text: &str) -> ZonedDateTime {
    text.parse()
        .unwrap_or_else(|error| panic!("invalid test date {text}: {error}"))
}

fn input(value: Value) -> Map<String, Value> {
    Map::from_iter([("cron".into(), value)])
}

fn rules(rule: CronRule) -> Rules {
    Rules::new().field("cron", [Rule::from(rule)])
}

fn cron_errors(result: Result<(), ValidationError>) -> Vec<String> {
    let Err(ValidationError::Invalid(errors)) = result else {
        panic!("expected Laravel validation errors, got {result:?}");
    };
    errors.errors()["cron"].clone()
}

#[tokio::test]
async fn schedule_uses_the_laravel_test_clock() {
    let app = application(None);
    let monday = date("2026-07-06T09:15:30+00:00[UTC]");
    app.travel_to(monday.timestamp());

    app.scope(async || {
        let weekday = CronExpression::parse(WEEKDAYS).unwrap();
        assert_eq!(laravel::now(), monday);
        assert!(weekday.is_due_now());

        let london = resolve_timezone("Europe/London").unwrap();
        assert!(!weekday.is_due_now_in(&london));
        let london_midmorning = CronExpression::parse("15 10 * * MON-FRI").unwrap();
        assert!(london_midmorning.is_due_now_in(&london));
        assert!(london_midmorning.is_due_now_in_tz("Europe/London").unwrap());
        assert!(matches!(
            weekday.is_due_now_in_tz("Invalid/Timezone"),
            Err(CronError::InvalidTimezone(_))
        ));

        let next = date("2026-07-07T09:15:00+00:00[UTC]");
        let previous = date("2026-07-03T09:15:00+00:00[UTC]");
        assert_eq!(weekday.next_run_from_now().unwrap(), next);
        assert_eq!(weekday.previous_run_from_now().unwrap(), previous);
        assert_eq!(
            weekday
                .next_run_from_now_with(&RunOptions::default().timezone(london).nth(1))
                .unwrap(),
            date("2026-07-08T09:15:00+01:00[Europe/London]")
        );
        let current_minute = date("2026-07-06T09:15:00+00:00[UTC]");
        assert_eq!(
            weekday
                .previous_run_from_now_with(&RunOptions::default().allow_current(true))
                .unwrap(),
            current_minute
        );
        let options = MultipleRunOptions::default().invert(true).allow_current(true);
        assert_eq!(
            weekday.multiple_runs_from_now(2, &options).unwrap(),
            [current_minute, previous]
        );
        assert!(matches!(
            weekday.multiple_runs_from_now(MAX_MULTIPLE_RUN_DATES + 1, &options),
            Err(CronError::InvalidMultipleRunCount(_))
        ));

        app.travel_to(date("2026-07-06T09:16:00+00:00[UTC]").timestamp());
        assert!(!weekday.is_due_now());
    })
    .await;
}

#[tokio::test]
async fn standalone_validation_accepts_expressions_and_built_in_aliases() {
    let rules = rules(CronRule::new());
    for valid in [WEEKDAYS, "@daily", "@HOURLY"] {
        assert!(rules.validate(&input(json!(valid))).await.is_ok(), "{valid}");
    }
    for invalid in [
        json!("60 * * * *"),
        json!("@missing"),
        json!(42),
        json!(false),
        json!(["* * * * *"]),
        json!({"value": "@daily"}),
    ] {
        assert_eq!(
            cron_errors(rules.validate(&input(invalid)).await),
            [DEFAULT_VALIDATION_MESSAGE.replace(":attribute", "cron")]
        );
    }
}

#[tokio::test]
async fn missing_null_and_empty_values_follow_laravel_required() {
    let optional = rules(CronRule::new());
    let required = Rules::new().field("cron", [Rule::required(), CronRule::new().into()]);
    for value in [Map::new(), input(Value::Null), input(json!(""))] {
        assert!(optional.validate(&value).await.is_ok());
        assert_eq!(
            cron_errors(required.validate(&value).await),
            ["The cron field is required."]
        );
    }
    assert!(required.validate(&input(json!(WEEKDAYS))).await.is_ok());
}

#[tokio::test]
async fn custom_messages_replace_the_attribute() {
    for rule in [
        CronRule::new().with_message("Check :attribute.").into(),
        CronRule::new()
            .with_message("Old message.")
            .message("Check :attribute."),
    ] {
        let rules = Rules::new().field("cron", [rule]);
        assert_eq!(
            cron_errors(rules.validate(&input(json!("bad"))).await),
            ["Check cron."]
        );
    }
}

#[tokio::test]
async fn validation_inside_an_app_without_a_provider_falls_back_to_built_ins() {
    application(None)
        .scope(async || {
            let rules = rules(CronRule::new());
            assert!(rules.validate(&input(json!("@daily"))).await.is_ok());
            assert!(!cron_errors(rules.validate(&input(json!("@missing"))).await).is_empty());
        })
        .await;
}

#[tokio::test]
async fn provider_registry_is_shared_and_explicit_aliases_take_precedence() {
    let app = application(Some(
        CronServiceProvider::new()
            .alias("@backup", "0 3 * * *")
            .alias("@nightly", "0 2 * * *"),
    ));
    app.boot().await.unwrap();

    let registry = app.resolve::<CronRegistry>().await;
    assert_eq!(registry.parse("@nightly").unwrap().expression(), "0 2 * * *");
    registry.register("@report", WEEKDAYS).unwrap();

    let mut aliases = AliasRegistry::new();
    aliases.register("@local", "0 4 * * *").unwrap();
    let local = rules(CronRule::new().with_aliases(aliases));

    app.scope(async || {
        let shared = rules(CronRule::new());
        for alias in ["@backup", "@nightly", "@report"] {
            assert!(shared.validate(&input(json!(alias))).await.is_ok());
        }
        assert!(!cron_errors(shared.validate(&input(json!("@local"))).await).is_empty());
        assert!(local.validate(&input(json!("@local"))).await.is_ok());
        assert!(!cron_errors(local.validate(&input(json!("@backup"))).await).is_empty());
    })
    .await;
}

#[tokio::test]
async fn provider_boot_fails_on_invalid_alias_configuration() {
    let cases = [
        (
            CronServiceProvider::new().alias("missing_at", WEEKDAYS),
            CronError::InvalidAliasName("missing_at".into()),
        ),
        (
            CronServiceProvider::new().alias("@invalid", "60 * * * *"),
            CronError::InvalidAliasExpression("60 * * * *".into()),
        ),
        (
            CronServiceProvider::new()
                .alias("@backup", WEEKDAYS)
                .alias("@BACKUP", WEEKDAYS),
            CronError::AliasAlreadyRegistered("@BACKUP".into()),
        ),
    ];
    for (provider, expected) in cases {
        let error = application(Some(provider)).boot().await.unwrap_err();
        assert_eq!(error.status().as_u16(), 500);
        assert!(format!("{error:#}").contains(&expected.to_string()), "{error:#}");
    }
}

#[test]
fn shared_registry_supports_concurrent_changes_and_independent_snapshots() {
    let mut aliases = AliasRegistry::new();
    aliases.register("@backup", "0 3 * * *").unwrap();
    let registry = CronRegistry::from_aliases(aliases);
    let snapshot = registry.snapshot();
    let barrier = Barrier::new(4);

    thread::scope(|scope| {
        for worker in 0..4 {
            let registry = registry.clone();
            let barrier = &barrier;
            scope.spawn(move || {
                let alias = format!("@worker_{worker}");
                barrier.wait();
                registry.register(&alias, WEEKDAYS).unwrap();
                assert!(registry.supports("@BACKUP"));
                assert_eq!(registry.get(&alias).as_deref(), Some(WEEKDAYS));
                assert_eq!(registry.aliases().get(&alias).map(String::as_str), Some(WEEKDAYS));
                assert!(registry.is_valid(&alias));
                assert_eq!(registry.parse(&alias).unwrap().expression(), WEEKDAYS);
                assert!(registry.unregister(&alias).unwrap());
                assert!(!registry.unregister(&alias).unwrap());
            });
        }
    });

    assert_eq!(registry.aliases(), *snapshot.aliases());
    assert!(registry.unregister("@backup").unwrap());
    assert!(snapshot.supports("@backup"));
    assert!(!registry.is_valid("@backup"));
    assert!(matches!(
        registry.unregister("@DAILY"),
        Err(CronError::BuiltInAlias(_))
    ));
}

#[test]
fn public_adapter_types_are_send_and_sync() {
    fn assert_send_sync<T: ?Sized + Send + Sync>() {}
    fn assert_expression_ext<T: CronExpressionExt + Send + Sync>() {}

    assert_send_sync::<dyn CronExpressionExt>();
    assert_send_sync::<CronRegistry>();
    assert_send_sync::<CronRule>();
    assert_send_sync::<CronServiceProvider>();
    assert_expression_ext::<CronExpression>();
}
