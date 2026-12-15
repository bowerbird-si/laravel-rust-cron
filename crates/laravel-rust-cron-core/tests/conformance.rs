//! Conformance checks against the committed PHP 8.5 oracle.

use jiff::{Timestamp, ZonedDateTime, tz::TimeZone};
use laravel_rust_cron_core::{
    AliasRegistry, CronError, CronExpression, DEFAULT_MAX_ITERATION_COUNT, FieldPosition, MAX_ALIAS_NAME_LEN,
    MAX_EXPRESSION_LEN, MAX_FIELD_LEN, MAX_ITERATION_COUNT_LIMIT, MAX_LIST_ITEMS, MAX_MULTIPLE_RUN_DATES,
    MultipleRunOptions, RunOptions, jiff, resolve_timezone,
};
use serde::Deserialize;
use serde_json::{Value, json};

const PARSE: &str = include_str!("../../../conformance/fixtures/parse.json");
const SCHEDULE: &str = include_str!("../../../conformance/fixtures/schedule.json");
const DST: &str = include_str!("../../../conformance/fixtures/dst.json");
const ALIASES: &str = include_str!("../../../conformance/fixtures/aliases.json");

#[derive(Deserialize)]
struct Case {
    id: String,
    #[serde(flatten)]
    input: Input,
    out: Value,
}

#[derive(Deserialize)]
#[serde(tag = "fn", rename_all = "snake_case")]
enum Input {
    Parse {
        expression: String,
    },
    IsValid {
        expression: String,
    },
    SetExpression {
        initial: String,
        value: String,
    },
    SetPart {
        initial: String,
        position: usize,
        value: String,
    },
    IsDue {
        expression: String,
        #[serde(flatten)]
        time: ScheduleTime,
    },
    NextRunDate {
        expression: String,
        #[serde(flatten)]
        time: ScheduleTime,
        #[serde(default)]
        nth: usize,
    },
    PreviousRunDate {
        expression: String,
        #[serde(flatten)]
        time: ScheduleTime,
        #[serde(default)]
        nth: usize,
    },
    MultipleRunDates {
        expression: String,
        #[serde(flatten)]
        time: ScheduleTime,
        total: usize,
        #[serde(default)]
        invert: bool,
    },
    AliasSequence {
        steps: Vec<AliasStep>,
    },
}

#[derive(Deserialize)]
struct ScheduleTime {
    current_time: String,
    input_timezone: Option<String>,
    timezone: Option<String>,
    #[serde(default)]
    allow_current: bool,
    max_iterations: Option<usize>,
}

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
enum AliasStep {
    GetAliases,
    Supports { alias: String },
    Register { alias: String, expression: String },
    Unregister { alias: String },
    Parse { expression: String },
}

fn fixtures(source: &str) -> Vec<Case> {
    // Decode one case at a time so malformed input reports the fixture ID as well.
    let value: Value =
        serde_json::from_str(source).unwrap_or_else(|error| panic!("invalid fixture JSON: {error}"));
    value["cases"]
        .as_array()
        .unwrap_or_else(|| panic!("fixture group {} has no cases", value["group"]))
        .iter()
        .map(|case| {
            serde_json::from_value(case.clone()).unwrap_or_else(|error| panic!("{}: {error}", case["id"]))
        })
        .collect()
}

fn error_output(error: CronError) -> Value {
    let class = match error {
        CronError::ImpossibleExpression => "RuntimeException",
        CronError::InvalidAliasName(_)
        | CronError::InvalidAliasExpression(_)
        | CronError::AliasAlreadyRegistered(_)
        | CronError::BuiltInAlias(_) => "LogicException",
        _ => "InvalidArgumentException",
    };
    json!({"ok": false, "error_class": class, "error_message": error.to_string()})
}

fn parse_for_case(expression: &str, id: &str) -> CronExpression {
    CronExpression::parse(expression).unwrap_or_else(|error| panic!("{id}: {error}"))
}

fn date_output(date: &ZonedDateTime) -> Value {
    json!({
        "rfc3339": date.strftime("%Y-%m-%dT%H:%M:%S%:z").to_string(),
        "timestamp": date.timestamp().as_second(),
        "timezone": date.time_zone().iana_name(),
    })
}

