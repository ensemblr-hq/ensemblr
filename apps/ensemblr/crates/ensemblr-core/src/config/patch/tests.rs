use serde_json::{Number, Value, json};

use super::{ConfigChange, PatchRefusal, apply, check, validate};
use crate::config::spec::{Kind, SPECS, SettingId};
use crate::diagnostics::{DiagnosticCode, Format, ValueKind};

fn wrong(expected: ValueKind) -> DiagnosticCode {
    DiagnosticCode::WrongType { expected }
}

fn change(id: SettingId, value: Value) -> ConfigChange {
    ConfigChange {
        id,
        value: Some(value),
    }
}

const NOTHING_LOCKED: &dyn Fn(SettingId) -> bool = &|_| false;

#[test]
fn every_default_is_a_value_its_setting_takes() {
    for spec in SPECS {
        let default = (spec.default)();
        // An executable's default is no key at all: `PATH`'s.
        if spec.kind == Kind::Executable {
            assert_eq!(default, Value::Null, "{:?}", spec.id);
            continue;
        }
        assert_eq!(validate(spec.id, &default), Ok(()), "{:?}", spec.id);
    }
}

#[test]
fn each_kind_says_what_is_wrong() {
    let cases = [
        (
            SettingId::CodeLigatures,
            json!("yes"),
            wrong(ValueKind::Boolean),
        ),
        (SettingId::Theme, json!(3), wrong(ValueKind::String)),
        (
            SettingId::Theme,
            json!("blue"),
            DiagnosticCode::InvalidValue,
        ),
        (
            SettingId::TerminalFontSize,
            json!(30),
            DiagnosticCode::OutOfRange {
                min: Number::from(8),
                max: Number::from(24),
            },
        ),
        (
            SettingId::TerminalFontSize,
            json!(12.5),
            DiagnosticCode::InvalidValue,
        ),
        (
            SettingId::TerminalFontSize,
            json!("12"),
            wrong(ValueKind::Number),
        ),
        (
            SettingId::ConciergeAutoClearAtPercent,
            json!(1.5),
            DiagnosticCode::OutOfRange {
                min: Number::from_f64(0.0).unwrap(),
                max: Number::from_f64(1.0).unwrap(),
            },
        ),
        (
            SettingId::OnboardingCompletedAt,
            json!("yesterday"),
            DiagnosticCode::BadFormat {
                format: Format::DateTime,
            },
        ),
        (
            SettingId::HiddenModels,
            json!(["a", 1]),
            wrong(ValueKind::String),
        ),
        (SettingId::HiddenModels, json!("a"), wrong(ValueKind::Array)),
        (
            SettingId::Environment,
            json!({ "BAD-NAME": "1" }),
            DiagnosticCode::BadFormat {
                format: Format::EnvName,
            },
        ),
        (
            SettingId::Environment,
            json!({ "OK": 1 }),
            wrong(ValueKind::String),
        ),
        (
            SettingId::ClaudeReadOnlyTools,
            json!(["Read"]),
            DiagnosticCode::ToolNotMcp,
        ),
        (
            SettingId::ClaudeExecutablePath,
            json!(" "),
            DiagnosticCode::EmptyValue,
        ),
        (
            SettingId::ClaudeExecutablePath,
            Value::Null,
            wrong(ValueKind::String),
        ),
    ];
    for (id, value, code) in cases {
        assert_eq!(validate(id, &value), Err(code), "{id:?} {value}");
    }
}

#[test]
fn good_values_of_each_kind_pass() {
    let cases = [
        (
            SettingId::OnboardingCompletedAt,
            json!("2026-10-24T14:02:00Z"),
        ),
        (
            SettingId::OnboardingCompletedAt,
            json!("2026-10-24T14:02:00.123+03:00"),
        ),
        (SettingId::OnboardingCompletedAt, Value::Null),
        (SettingId::DefaultModel, json!("opus")),
        (SettingId::DefaultModel, Value::Null),
        (
            SettingId::ClaudeReadOnlyTools,
            json!(["mcp__linear__list_issues"]),
        ),
        // The one non-MCP name the gate trusts (ADR 0170).
        (SettingId::ClaudeReadOnlyTools, json!(["Skill"])),
        (SettingId::PiReadOnlyTools, json!(["read", "grep"])),
        (SettingId::MuseReadOnlyTools, json!(["Skill"])),
        (SettingId::MuseContributorMode, json!("off")),
        (
            SettingId::RoleAssignments,
            json!([{ "modelId": "muse/ember", "roles": ["grunt"], "runtime": "muse" }]),
        ),
        (SettingId::ConciergeAutoClearAtPercent, json!(0.5)),
        (
            SettingId::RoleAssignments,
            json!([{ "modelId": "gpt-5", "roles": ["coder", "grunt"], "runtime": "codex" }]),
        ),
    ];
    for (id, value) in cases {
        assert_eq!(validate(id, &value), Ok(()), "{id:?} {value}");
    }
}

