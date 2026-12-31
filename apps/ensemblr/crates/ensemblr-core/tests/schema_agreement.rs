//! The schemas editors validate against and the model here agree: every key
//! a schema declares loads without a diagnostic, every key the model knows
//! is declared, every block the schema closes rejects a key it doesn't
//! declare, and the enums match.
#![expect(
    clippy::unwrap_used,
    reason = "a schema of a shape the helpers don't expect fails the test"
)]

use std::collections::BTreeSet;

use ensemblr_core::PermissionMode;
use ensemblr_core::config::spec::{HIDDEN, HiddenWhy, Kind, RETIRED, SPECS, SettingId};
use ensemblr_core::config::{self, BranchPrefixSource, RepoLayer, control};
use ensemblr_core::followup::FollowUp;
use ensemblr_core::settings::{
    self, GitSettings, Infisical, Prompts, RepoSettings, RunIcon, RunScript, Scripts,
};
use ensemblr_core::{Diagnostic, DiagnosticCode, Severity};
use serde_json::{Map, Value, json};

const SETTINGS: &str = include_str!("../../../schemas/settings.schema.json");
const CONFIG: &str = include_str!("../../../schemas/config.schema.json");

/// A key no schema declares.
const STRANGER: &str = "not_in_the_schema";

fn schema(text: &str) -> Value {
    serde_json::from_str(text).unwrap()
}

/// The schema node `node` stands for, following a `$ref`.
fn resolve<'a>(node: &'a Value, schema: &'a Value) -> &'a Value {
    node["$ref"]
        .as_str()
        .and_then(|reference| reference.strip_prefix("#/$defs/"))
        .map_or(node, |name| resolve(&schema["$defs"][name], schema))
}

/// A value `node` accepts, with every property it declares.
fn example(node: &Value, schema: &Value) -> Value {
    let node = resolve(node, schema);
    if let Some(properties) = node["properties"].as_object() {
        return properties
            .iter()
            .map(|(key, property)| (key.clone(), example(property, schema)))
            .collect::<Map<_, _>>()
            .into();
    }
    if let Some(first) = node["oneOf"].as_array().and_then(|choices| choices.first()) {
        return example(first, schema);
    }
    if let Some(constant) = node.get("const") {
        return constant.clone();
    }
    if let Some(first) = node["enum"].as_array().and_then(|values| values.first()) {
        return first.clone();
    }
    let kind = match &node["type"] {
        Value::Array(kinds) => kinds.iter().find(|kind| *kind != "null").cloned(),
        kind => Some(kind.clone()),
    };
    match kind.as_ref().and_then(Value::as_str) {
        Some("string") if node["format"] == "date-time" => json!("2026-10-24T14:02:00Z"),
        Some("string") if node["format"].is_string() => json!("https://example.com/x"),
        Some("string") => json!("x"),
        Some("boolean") => json!(true),
        Some("integer" | "number") => node.get("minimum").cloned().unwrap_or(json!(1)),
        Some("array") => node
            .get("items")
            .map_or_else(|| json!([]), |items| json!([example(items, schema)])),
        _ => json!({}),
    }
}

/// `object` as a TOML document.
fn toml(object: &Value) -> String {
    toml_edit::DocumentMut::from(table(object.as_object().unwrap())).to_string()
}

fn table(object: &Map<String, Value>) -> toml_edit::Table {
    object
        .iter()
        .filter(|(_, value)| !value.is_null())
        .map(|(key, value)| {
            let item = match value {
                Value::Object(object) => toml_edit::Item::Table(table(object)),
                value => toml_edit::value(scalar(value)),
            };
            (key.clone(), item)
        })
        .collect()
}

fn scalar(value: &Value) -> toml_edit::Value {
    match value {
        Value::String(text) => text.as_str().into(),
        Value::Bool(boolean) => (*boolean).into(),
        Value::Number(number) => number.as_i64().unwrap().into(),
        Value::Array(items) => toml_edit::Value::Array(items.iter().map(scalar).collect()),
        other => panic!("no TOML scalar for {other}"),
    }
}