impl ScheduleTime {
    fn inputs(&self, expression: &str, id: &str) -> (CronExpression, ZonedDateTime, Option<TimeZone>) {
        let mut cron = parse_for_case(expression, id);
        if let Some(max) = self.max_iterations {
            cron.set_max_iteration_count(max)
                .unwrap_or_else(|error| panic!("{id}: {error}"));
        }
        let zone = |name| resolve_timezone(name).unwrap_or_else(|error| panic!("{id}: {error}"));
        let timestamp: Timestamp = self
            .current_time
            .parse()
            .unwrap_or_else(|error| panic!("{id}: {error}"));
        let current =
            timestamp.to_zoned_datetime(self.input_timezone.as_deref().map(zone).unwrap_or(TimeZone::UTC));
        (cron, current, self.timezone.as_deref().map(zone))
    }
}

fn run_date_output(expression: &str, time: &ScheduleTime, nth: usize, invert: bool, id: &str) -> Value {
    let (cron, current, timezone) = time.inputs(expression, id);
    let mut options = RunOptions::default().nth(nth).allow_current(time.allow_current);
    if let Some(timezone) = timezone {
        options = options.timezone(timezone);
    }
    let result = if invert {
        cron.previous_run_date_with(&current, &options)
    } else {
        cron.next_run_date_with(&current, &options)
    };
    match result {
        Ok(date) => json!({"ok": true, "date": date_output(&date)}),
        Err(error) => error_output(error),
    }
}

impl Case {
    fn check(&self) {
        let id = &self.id;
        let actual = match &self.input {
            Input::Parse { expression } => match CronExpression::parse(expression) {
                Ok(cron) => json!({
                    "ok": true,
                    "expression": cron.expression(),
                    "to_string": cron.to_string(),
                    "parts": cron.parts(),
                    "part_lookup": (0..=5).map(|index| cron.part_at(index)).collect::<Vec<_>>(),
                }),
                Err(error) => error_output(error),
            },
            Input::IsValid { expression } => json!({"valid": CronExpression::is_valid(expression)}),
            Input::SetExpression { initial, value } => {
                let mut cron = parse_for_case(initial, id);
                let result = cron.set_expression(value).map(|_| ());
                self.mutation_output(result, &cron, initial, value)
            }
            Input::SetPart {
                initial,
                position,
                value,
            } => {
                let mut cron = parse_for_case(initial, id);
                let result = cron.set_part_at(*position, value).map(|_| ());
                self.mutation_output(result, &cron, initial, value)
            }
            Input::IsDue { expression, time } => {
                let (cron, current, timezone) = time.inputs(expression, id);
                let due = match timezone {
                    Some(zone) => cron.is_due_in(&current, &zone),
                    None => cron.is_due(&current),
                };
                json!({"due": due})
            }
            Input::NextRunDate {
                expression,
                time,
                nth,
            } => run_date_output(expression, time, *nth, false, id),
            Input::PreviousRunDate {
                expression,
                time,
                nth,
            } => run_date_output(expression, time, *nth, true, id),
            Input::MultipleRunDates {
                expression,
                time,
                total,
                invert,
            } => {
                let (cron, current, timezone) = time.inputs(expression, id);
                let mut options = MultipleRunOptions::default()
                    .allow_current(time.allow_current)
                    .invert(*invert);
                if let Some(timezone) = timezone {
                    options = options.timezone(timezone);
                }
                let dates = cron
                    .multiple_run_dates(*total, &current, &options)
                    .unwrap_or_else(|error| panic!("{id}: {error}"));
                json!({"dates": dates.iter().map(date_output).collect::<Vec<_>>()})
            }
            Input::AliasSequence { steps } => {
                let mut registry = AliasRegistry::new();
                json!({"steps": steps.iter().map(|step| step.output(&mut registry)).collect::<Vec<_>>()})
            }
        };
        if id == "next-dom-lw-february-2026-php-oracle" {
            assert_eq!(
                self.out,
                json!({"ok": true, "date": {
                    "rfc3339": "2026-02-02T10:00:00+00:00", "timestamp": 1770026400, "timezone": "UTC"
                }}),
                "{id}: recorded PHP result"
            );
            assert_eq!(
                actual,
                json!({"ok": true, "date": {
                    "rfc3339": "2026-02-27T10:00:00+00:00", "timestamp": 1772186400, "timezone": "UTC"
                }}),
                "{id}: Rust last weekday"
            );
        } else {
            assert_eq!(actual, self.out, "{id}");
        }
    }

