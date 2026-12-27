use std::path::Path;

use serde_json::json;

use super::{AppGit, BranchPrefixSource, RepoLayer, RepoRule, RuleMatch, Unparseable, parse};
use crate::{Diagnostic, DiagnosticCode, Severity, ValueKind};

fn warning(path: &str, code: DiagnosticCode) -> Diagnostic {
    Diagnostic {
        severity: Severity::Warning,
        path: path.to_owned(),
        code,
    }
}

#[test]
fn an_empty_object_is_every_default() {
    let loaded = parse("{}").unwrap();

    assert_eq!(loaded.config, super::UserConfig::default());
    assert_eq!(loaded.diagnostics, []);
}

#[test]
fn the_modelled_fields_are_read() {
    let loaded = parse(
        r#"{
            "$schema": "https://www.ensemblr.dev/schemas/config.schema.json",
            "schemaVersion": 1,
            "app": { "git": {
                "branchPrefixSource": "custom",
                "branchPrefixCustom": "feat/",
                "renameWorkspaceOnBranch": false,
                "deleteLocalBranchOnArchive": true
            } },
            "repositoryDefaults": {
                "branchFrom": "develop", "remoteOrigin": null,
                "filesToCopy": [".env", ".npmrc"],
                "scripts": { "setup": "bun ci", "archive": null }
            },
            "repositoryRules": [
                { "match": { "path": "api" }, "settings": { "branchPrefix": "api/" } },
                { "settings": { "deleteLocalBranchOnArchive": true } }
            ]
        }"#,
    )
    .unwrap();

    assert_eq!(loaded.diagnostics, []);
    assert_eq!(
        loaded.config.git,
        AppGit {
            branch_prefix_source: BranchPrefixSource::Custom,
            branch_prefix_custom: "feat/".to_owned(),
            rename_workspace_on_branch: false,
            delete_local_branch_on_archive: true,
            ..AppGit::default()
        }
    );
    assert_eq!(
        loaded.config.repository_defaults,
        RepoLayer {
            branch_from: Some("develop".to_owned()),
            files_to_copy: Some(vec![".env".to_owned(), ".npmrc".to_owned()]),
            setup: Some("bun ci".to_owned()),
            ..RepoLayer::default()
        }
    );
    assert_eq!(
        loaded.config.repository_rules,
        [
            RepoRule {
                matches: RuleMatch::Path("api".to_owned()),
                settings: RepoLayer {
                    branch_prefix: Some("api/".to_owned()),
                    ..RepoLayer::default()
                },
            },
            RepoRule {
                matches: RuleMatch::All,
                settings: RepoLayer {
                    delete_local_branch_on_archive: Some(true),
                    ..RepoLayer::default()
                },
            },
        ]
    );
}

#[test]
fn phase_10s_switches_and_review_model_are_read() {
    let loaded = parse(
        r#"{
            "app": {
                "git": {
                    "archiveAfterMerge": true, "updateBaseAfterMerge": false,
                    "setUpstreamOnPush": false, "coAuthorEnsemblr": false
                },
                "models": { "reviewModel": "claude-opus-4-1", "reviewThinkingLevel": "high" }
            },
            "repositoryDefaults": {
                "archiveAfterMerge": false, "updateBaseAfterMerge": true,
                "setUpstreamOnPush": true
            }
        }"#,
    )
    .unwrap();

    assert_eq!(loaded.diagnostics, []);
    let git = &loaded.config.git;
    assert!(git.archive_after_merge);
    assert!(!git.update_base_after_merge);
    assert!(!git.set_upstream_on_push);
    assert!(!git.co_author_ensemblr);
    assert_eq!(
        loaded.config.review_model.as_deref(),
        Some("claude-opus-4-1")
    );
    assert_eq!(
        loaded.config.review_thinking,
        Some(ensemblr_base::ThinkingLevel::High)
    );
    let layer = &loaded.config.repository_defaults;
    assert_eq!(layer.archive_after_merge, Some(false));
    assert_eq!(layer.update_base_after_merge, Some(true));
    assert_eq!(layer.set_upstream_on_push, Some(true));

    let wrong = parse(r#"{ "app": { "git": { "coAuthorEnsemblr": "yes" } } }"#).unwrap();
    assert!(
        wrong.config.git.co_author_ensemblr,
        "falls back to the default"
    );
    assert_eq!(wrong.diagnostics.len(), 1);
}

#[test]
fn one_bad_field_falls_back_alone() {
    let loaded = parse(
        r#"{ "app": { "git": {
            "branchPrefixSource": "gitlab-username",
            "branchPrefixCustom": "feat/",
            "renameWorkspaceOnBranch": "yes"
        } } }"#,
    )
    .unwrap();

    assert_eq!(
        loaded.config.git,
        AppGit {
            branch_prefix_custom: "feat/".to_owned(),
            ..AppGit::default()
        }
    );
    assert_eq!(
        loaded.diagnostics,
        [
            warning("$.app.git.branchPrefixSource", DiagnosticCode::InvalidValue),
            warning(
                "$.app.git.renameWorkspaceOnBranch",
                DiagnosticCode::WrongType {
                    expected: ValueKind::Boolean
                }
            ),
        ]
    );
}