/// The settings example, with `scripts.run` as the table of scripts (the
/// schema's second choice) holding one script with every key, and
/// `automations` as a map of one automation, which the schema keys by name.
fn settings_example(schema: &Value) -> Value {
    let script = example(&schema["$defs"]["runScript"], schema);
    let automation = |choice: usize| {
        let mut automation = example(&schema["$defs"]["automation"]["oneOf"][choice], schema);
        automation["every"] = json!("15m");
        automation
    };
    let mut command = automation(0);
    command["timeout"] = json!("10m");
    let mut value = example(schema, schema);
    value["scripts"]["run"] = json!({ "dev": script });
    value["automations"] = json!({ "example": command, "pickup": automation(1) });
    value
}

/// The config example: every key, with Claude Code's read-only tools an
/// MCP tool's name, which the schema doesn't require and Ensemblr
/// diagnoses otherwise (phase 15, `ToolNotMcp`).
fn config_example(schema: &Value) -> Value {
    let mut value = example(schema, schema);
    value["app"]["providers"]["claudeReadOnlyTools"] = json!(["mcp__server__tool"]);
    value["app"]["providers"]["museReadOnlyTools"] = json!(["mcp__server__tool"]);
    value
}

fn names(values: &Value) -> Vec<String> {
    values
        .as_array()
        .unwrap()
        .iter()
        .map(|value| value.as_str().unwrap().to_owned())
        .collect()
}

fn unknown(path: &str) -> Diagnostic {
    Diagnostic {
        severity: Severity::Warning,
        path: path.to_owned(),
        code: DiagnosticCode::UnknownKey,
    }
}

#[test]
fn every_key_the_settings_schema_declares_loads_without_a_diagnostic() {
    let schema = schema(SETTINGS);
    let text = toml(&settings_example(&schema));

    let parsed = settings::parse(&text);

    assert_eq!(parsed.diagnostics, [], "{text}");
    let settings = parsed.settings;
    assert!(settings.file_include_globs.is_some());
    assert!(settings.environment_variables.is_some());
    assert!(settings.git.branch_from.is_some() && settings.git.show_upstream_issues.is_some());
    assert!(
        settings
            .infisical
            .is_some_and(|infisical| infisical.site_url.is_some())
    );
    assert!(settings.linear_teams.is_some() && settings.linear_projects.is_some());
    assert!(settings.prompts.general.is_some() && settings.prompts.branch_rename.is_some());
    assert!(settings.scripts.setup.is_some() && settings.scripts.auto_run_after_setup.is_some());
    assert_eq!(settings.scripts.run.len(), 1);
    assert!(settings.scripts.run[0].available_in.is_some());
    assert_eq!(settings.automations.len(), 2);
}

#[test]
fn every_block_the_settings_schema_closes_rejects_a_stranger() {
    let schema = schema(SETTINGS);
    let blocks = [
        ("$", "", &schema),
        ("$.git", "git", &schema["properties"]["git"]),
        (
            "$.infisical",
            "infisical",
            &schema["properties"]["infisical"],
        ),
        ("$.linear", "linear", &schema["properties"]["linear"]),
        ("$.prompts", "prompts", &schema["properties"]["prompts"]),
        ("$.scripts", "scripts", &schema["properties"]["scripts"]),
        (
            "$.spotlight_testing",
            "spotlight_testing",
            &schema["properties"]["spotlight_testing"],
        ),
        (
            "$.scripts.run.dev",
            "scripts/run/dev",
            &schema["$defs"]["runScript"],
        ),
        (
            "$.automations.example",
            "automations/example",
            &schema["$defs"]["automation"]["oneOf"][0],
        ),
        (
            "$.automations.pickup",
            "automations/pickup",
            &schema["$defs"]["automation"]["oneOf"][1],
        ),
    ];
    for (path, pointer, node) in blocks {
        let mut example = settings_example(&schema);
        let block = if pointer.is_empty() {
            &mut example
        } else {
            example.pointer_mut(&format!("/{pointer}")).unwrap()
        };
        block[STRANGER] = json!("x");

        let diagnostics = settings::parse(&toml(&example)).diagnostics;

        let closed = node["additionalProperties"] == false;
        let expected = if closed {
            vec![unknown(&format!("{path}.{STRANGER}"))]
        } else {
            Vec::new()
        };
        assert_eq!(diagnostics, expected, "{path}");
    }
}