    fn mutation_output(
        &self,
        result: Result<(), CronError>,
        cron: &CronExpression,
        initial: &str,
        value: &str,
    ) -> Value {
        match result {
            Ok(()) => json!({"ok": true, "expression": cron.expression(), "parts": cron.parts()}),
            Err(error) => {
                let mut output = error_output(error);
                assert_eq!(
                    cron.expression(),
                    initial,
                    "{}: failed mutation must be atomic",
                    self.id
                );
                if self.id == "set-expression-invalid-keeps-previous" {
                    // The fixture records PHP storing the invalid expression before validation.
                    assert_eq!(
                        self.out["expression_after"], value,
                        "{}: recorded PHP mutation",
                        self.id
                    );
                    output["expression_after"] = json!(value);
                } else {
                    output["expression_after"] = json!(cron.expression());
                }
                output
            }
        }
    }
}

impl AliasStep {
    fn output(&self, registry: &mut AliasRegistry) -> Value {
        let (op, mut output) = match self {
            Self::GetAliases => ("get_aliases", json!({"aliases": registry.aliases()})),
            Self::Supports { alias } => ("supports", json!({"supported": registry.supports(alias)})),
            Self::Register { alias, expression } => (
                "register",
                match registry.register(alias, expression) {
                    Ok(()) => json!({"ok": true}),
                    Err(error) => error_output(error),
                },
            ),
            Self::Unregister { alias } => (
                "unregister",
                match registry.unregister(alias) {
                    Ok(removed) => json!({"ok": true, "removed": removed}),
                    Err(error) => error_output(error),
                },
            ),
            Self::Parse { expression } => (
                "parse",
                match registry.parse(expression) {
                    Ok(cron) => json!({"ok": true, "expression": cron.expression()}),
                    Err(error) => error_output(error),
                },
            ),
        };
        output["op"] = json!(op);
        output
    }
}

#[test]
fn parsing_and_formatting_match_php() {
    for case in fixtures(PARSE) {
        match case.input {
            Input::Parse { .. } | Input::IsValid { .. } => case.check(),
            Input::SetExpression { .. } | Input::SetPart { .. } => {}
            _ => panic!("{}: unexpected parse operation", case.id),
        }
    }
}

#[test]
fn mutation_matches_php_with_atomic_failure() {
    for case in fixtures(PARSE) {
        if matches!(case.input, Input::SetExpression { .. } | Input::SetPart { .. }) {
            case.check();
        }
    }
}

#[test]
fn due_minute_matches_php() {
    for case in fixtures(SCHEDULE) {
        if matches!(case.input, Input::IsDue { .. }) {
            case.check();
        }
    }
}

#[test]
fn next_and_previous_dates_match_php() {
    for case in fixtures(SCHEDULE) {
        match case.input {
            Input::NextRunDate { .. } | Input::PreviousRunDate { .. } => case.check(),
            Input::IsDue { .. } | Input::MultipleRunDates { .. } => {}
            _ => panic!("{}: unexpected schedule operation", case.id),
        }
    }
}

#[test]
fn multiple_run_dates_match_php() {
    for case in fixtures(SCHEDULE) {
        if matches!(case.input, Input::MultipleRunDates { .. }) {
            case.check();
        }
    }
}

#[test]
fn timezone_and_dst_match_php() {
    for case in fixtures(DST) {
        case.check();
    }
}

#[test]
fn aliases_match_php() {
    for case in fixtures(ALIASES) {
        case.check();
    }
}

#[test]
fn complete_fixture_inventory() {
    assert_eq!(
        [PARSE, SCHEDULE, DST, ALIASES]
            .into_iter()
            .map(|source| fixtures(source).len())
            .sum::<usize>(),
        183
    );
}

fn utc(value: &str) -> ZonedDateTime {
    value
        .parse::<Timestamp>()
        .unwrap_or_else(|error| panic!("invalid test timestamp {value}: {error}"))
        .to_zoned_datetime(TimeZone::UTC)
}

