use serde_json::{Value, json};

use super::{Resolved, Source, locked, resolve_raw, setting_at, value_at};
use crate::config::spec::SettingId;

fn of(raw: &Value, id: SettingId) -> Resolved {
    resolve_raw(raw)
        .into_iter()
        .find(|resolved| resolved.id == id)
        .unwrap()
}

#[test]
fn every_setting_comes_back_in_order() {
    let ids: Vec<SettingId> = resolve_raw(&json!({})).iter().map(|r| r.id).collect();

    assert_eq!(ids, SettingId::ALL);
}

#[test]
fn a_set_value_beats_the_built_in_and_a_bad_one_falls_back_alone() {
    let raw = json!({ "app": { "appearance": { "theme": "dark", "terminalFontSize": 99 } } });

    assert_eq!(
        of(&raw, SettingId::Theme),
        Resolved {
            id: SettingId::Theme,
            value: json!("dark"),
            source: Source::Config,
            locked: false,
        }
    );
    assert_eq!(
        of(&raw, SettingId::TerminalFontSize),
        Resolved {
            id: SettingId::TerminalFontSize,
            value: json!(12),
            source: Source::BuiltIn,
            locked: false,
        }
    );
}

#[test]
fn the_legacy_theme_comes_under_the_app_theme() {
    let legacy = json!({ "ui": { "theme": "light" } });
    let both = json!({ "ui": { "theme": "light" }, "app": { "appearance": { "theme": "dark" } } });
    let bad = json!({ "ui": { "theme": "light" }, "app": { "appearance": { "theme": "blue" } } });

    assert_eq!(
        (
            of(&legacy, SettingId::Theme).value,
            of(&legacy, SettingId::Theme).source
        ),
        (json!("light"), Source::LegacyUi)
    );
    assert_eq!(of(&both, SettingId::Theme).source, Source::Config);
    assert_eq!(of(&bad, SettingId::Theme).source, Source::LegacyUi);
    assert_eq!(
        of(&legacy, SettingId::MarkdownStyle).source,
        Source::BuiltIn,
        "ui.theme is the theme's only"
    );
}

#[test]
fn a_lock_takes_the_managed_value_then_the_users_then_the_built_in() {
    let raw = json!({
        "app": { "general": { "language": "ru", "sendShortcut": "mod+enter" } },
        "managed": {
            "locked": { "general": { "language": true, "sendShortcut": true, "toolCallCollapse": true } },
            "values": { "general": { "language": "en" } }
        }
    });

    let language = of(&raw, SettingId::Language);
    let shortcut = of(&raw, SettingId::SendShortcut);
    let collapse = of(&raw, SettingId::ToolCallCollapse);

    assert_eq!(
        (language.value, language.source, language.locked),
        (json!("en"), Source::Managed, true)
    );
    assert_eq!(
        (shortcut.value, shortcut.source, shortcut.locked),
        (json!("mod+enter"), Source::Managed, true)
    );
    assert_eq!(
        (collapse.value, collapse.source, collapse.locked),
        (json!("collapsed"), Source::BuiltIn, true)
    );
    assert!(!of(&raw, SettingId::Theme).locked);
}

#[test]
fn a_lock_on_a_group_locks_every_key_in_it_and_nothing_outside_app() {
    let raw = json!({ "managed": { "locked": { "git": true, "environment": true } } });

    assert!(locked(&raw, SettingId::BranchPrefixSource));
    assert!(locked(&raw, SettingId::CoAuthorEnsemblr));
    assert!(!locked(&raw, SettingId::Theme));
    assert!(!locked(&raw, SettingId::Environment));
    assert!(!locked(
        &json!({ "managed": { "locked": { "git": false } } }),
        SettingId::BranchPrefixSource
    ));
}

#[test]
fn another_schema_version_sets_nothing_not_even_a_lock() {
    let raw = json!({
        "schemaVersion": 2,
        "app": { "appearance": { "theme": "dark" } },
        "managed": { "locked": { "appearance": { "theme": true } } }
    });

    let theme = of(&raw, SettingId::Theme);

    assert_eq!((theme.source, theme.locked), (Source::BuiltIn, false));
}

#[test]
fn the_keys_outside_app_resolve_from_their_own_places() {
    let raw = json!({
        "environment": { "FOO": "bar" },
        "security": { "permissionMode": "read-only" },
        "repositoryDefaults": { "codexExecutablePath": "/opt/codex" }
    });

    assert_eq!(
        of(&raw, SettingId::Environment).value,
        json!({ "FOO": "bar" })
    );
    assert_eq!(
        of(&raw, SettingId::PermissionMode).value,
        json!("read-only")
    );
    assert_eq!(
        of(&raw, SettingId::CodexExecutablePath).value,
        json!("/opt/codex")
    );
    assert_eq!(
        of(&raw, SettingId::PiExecutablePath).source,
        Source::BuiltIn
    );
}

#[test]
fn a_diagnostics_path_names_its_setting() {
    let cases = [
        ("$.app.general.language", Some(SettingId::Language)),
        ("$.environment.BAD-NAME", Some(SettingId::Environment)),
        ("$.environment[\"A B\"]", Some(SettingId::Environment)),
        (
            "$.app.models.roleAssignments[0].runtime",
            Some(SettingId::RoleAssignments),
        ),
        (
            "$.managed.values.general.language",
            Some(SettingId::Language),
        ),
        (
            "$.managed.locked.git.branchPrefixSource",
            Some(SettingId::BranchPrefixSource),
        ),
        ("$.app.models.hiddenModelsX", None),
        ("$.repositoryRules[0]", None),
        ("$", None),
    ];
    for (path, id) in cases {
        assert_eq!(setting_at(path), id, "{path}");
    }
}

#[test]
fn a_diagnostics_path_finds_its_value() {
    let raw = json!({
        "app": { "appearance": { "theme": "blue" } },
        "environment": { "A B": "x" },
        "repositoryRules": [ { "match": { "path": "" } } ]
    });

    assert_eq!(
        value_at(&raw, "$.app.appearance.theme"),
        Some(&json!("blue"))
    );
    assert_eq!(value_at(&raw, "$.environment[\"A B\"]"), Some(&json!("x")));
    assert_eq!(
        value_at(&raw, "$.repositoryRules[0].match.path"),
        Some(&json!(""))
    );
    assert_eq!(value_at(&raw, "$"), Some(&raw));
    assert_eq!(value_at(&raw, "$.nothing.here"), None);
}

#[test]
fn starred_models_round_trip_through_a_patch() {
    let starred = json!(["claude-opus-5-5", "gpt-6"]);
    let raw = super::super::patch::apply(
        &json!({ "app": { "models": { "hiddenModels": ["x"] } } }),
        &[super::super::patch::ConfigChange {
            id: SettingId::StarredModels,
            value: Some(starred.clone()),
        }],
        &|_| false,
    )
    .unwrap();

    assert_eq!(raw["app"]["models"]["hiddenModels"], json!(["x"]));
    let resolved = of(&raw, SettingId::StarredModels);
    assert_eq!(resolved.value, starred);
    assert_eq!(resolved.source, Source::Config);
}

#[test]
fn a_file_from_before_starred_models_reads_as_none_starred() {
    let raw = json!({ "app": { "models": { "defaultModel": "opus", "hiddenModels": [] } } });

    assert_eq!(of(&raw, SettingId::StarredModels).value, json!([]));
}