#[test]
fn every_run_mode_the_settings_schema_names_loads() {
    let schema = schema(SETTINGS);
    let modes = names(&schema["properties"]["scripts"]["properties"]["run_mode"]["enum"]);

    for mode in &modes {
        let parsed = settings::parse(&format!("[scripts]\nrun_mode = \"{mode}\"\n"));

        assert_eq!(parsed.diagnostics, [], "{mode}");
        assert_eq!(
            serde_json::to_value(parsed.settings.scripts.run_mode).unwrap(),
            json!(mode)
        );
    }
    assert_eq!(modes.len(), 2);
}

#[test]
fn the_icons_are_the_schemas_57() {
    let settings = schema(SETTINGS);
    let config = schema(CONFIG);
    let ours: Vec<String> = RunIcon::ALL
        .iter()
        .map(|icon| {
            serde_json::to_value(icon)
                .unwrap()
                .as_str()
                .unwrap()
                .to_owned()
        })
        .collect();

    assert_eq!(
        names(&settings["$defs"]["runScript"]["properties"]["icon"]["enum"]),
        ours
    );
    assert_eq!(names(&config["$defs"]["runScriptIcon"]["enum"]), ours);
    assert_eq!(ours.iter().collect::<BTreeSet<_>>().len(), 57);
}

#[test]
fn every_key_the_config_schema_declares_loads_without_a_diagnostic() {
    let schema = schema(CONFIG);
    let example = config_example(&schema);

    let loaded = config::parse(&example.to_string()).unwrap();

    assert_eq!(loaded.diagnostics, [], "{example:#}");
    let config = loaded.config;
    let defaults = config.repository_defaults;
    assert!(defaults.branch_from.is_some() && defaults.files_to_copy.is_some());
    assert!(defaults.setup.is_some() && defaults.archive.is_some());
    assert!(defaults.permission_mode.is_some() && defaults.environment_variables.is_some());
    assert!(defaults.claude_executable_path.is_some());
    assert!(defaults.codex_executable_path.is_some() && defaults.pi_executable_path.is_some());
    assert!(defaults.muse_executable_path.is_some());
    assert_eq!(config.repository_rules.len(), 1);
    assert_eq!(config.follow_up, FollowUp::Steer);
    assert_eq!(config.default_model.as_deref(), Some("x"));
    assert_eq!(
        config.permission_mode,
        Some(PermissionMode::WorkspaceTrusted)
    );
}