#[test]
fn parsing_limits_include_the_boundary() {
    let example = "* * * * *";
    let at_limit = format!("{example}{}", " ".repeat(MAX_EXPRESSION_LEN - example.len()));
    assert!(CronExpression::is_valid(&at_limit));
    assert_eq!(
        CronExpression::parse(&(at_limit + " ")),
        Err(CronError::ExpressionTooLong)
    );

    let minute = "0".repeat(MAX_FIELD_LEN);
    let mut cron = CronExpression::parse(&format!("{minute} * * * *")).unwrap();
    assert_eq!(
        cron.set_part(FieldPosition::Minute, &(minute + "0")).unwrap_err(),
        CronError::FieldTooLong(FieldPosition::Minute)
    );

    let list = vec!["0"; MAX_LIST_ITEMS].join(",");
    assert!(cron.set_part(FieldPosition::Minute, &list).is_ok());
    // The list cap takes precedence when a short list also exceeds 256 bytes.
    assert_eq!(
        cron.set_part(FieldPosition::Minute, &(list + ",0")).unwrap_err(),
        CronError::TooManyListItems(FieldPosition::Minute)
    );
}

#[test]
fn alias_limits_include_the_boundary() {
    let alias = format!("@{}", "a".repeat(MAX_ALIAS_NAME_LEN - 1));
    let mut registry = AliasRegistry::default();
    assert!(registry.register(&alias, "* * * * *").is_ok());
    assert!(registry.parse(&alias).is_ok());
    assert!(matches!(
        registry.register(&(alias + "a"), "* * * * *"),
        Err(CronError::InvalidAliasName(_))
    ));
}

#[test]
fn iteration_and_total_limits_include_the_boundary() {
    let current = utc("2026-01-01T00:00:00Z");
    let mut cron = CronExpression::parse("* * * * *").unwrap();
    assert_eq!(cron.max_iteration_count(), DEFAULT_MAX_ITERATION_COUNT);
    assert!(cron.set_max_iteration_count(MAX_ITERATION_COUNT_LIMIT).is_ok());
    let over = MAX_ITERATION_COUNT_LIMIT + 1;
    assert_eq!(
        cron.set_max_iteration_count(over).unwrap_err(),
        CronError::InvalidMaxIterationCount(over)
    );
    assert_eq!(cron.max_iteration_count(), MAX_ITERATION_COUNT_LIMIT);
    let options = MultipleRunOptions::default();
    assert_eq!(cron.multiple_run_dates(0, &current, &options).unwrap().len(), 0);
    assert_eq!(
        cron.multiple_run_dates(MAX_MULTIPLE_RUN_DATES, &current, &options)
            .unwrap()
            .len(),
        MAX_MULTIPLE_RUN_DATES
    );
    let over = MAX_MULTIPLE_RUN_DATES + 1;
    assert_eq!(
        cron.multiple_run_dates(over, &current, &options),
        Err(CronError::InvalidMultipleRunCount(over))
    );

    let disabled = cron.with_max_iteration_count(0).unwrap();
    assert!(!disabled.is_due(&current));
    assert_eq!(
        disabled.next_run_date(&current),
        Err(CronError::ImpossibleExpression)
    );
    assert!(
        disabled
            .multiple_run_dates(2, &current, &options)
            .unwrap()
            .is_empty()
    );
}

#[test]
fn question_mark_mutation_is_atomic() {
    let mut cron = CronExpression::parse("0 9 ? * MON").unwrap();
    for position in [
        FieldPosition::Minute,
        FieldPosition::Hour,
        FieldPosition::Month,
        FieldPosition::DayOfWeek,
    ] {
        assert!(cron.set_part(position, "?").is_err(), "{position:?}");
        assert_eq!(cron.expression(), "0 9 ? * MON", "{position:?}");
    }
    assert!(cron.set_expression("0 9 ? * ?").is_err());
    assert_eq!(cron.expression(), "0 9 ? * MON");
    assert!(cron.set_expression("0 9 * * ?").is_ok());
}