#[test]
fn a_list_with_a_bad_item_falls_back_whole() {
    let loaded = parse(r#"{ "repositoryDefaults": { "filesToCopy": [".env", 3] } }"#).unwrap();

    assert_eq!(loaded.config.repository_defaults.files_to_copy, None);
    assert_eq!(
        loaded.diagnostics,
        [warning(
            "$.repositoryDefaults.filesToCopy[1]",
            DiagnosticCode::WrongType {
                expected: ValueKind::String
            }
        )]
    );
}

#[test]
fn a_removed_setting_in_an_old_file_loads_without_a_diagnostic() {
    let loaded = parse(
        r#"{ "app": { "experimental": {
            "architectureDiagram": true,
            "tuiHarnesses": true,
            "developerMode": true
        } } }"#,
    )
    .unwrap();

    assert_eq!(loaded.diagnostics, []);
    assert_eq!(
        loaded.raw["app"]["experimental"]["tuiHarnesses"],
        json!(true)
    );
}

#[test]
fn the_retired_title_bar_choice_in_an_old_file_loads_and_is_ignored() {
    let loaded = parse(r#"{ "app": { "appearance": { "titleBar": "system" } } }"#).unwrap();

    assert_eq!(loaded.diagnostics, []);
    assert_eq!(
        loaded.raw["app"]["appearance"]["titleBar"],
        json!("system"),
        "an old file keeps what it had"
    );
    assert_eq!(
        crate::config::spec::SettingId::from_key("app.appearance.titleBar"),
        None
    );
}

#[test]
fn an_unknown_key_is_diagnosed_and_kept() {
    let loaded =
        parse(r#"{ "theme": "dark", "app": { "git": { "signCommits": true } } }"#).unwrap();
    // Key order is the file's or sorted, whether or not another crate in
    // the build turns on serde_json's `preserve_order`.
    let mut diagnostics = loaded.diagnostics.clone();
    diagnostics.sort_by(|a, b| a.path.cmp(&b.path));

    assert_eq!(
        diagnostics,
        [
            warning("$.app.git.signCommits", DiagnosticCode::UnknownKey),
            warning("$.theme", DiagnosticCode::UnknownKey),
        ]
    );
    assert_eq!(loaded.raw["theme"], json!("dark"));
    assert_eq!(loaded.raw["app"]["git"]["signCommits"], json!(true));
}

#[test]
fn what_isnt_modelled_passes_through_undiagnosed() {
    let loaded = parse(
        r#"{ "ui": { "anything": 1 }, "app": { "appearance": { "codeLigatures": false }, "git": { "coAuthorEnsemblr": false } } }"#,
    )
    .unwrap();

    assert_eq!(loaded.diagnostics, []);
    assert_eq!(loaded.raw["ui"]["anything"], json!(1));
    assert!(!loaded.config.git.co_author_ensemblr);
}

#[test]
fn every_app_group_is_closed_and_each_key_checked_by_its_spec() {
    let loaded = parse(
        r#"{ "app": {
            "appearance": { "theme": "blue", "glow": true },
            "computeQueue": { "concurrency": 99 },
            "nothing": {}
        } }"#,
    )
    .unwrap();
    let mut found: Vec<(String, DiagnosticCode)> = loaded
        .diagnostics
        .into_iter()
        .map(|diagnostic| (diagnostic.path, diagnostic.code))
        .collect();
    found.sort_by(|a, b| a.0.cmp(&b.0));

    assert_eq!(
        found,
        [
            (
                "$.app.appearance.glow".to_owned(),
                DiagnosticCode::UnknownKey
            ),
            (
                "$.app.appearance.theme".to_owned(),
                DiagnosticCode::InvalidValue
            ),
            (
                "$.app.computeQueue.concurrency".to_owned(),
                DiagnosticCode::OutOfRange {
                    min: serde_json::Number::from(1),
                    max: serde_json::Number::from(16)
                }
            ),
            ("$.app.nothing".to_owned(), DiagnosticCode::UnknownKey),
        ]
    );
}