#[test]
fn every_block_the_config_reads_rejects_a_stranger_as_the_schema_does() {
    let schema = schema(CONFIG);
    let blocks = [
        ("$", ""),
        ("$.app", "/app"),
        ("$.app.git", "/app/git"),
        ("$.app.general", "/app/general"),
        ("$.app.models", "/app/models"),
        ("$.app.agentControl", "/app/agentControl"),
        ("$.app.linear", "/app/linear"),
        ("$.security", "/security"),
        (
            "$.repositoryDefaults.security",
            "/repositoryDefaults/security",
        ),
        ("$.repositoryDefaults", "/repositoryDefaults"),
        (
            "$.repositoryDefaults.scripts",
            "/repositoryDefaults/scripts",
        ),
        ("$.repositoryRules[0]", "/repositoryRules/0"),
        ("$.repositoryRules[0].match", "/repositoryRules/0/match"),
        (
            "$.repositoryRules[0].settings",
            "/repositoryRules/0/settings",
        ),
    ];
    for (path, pointer) in blocks {
        let mut example = config_example(&schema);
        example.pointer_mut(pointer).unwrap()[STRANGER] = json!("x");

        let diagnostics = config::parse(&example.to_string()).unwrap().diagnostics;

        assert_eq!(
            diagnostics,
            [unknown(&format!("{path}.{STRANGER}"))],
            "{path}"
        );
    }
    for closed in [
        &schema,
        resolve(&schema["properties"]["app"], &schema),
        &resolve(&schema["properties"]["app"], &schema)["properties"]["git"],
        resolve(
            &resolve(&schema["properties"]["app"], &schema)["properties"]["general"],
            &schema,
        ),
        resolve(
            &resolve(&schema["properties"]["app"], &schema)["properties"]["models"],
            &schema,
        ),
        &schema["properties"]["security"],
        &schema["$defs"]["repositorySettings"]["properties"]["security"],
        resolve(&schema["properties"]["repositoryDefaults"], &schema),
        &schema["$defs"]["repositorySettings"]["properties"]["scripts"],
        &schema["$defs"]["repositoryRule"],
        &schema["$defs"]["repositoryRule"]["properties"]["match"],
    ] {
        assert_eq!(closed["additionalProperties"], false);
    }
}

#[test]
fn every_branch_prefix_source_the_config_schema_names_loads() {
    let schema = schema(CONFIG);
    let git = &resolve(&schema["properties"]["app"], &schema)["properties"]["git"];
    let sources: Vec<BranchPrefixSource> = names(&git["properties"]["branchPrefixSource"]["enum"])
        .iter()
        .map(|source| {
            let text = json!({ "app": { "git": { "branchPrefixSource": source } } }).to_string();
            let loaded = config::parse(&text).unwrap();
            assert_eq!(loaded.diagnostics, [], "{source}");
            loaded.config.git.branch_prefix_source
        })
        .collect();

    assert_eq!(
        sources,
        [
            BranchPrefixSource::GithubUsername,
            BranchPrefixSource::Custom,
            BranchPrefixSource::None
        ]
    );
}

#[test]
fn an_environment_takes_any_variable_name_as_the_schema_does() {
    let schema = schema(CONFIG);
    let mut example = config_example(&schema);
    example["environment"][STRANGER] = json!("x");
    example["repositoryDefaults"]["environmentVariables"][STRANGER] = json!("y");

    let loaded = config::parse(&example.to_string()).unwrap();

    assert_eq!(loaded.diagnostics, []);
    assert_eq!(loaded.config.environment[STRANGER], "x");
}

#[test]
fn every_follow_up_behaviour_and_permission_mode_the_config_schema_names_loads() {
    let schema = schema(CONFIG);
    let general = resolve(
        &resolve(&schema["properties"]["app"], &schema)["properties"]["general"],
        &schema,
    );
    let behaviours: Vec<FollowUp> = names(&general["properties"]["followUpBehavior"]["enum"])
        .iter()
        .map(|word| {
            let text = json!({ "app": { "general": { "followUpBehavior": word } } }).to_string();
            let loaded = config::parse(&text).unwrap();
            assert_eq!(loaded.diagnostics, [], "{word}");
            loaded.config.follow_up
        })
        .collect();
    let modes: Vec<Option<PermissionMode>> = names(&schema["$defs"]["permissionMode"]["enum"])
        .iter()
        .map(|word| {
            let text = json!({ "security": { "permissionMode": word } }).to_string();
            let loaded = config::parse(&text).unwrap();
            assert_eq!(loaded.diagnostics, [], "{word}");
            loaded.config.permission_mode
        })
        .collect();

    assert_eq!(
        behaviours,
        [FollowUp::Steer, FollowUp::Queue, FollowUp::Block]
    );
    assert_eq!(modes, PermissionMode::ALL.map(Some));
}