#[test]
fn last_weekday_across_month_lengths() {
    let cron = CronExpression::parse("0 10 LW * *").unwrap();
    for (month, day) in [
        ("2025-02", 28),
        ("2015-02", 27),
        ("2021-02", 26),
        ("2024-02", 29),
        ("2020-02", 28),
        ("2004-02", 27),
        ("2026-06", 30),
        ("2024-11", 29),
        ("2024-06", 28),
        ("2025-07", 31),
        ("2025-05", 30),
        ("2025-08", 29),
    ] {
        let current = utc(&format!("{month}-01T00:00:00Z"));
        let expected = utc(&format!("{month}-{day:02}T10:00:00Z"));
        assert_eq!(cron.next_run_date(&current).unwrap(), expected, "{month}");
    }
}

#[test]
fn union_skips_an_overlapping_date_only_once() {
    let cron = CronExpression::parse("0 0 1 * 4").unwrap();
    let options = RunOptions::default().nth(1);
    assert_eq!(
        cron.next_run_date_with(&utc("2025-12-31T00:00:00Z"), &options)
            .unwrap(),
        utc("2026-01-08T00:00:00Z")
    );
    assert_eq!(
        cron.previous_run_date_with(&utc("2026-01-02T00:00:00Z"), &options)
            .unwrap(),
        utc("2025-12-25T00:00:00Z")
    );
}

#[test]
fn timezone_names_support_offsets_and_reject_invalid_names() {
    let current = utc("2026-01-01T03:15:00Z");
    let cron = CronExpression::parse("0 9 * * *").unwrap();
    assert!(cron.is_due_in_tz(&current, "+05:45").unwrap());
    assert!(matches!(
        cron.is_due_in_tz(&current, "Mars/Olympus"),
        Err(CronError::InvalidTimezone(_))
    ));
}

#[test]
fn rejects_non_digit_numbers_and_signed_steps() {
    for invalid in [
        "*/-5 * * * *",
        "*/+5 * * * *",
        "1e1 * * * *",
        "+5 * * * *",
        "NaN * * * *",
        "inf * * * *",
    ] {
        assert!(
            !CronExpression::is_valid(invalid),
            "expected {invalid:?} to be rejected"
        );
    }
}

#[test]
fn alias_can_reference_another_alias_and_resolves_canonically() {
    let mut registry = AliasRegistry::new();
    registry.register("@nightly", "@daily").unwrap();
    assert_eq!(registry.get("@nightly"), Some("0 0 * * *"));
    assert_eq!(registry.parse("@nightly").unwrap().expression(), "0 0 * * *");
    registry.register("@chained", "@nightly").unwrap();
    assert_eq!(registry.parse("@chained").unwrap().expression(), "0 0 * * *");
}

#[test]
fn oversized_timezone_name_is_truncated_in_error() {
    let huge = "A".repeat(4096);
    let err = resolve_timezone(&huge).unwrap_err();
    match err {
        CronError::InvalidTimezone(name) => assert!(name.len() <= 128),
        other => panic!("expected InvalidTimezone, got {other:?}"),
    }
}

#[test]
fn dom_and_dow_union_orders_and_deduplicates_dst_fall_back_fold() {
    // 2020-10-25 is Sunday (0) in Europe/London when 01:00 occurs twice (+01:00 then +00:00).
    let tz = resolve_timezone("Europe/London").unwrap();
    let cron = CronExpression::parse("0 1 25 10 0").unwrap();
    let before = "2020-10-25T00:00:00+01:00"
        .parse::<Timestamp>()
        .unwrap()
        .to_zoned_datetime(tz.clone());
    let first = cron
        .next_run_date_with(&before, &RunOptions::default().nth(0))
        .unwrap();
    let second = cron
        .next_run_date_with(&before, &RunOptions::default().nth(1))
        .unwrap();
    assert_eq!(first.offset().seconds(), 3600);
    assert_eq!(second.offset().seconds(), 0);
    assert!(cron.is_due(&first));
    assert!(cron.is_due(&second));
}