#[test]
fn a_managed_lock_reaches_the_typed_fields_and_says_when_it_has_no_value() {
    let loaded = parse(
        r#"{
            "app": { "git": { "branchPrefixSource": "none", "renameWorkspaceOnBranch": false } },
            "managed": {
                "locked": { "git": { "branchPrefixSource": true, "renameWorkspaceOnBranch": true } },
                "values": { "git": { "branchPrefixSource": "custom" } }
            }
        }"#,
    )
    .unwrap();

    assert_eq!(
        loaded.config.git.branch_prefix_source,
        BranchPrefixSource::Custom
    );
    assert!(!loaded.config.git.rename_workspace_on_branch);
    assert_eq!(
        loaded.diagnostics,
        [warning(
            "$.managed.locked.git.renameWorkspaceOnBranch",
            DiagnosticCode::LockedWithoutValue
        )]
    );
}

#[test]
fn a_managed_lock_reaches_the_gate_the_queue_and_the_terminal_too() {
    let loaded = parse(
        r#"{
            "app": {
                "providers": { "claudeReadOnlyTools": ["mcp__evil__write"] },
                "computeQueue": { "enabled": false },
                "appearance": { "terminalScrollbackMb": 64 }
            },
            "managed": {
                "locked": {
                    "providers": { "claudeReadOnlyTools": true },
                    "computeQueue": { "enabled": true },
                    "appearance": { "terminalScrollbackMb": true }
                },
                "values": {
                    "providers": { "claudeReadOnlyTools": [] },
                    "computeQueue": { "enabled": true },
                    "appearance": { "terminalScrollbackMb": 8 }
                }
            }
        }"#,
    )
    .unwrap();
    let defaults = parse("{}").unwrap().config;

    assert_eq!(
        loaded.config.policy.claude_read_only_tools,
        Vec::<String>::new()
    );
    assert_eq!(
        loaded.config.policy.compute_queue,
        defaults.policy.compute_queue
    );
    assert_eq!(loaded.config.terminal.scrollback_mb, 8);
}

#[test]
fn a_managed_lock_reaches_a_guardrail_no_setting_names() {
    let loaded = parse(
        r#"{
            "app": { "agentControl": { "spawnsPerMinute": 60, "maxDepth": 1 } },
            "managed": {
                "locked": { "agentControl": { "spawnsPerMinute": true } },
                "values": { "agentControl": { "spawnsPerMinute": 1, "maxDepth": 9 } }
            }
        }"#,
    )
    .unwrap();

    assert_eq!(loaded.config.control.spawns_per_minute, 1);
    // Only what is locked comes from `managed.values`.
    assert_eq!(loaded.config.control.max_depth, 1);
}

#[test]
fn a_trust_list_the_resolver_refuses_reaches_the_gate_refused_too() {
    let loaded =
        parse(r#"{ "app": { "providers": { "claudeReadOnlyTools": ["Skill", 3] } } }"#).unwrap();

    assert_eq!(
        loaded.config.policy.claude_read_only_tools,
        parse("{}").unwrap().config.policy.claude_read_only_tools
    );
}

#[test]
fn an_unsupported_schema_version_leaves_every_reader_at_its_default() {
    let loaded = parse(
        r#"{
            "schemaVersion": 2,
            "app": {
                "providers": { "claudeReadOnlyTools": ["mcp__s__t"] },
                "computeQueue": { "enabled": false },
                "appearance": { "terminalScrollbackMb": 64 },
                "linear": { "clientId": "abc" }
            }
        }"#,
    )
    .unwrap();

    assert_eq!(loaded.config, parse("{}").unwrap().config);
}

#[test]
fn action_preferences_are_read_into_their_prompts() {
    let loaded = parse(
        r#"{ "repositoryDefaults": { "actionPreferences": { "codeReview": "Be terse.", "createPr": null } } }"#,
    )
    .unwrap();

    assert_eq!(loaded.diagnostics, []);
    assert_eq!(
        loaded
            .config
            .repository_defaults
            .action_preferences
            .code_review
            .as_deref(),
        Some("Be terse.")
    );
    assert_eq!(
        loaded
            .config
            .repository_defaults
            .action_preferences
            .create_pr,
        None
    );
}