#[test]
fn a_role_assignment_needs_every_key_and_known_values() {
    let cases = [
        (
            json!([{ "roles": [], "runtime": "pi" }]),
            DiagnosticCode::MissingRequired {
                key: "modelId".to_owned(),
            },
        ),
        (
            json!([{ "modelId": "", "roles": [], "runtime": "pi" }]),
            DiagnosticCode::EmptyValue,
        ),
        (
            json!([{ "modelId": "m", "roles": ["boss"], "runtime": "pi" }]),
            DiagnosticCode::InvalidValue,
        ),
        (
            json!([{ "modelId": "m", "roles": [], "runtime": "gemini" }]),
            DiagnosticCode::InvalidValue,
        ),
        (
            json!([{ "modelId": "m", "roles": [], "runtime": "pi", "x": 1 }]),
            DiagnosticCode::UnknownKey,
        ),
    ];
    for (value, code) in cases {
        assert_eq!(
            validate(SettingId::RoleAssignments, &value),
            Err(code),
            "{value}"
        );
    }
}

#[test]
fn a_patch_sets_removes_and_keeps_the_rest() {
    let raw = json!({
        "$schema": "https://www.ensemblr.dev/schemas/config.schema.json",
        "unknown": { "kept": true },
        "app": { "general": { "language": "ru", "sendShortcut": "enter" } }
    });
    let changes = [
        change(SettingId::Theme, json!("dark")),
        ConfigChange {
            id: SettingId::SendShortcut,
            value: None,
        },
        change(SettingId::ClaudeExecutablePath, json!("/opt/claude")),
    ];

    let next = apply(&raw, &changes, NOTHING_LOCKED).unwrap();

    assert_eq!(
        next,
        json!({
            "$schema": "https://www.ensemblr.dev/schemas/config.schema.json",
            "unknown": { "kept": true },
            "app": {
                "general": { "language": "ru" },
                "appearance": { "theme": "dark" }
            },
            "repositoryDefaults": { "claudeExecutablePath": "/opt/claude" }
        })
    );
}

#[test]
fn a_patch_replaces_what_isnt_an_object_on_its_way() {
    let next = apply(
        &json!({ "app": 3 }),
        &[change(SettingId::Theme, json!("light"))],
        NOTHING_LOCKED,
    )
    .unwrap();

    assert_eq!(
        next,
        json!({ "app": { "appearance": { "theme": "light" } } })
    );
}

#[test]
fn a_patch_to_a_schema_version_the_reader_ignores_is_refused() {
    let refused = apply(
        &json!({ "schemaVersion": 2 }),
        &[change(SettingId::Theme, json!("light"))],
        NOTHING_LOCKED,
    );

    assert_eq!(
        refused,
        Err(PatchRefusal::Invalid(
            SettingId::Theme,
            DiagnosticCode::UnsupportedSchemaVersion { found: json!(2) },
        ))
    );
    let accepted = apply(
        &json!({ "schemaVersion": 1 }),
        &[change(SettingId::Theme, json!("light"))],
        NOTHING_LOCKED,
    );
    assert!(accepted.is_ok());
}

#[test]
fn one_refused_change_refuses_the_patch() {
    let raw = json!({});
    let locked = |id| id == SettingId::Language;

    assert_eq!(
        apply(
            &raw,
            &[
                change(SettingId::Theme, json!("dark")),
                change(SettingId::Language, json!("en")),
            ],
            &locked,
        ),
        Err(PatchRefusal::Locked(SettingId::Language))
    );
    assert_eq!(
        apply(
            &raw,
            &[ConfigChange {
                id: SettingId::Language,
                value: None,
            }],
            &locked,
        ),
        Err(PatchRefusal::Locked(SettingId::Language))
    );
    assert_eq!(
        apply(
            &raw,
            &[change(SettingId::Theme, json!("blue"))],
            NOTHING_LOCKED
        ),
        Err(PatchRefusal::Invalid(
            SettingId::Theme,
            DiagnosticCode::InvalidValue
        ))
    );
}

#[test]
fn a_uri_needs_a_scheme_and_no_spaces() {
    assert_eq!(check(Kind::Uri, &json!("http://localhost:8080/v1")), Ok(()));
    for bad in ["example.com/v1", "https://a b", ":x"] {
        assert_eq!(
            check(Kind::Uri, &json!(bad)),
            Err(DiagnosticCode::BadFormat {
                format: Format::Uri
            }),
            "{bad}"
        );
    }
}