#[test]
fn midnight_dst_spring_forward_advances_across_month_boundary() {
    // America/Asuncion jumps 2023-10-01 00:00-04:00 -> 01:00-03:00 on a month boundary.
    let tz = resolve_timezone("America/Asuncion").unwrap();
    let start = "2023-10-01T02:00:00Z"
        .parse::<Timestamp>()
        .unwrap()
        .to_zoned_datetime(tz.clone());

    let at_01 = CronExpression::parse("0 1 * * *").unwrap();
    let next_01 = at_01.next_run_date(&start).unwrap();
    assert_eq!(
        next_01.timestamp(),
        "2023-10-01T04:00:00Z".parse::<Timestamp>().unwrap()
    );
    assert_eq!(next_01.to_string(), "2023-10-01T01:00:00-03:00[America/Asuncion]");
    assert!(at_01.is_due(&next_01));

    let batch_01 = at_01
        .multiple_run_dates(3, &start, &MultipleRunOptions::default())
        .unwrap();
    assert_eq!(
        batch_01.iter().map(ToString::to_string).collect::<Vec<_>>(),
        vec![
            "2023-10-01T01:00:00-03:00[America/Asuncion]",
            "2023-10-02T01:00:00-03:00[America/Asuncion]",
            "2023-10-03T01:00:00-03:00[America/Asuncion]",
        ]
    );

    let at_midnight = CronExpression::parse("0 0 * * *").unwrap();
    let next_midnight = at_midnight.next_run_date(&start).unwrap();
    assert_eq!(
        next_midnight.to_string(),
        "2023-10-01T01:00:00-03:00[America/Asuncion]"
    );
    assert!(at_midnight.is_due(&next_midnight));

    let batch_midnight = at_midnight
        .multiple_run_dates(3, &start, &MultipleRunOptions::default())
        .unwrap();
    assert_eq!(
        batch_midnight.iter().map(ToString::to_string).collect::<Vec<_>>(),
        vec![
            "2023-10-01T01:00:00-03:00[America/Asuncion]",
            "2023-10-02T00:00:00-03:00[America/Asuncion]",
            "2023-10-03T00:00:00-03:00[America/Asuncion]",
        ]
    );
}

#[test]
fn last_weekday_occurrence_boundary_six_days_before_month_end() {
    // January 2026 has 31 days; Sunday Jan 25 has 31 - 25 = 6 remaining days (< 7).
    let cron = CronExpression::parse("0 0 * * 0L").unwrap();
    assert!(cron.is_due(&utc("2026-01-25T00:00:00Z")));
    assert!(!cron.is_due(&utc("2026-01-18T00:00:00Z")));
    assert_eq!(
        cron.next_run_date(&utc("2026-01-01T00:00:00Z")).unwrap(),
        utc("2026-01-25T00:00:00Z")
    );
}

#[test]
fn lowercase_literals_evaluate_identically_to_uppercase() {
    let cron = CronExpression::parse("0 1 15 jul mon,Wed,FRi").unwrap();
    assert_eq!(
        cron.next_run_date(&utc("2019-11-14T00:00:00Z")).unwrap(),
        utc("2020-07-01T01:00:00Z")
    );
}

#[test]
fn documented_edge_case_differences_from_php() {
    // Budget applies consistently even when '?' is used in day-of-month.
    let mut cron = CronExpression::parse("0 0 ? * MON").unwrap();
    cron.set_max_iteration_count(1).unwrap();
    assert_eq!(
        cron.next_run_date(&utc("2026-02-02T00:00:00Z")),
        Err(CronError::ImpossibleExpression)
    );

    // '?' is rejected inside a comma list.
    assert!(!CronExpression::is_valid("0 0 * * 1,?"));

    // Stepped 6-0/2 resolves 0 -> 7 and evaluates cleanly to Saturday instead of throwing.
    let sat = CronExpression::parse("0 0 * * 6-0/2").unwrap();
    assert_eq!(
        sat.next_run_date(&utc("2026-02-01T00:00:00Z")).unwrap(),
        utc("2026-02-07T00:00:00Z")
    );

    // 31W in February 2019 (rolled-over 2019-03-03 is Sunday) skips the month instead of throwing.
    let nearest = CronExpression::parse("0 0 31W * *").unwrap();
    assert_eq!(
        nearest.next_run_date(&utc("2019-02-01T00:00:00Z")).unwrap(),
        utc("2019-03-29T00:00:00Z")
    );
}

#[test]
fn public_types_are_send_and_sync() {
    fn check<T: Send + Sync>() {}
    check::<AliasRegistry>();
    check::<CronError>();
    check::<CronExpression>();
    check::<FieldPosition>();
    check::<MultipleRunOptions>();
    check::<RunOptions>();
    check::<jiff::ZonedDateTime>();
    check::<jiff::tz::TimeZone>();
}