/// The schema's leaves that aren't settings (phase 15 departure 4): the
/// file's gate, the managed layer, the legacy theme, and the Repo panes'
/// read-only User default layer.
const NOT_SETTINGS: [&str; 5] = [
    "$schema",
    "schemaVersion",
    "managed",
    "ui.theme",
    "repositoryRules",
];

/// Every leaf of the config schema, by dotted key: each key of each `app`
/// group, each key of `repositoryDefaults`, `security`'s and `ui`'s keys,
/// and the other top-level keys whole.
fn config_leaves(schema: &Value) -> Vec<(String, Value)> {
    let mut leaves = Vec::new();
    for (key, node) in schema["properties"].as_object().unwrap() {
        let node = resolve(node, schema);
        match key.as_str() {
            "app" => {
                for (group, node) in node["properties"].as_object().unwrap() {
                    let node = resolve(node, schema);
                    for (leaf, node) in node["properties"].as_object().unwrap() {
                        leaves.push((format!("app.{group}.{leaf}"), resolve(node, schema).clone()));
                    }
                }
            }
            "repositoryDefaults" | "security" | "ui" => {
                for (leaf, node) in node["properties"].as_object().unwrap() {
                    leaves.push((format!("{key}.{leaf}"), resolve(node, schema).clone()));
                }
            }
            _ => leaves.push((key.clone(), node.clone())),
        }
    }
    leaves
}

#[test]
fn every_schema_leaf_has_a_spec() {
    let schema = schema(CONFIG);
    let leaves = config_leaves(&schema);
    let mut settings = Vec::new();
    for (key, _) in &leaves {
        match SettingId::from_key(key) {
            Some(id) => settings.push(id),
            None => assert!(
                NOT_SETTINGS.contains(&key.as_str())
                    || RETIRED.contains(&key.as_str())
                    || key.starts_with("repositoryDefaults.")
                    || key.starts_with("app.agentControl.")
                    || key.starts_with("app.linear."),
                "{key} is neither a setting nor listed as not one"
            ),
        }
    }
    settings.sort();
    let mut all = SettingId::ALL.to_vec();
    all.sort();

    assert_eq!(settings, all, "every setting is a leaf of the schema, once");
}

#[test]
fn every_spec_agrees_with_its_leaf() {
    let schema = schema(CONFIG);
    for (key, node) in config_leaves(&schema) {
        let Some(spec) = SettingId::from_key(&key).and_then(SettingId::spec) else {
            continue;
        };
        if let Some(default) = node.get("default") {
            assert_eq!(&(spec.default)(), default, "{key}'s default");
        }
        match spec.kind {
            Kind::Choice(choices) => assert_eq!(names(&node["enum"]), choices, "{key}'s choices"),
            Kind::Int { min, max } => {
                assert_eq!(
                    (node["minimum"].as_i64(), node["maximum"].as_i64()),
                    (Some(min), Some(max)),
                    "{key}"
                );
            }
            Kind::Bool => assert_eq!(node["type"], "boolean", "{key}"),
            _ => {}
        }
    }
    assert_eq!(SPECS.len(), SettingId::ALL.len());
}

/// The field names `value` serializes to.
fn fields(value: &impl serde::Serialize) -> Vec<String> {
    let value = serde_json::to_value(value).unwrap();
    value.as_object().unwrap().keys().cloned().collect()
}

/// The `snake_case` field `name` as config.json spells it.
fn camel(name: &str) -> String {
    let mut words = name.split('_');
    let first = words.next().unwrap_or_default().to_owned();
    words.fold(first, |joined, word| {
        let (initial, rest) = word.split_at(1);
        joined + &initial.to_uppercase() + rest
    })
}

/// Fails unless the object schema `node` declares every one of `keys`.
fn declares(node: &Value, keys: impl IntoIterator<Item = impl AsRef<str>>) {
    for key in keys {
        let key = key.as_ref();
        assert!(
            node["properties"].get(key).is_some(),
            "the schema doesn't declare {key}"
        );
    }
}