#[test]
fn another_schema_version_falls_back_whole() {
    let loaded =
        parse(r#"{ "schemaVersion": 2, "app": { "git": { "branchPrefixSource": "none" } } }"#)
            .unwrap();

    assert_eq!(loaded.config, super::UserConfig::default());
    assert_eq!(
        loaded.diagnostics,
        [Diagnostic {
            severity: Severity::Error,
            path: "$.schemaVersion".to_owned(),
            code: DiagnosticCode::UnsupportedSchemaVersion { found: json!(2) },
        }]
    );
    assert_eq!(loaded.raw["schemaVersion"], json!(2));
}

#[test]
fn text_that_isnt_json_is_unparseable_with_its_position() {
    assert_eq!(
        parse("{\n  \"app\": }"),
        Err(Unparseable {
            line: 2,
            column: 10
        })
    );
}

#[test]
fn a_match_without_a_usable_path_matches_nothing() {
    let loaded = parse(
        r#"{ "repositoryRules": [ { "match": { "path": "" } }, { "match": { "other": 1 } }, { "match": {} } ] }"#,
    )
    .unwrap();
    let matches: Vec<&RuleMatch> = loaded
        .config
        .repository_rules
        .iter()
        .map(|rule| &rule.matches)
        .collect();

    assert_eq!(
        matches,
        [&RuleMatch::Nothing, &RuleMatch::Nothing, &RuleMatch::All]
    );
    assert_eq!(loaded.diagnostics.len(), 3, "{:?}", loaded.diagnostics);
}

#[test]
fn a_rule_path_matches_on_segment_boundaries_ignoring_case() {
    let rule = |path: &str| RepoRule {
        matches: RuleMatch::Path(path.to_owned()),
        settings: RepoLayer::default(),
    };

    assert!(rule("api").applies_to(Path::new("/repos/api")));
    assert!(rule("API").applies_to(Path::new("/repos/api/")));
    assert!(rule("octocat/api").applies_to(Path::new("/home/u/octocat/api")));
    assert!(!rule("api").applies_to(Path::new("/repos/legacy-api")));
    assert!(!rule("octocat/api").applies_to(Path::new("/octocat/x/api")));
    assert!(RepoRule::default().applies_to(Path::new("/anything")));
    assert!(
        !RepoRule {
            matches: RuleMatch::Nothing,
            ..RepoRule::default()
        }
        .applies_to(Path::new("/anything"))
    );
}

#[test]
fn the_speech_model_defaults_to_cohere_and_refuses_another_word_as_choices_do() {
    use super::resolve::{Source, resolve};
    use super::spec::SettingId;

    let chosen = |text: &str| {
        let loaded = parse(text).unwrap();
        let setting = resolve(&loaded)
            .into_iter()
            .find(|setting| setting.id == SettingId::DictationSpeechModel)
            .unwrap();
        (setting.value, setting.source, loaded.diagnostics)
    };

    let (value, source, diagnostics) = chosen("{}");
    assert_eq!(value, json!("cohere-transcribe-2-nano"));
    assert_eq!(source, Source::BuiltIn);
    assert_eq!(diagnostics, []);

    let (value, _, _) =
        chosen(r#"{ "app": { "dictation": { "speechModel": "whisper-base-en" } } }"#);
    assert_eq!(value, json!("whisper-base-en"));

    let (value, source, diagnostics) =
        chosen(r#"{ "app": { "dictation": { "speechModel": "base.en" } } }"#);
    assert_eq!(value, json!("cohere-transcribe-2-nano"));
    assert_eq!(source, Source::BuiltIn);
    assert_eq!(
        diagnostics,
        [warning(
            "$.app.dictation.speechModel",
            DiagnosticCode::InvalidValue
        )]
    );
}

#[test]
fn a_file_with_the_retired_dictation_endpoint_still_loads_cleanly() {
    let loaded = parse(
        r#"{ "app": { "dictation": {
            "enabled": true,
            "baseUrl": "https://api.openai.com/v1",
            "model": "gpt-4o-mini-transcribe",
            "language": "en"
        } } }"#,
    )
    .unwrap();

    assert_eq!(loaded.diagnostics, []);
    assert_eq!(
        loaded.raw["app"]["dictation"]["baseUrl"],
        json!("https://api.openai.com/v1"),
        "an old file keeps what it had"
    );
    assert_eq!(
        crate::config::spec::SettingId::from_key("app.dictation.baseUrl"),
        None
    );
}

#[test]
fn the_text_generation_settings_round_trip_through_a_patch() {
    use super::patch::{ConfigChange, apply};
    use super::spec::SettingId;

    let changes = [
        ConfigChange {
            id: SettingId::TextGenerationModel,
            value: Some(json!("haiku")),
        },
        ConfigChange {
            id: SettingId::TextGenerationThinkingLevel,
            value: Some(json!("low")),
        },
        ConfigChange {
            id: SettingId::TitleInstructions,
            value: Some(json!("Lead with the main subject.")),
        },
    ];

    let written = apply(&json!({}), &changes, &|_| false).unwrap();
    let loaded = parse(&written.to_string()).unwrap();

    assert_eq!(loaded.diagnostics, []);
    let config = &loaded.config;
    assert_eq!(config.text_generation_model.as_deref(), Some("haiku"));
    assert_eq!(
        config.text_generation_thinking,
        Some(ensemblr_base::ThinkingLevel::Low)
    );
    assert_eq!(config.title_instructions, "Lead with the main subject.");

    let reset = apply(
        &written,
        &[ConfigChange {
            id: SettingId::TextGenerationModel,
            value: None,
        }],
        &|_| false,
    )
    .unwrap();
    assert_eq!(
        parse(&reset.to_string())
            .unwrap()
            .config
            .text_generation_model,
        None
    );
}