/// Verifies model fields map to their committed settings blocks; takes no inputs and returns nothing.
#[test]
fn every_key_the_settings_model_knows_is_declared_by_its_schema() {
    let schema = schema(SETTINGS);
    let block = |name: &str| &schema["properties"][name];

    declares(
        &schema,
        fields(&RepoSettings::default())
            .iter()
            .map(|field| match field.as_str() {
                "linear_teams" | "linear_projects" => "linear",
                "kaneo_projects" => "kaneo",
                field => field,
            }),
    );
    declares(&schema, settings::EXECUTABLE_PATHS);
    declares(block("git"), fields(&GitSettings::default()));
    declares(block("scripts"), fields(&Scripts::default()));
    declares(block("prompts"), fields(&Prompts::default()));
    declares(block("linear"), ["teams", "projects"]);
    declares(block("kaneo"), ["projects"]);
    declares(
        block("infisical"),
        fields(&Infisical {
            project_id: String::new(),
            environment: String::new(),
            path: None,
            recursive: None,
            site_url: None,
            project_name: None,
        }),
    );
    let script = RunScript {
        name: String::new(),
        command: String::new(),
        icon: RunIcon::default(),
        default: false,
        available_in: None,
    };
    declares(
        &schema["$defs"]["runScript"],
        fields(&script).iter().filter(|field| *field != "name"),
    );
}

#[test]
fn every_key_the_config_model_knows_is_declared_by_its_schema() {
    let schema = schema(CONFIG);
    let layer = &schema["$defs"]["repositorySettings"];
    let app = &schema["$defs"]["appSettings"]["properties"];
    macro_rules! layer_fields {
        ($($field:ident),*) => {{
            let RepoLayer { $($field: _),* } = RepoLayer::default();
            [$(stringify!($field)),*]
        }};
    }
    let modelled = layer_fields!(
        branch_from,
        branch_prefix,
        remote_origin,
        delete_local_branch_on_archive,
        files_to_copy,
        setup,
        archive,
        permission_mode,
        environment_variables,
        claude_executable_path,
        codex_executable_path,
        pi_executable_path,
        muse_executable_path,
        archive_after_merge,
        update_base_after_merge,
        set_upstream_on_push,
        show_upstream_issues,
        action_preferences
    );

    for field in modelled {
        match field {
            "setup" | "archive" => declares(&layer["properties"]["scripts"], [field]),
            "permission_mode" => declares(&layer["properties"]["security"], [camel(field)]),
            field => declares(layer, [camel(field)]),
        }
    }
    declares(
        &layer["properties"]["actionPreferences"],
        fields(&Prompts::default()).iter().map(|field| camel(field)),
    );
    declares(layer, config::REPOSITORY_PASS_THROUGH);
    declares(
        &layer["properties"]["scripts"],
        config::SCRIPTS_PASS_THROUGH,
    );
    declares(&app["agentControl"], control::KEYS.map(|(key, ..)| key));
    declares(&app["linear"], ["clientId"]);
}

#[test]
fn every_key_ensemblr_ignores_is_declared_deprecated() {
    let schema = schema(CONFIG);
    let layer = &schema["$defs"]["repositorySettings"]["properties"];
    let leaf = |key: &str| {
        let mut path = key.split('.').skip(1);
        let (group, name) = (path.next().unwrap(), path.next().unwrap());
        &schema["$defs"]["appSettings"]["properties"][group]["properties"][name]
    };
    let concierge = HIDDEN
        .iter()
        .filter(|(_, why)| *why == HiddenWhy::ConciergeBridge)
        .map(|(id, _)| id.key());

    for key in RETIRED.iter().copied().chain(concierge) {
        assert_eq!(leaf(key)["deprecated"], true, "{key}");
    }
    for key in config::REPOSITORY_PASS_THROUGH {
        assert_eq!(layer[key]["deprecated"], true, "{key}");
    }
    for key in config::SCRIPTS_PASS_THROUGH {
        assert_eq!(
            layer["scripts"]["properties"][key]["deprecated"], true,
            "{key}"
        );
    }
}
