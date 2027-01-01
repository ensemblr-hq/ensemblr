use std::path::{Path, PathBuf};

use concierge_core::{
    AccessLevel, ConnectorChange, ConnectorChoices, ConnectorName, ConnectorSetting, Harness,
};
use concierge_store::{CatalogEntry, CatalogStatus, CatalogTransport};
use serde_json::json;

use super::{Plan, Program};

fn name(text: &str) -> ConnectorName {
    ConnectorName::new(text).unwrap()
}

fn entry(text: &str, transport: CatalogTransport) -> CatalogEntry {
    CatalogEntry {
        name: name(text),
        transport,
        status: CatalogStatus::Connected,
        error: None,
        error_code: None,
        tools: Vec::new(),
        scope: Some("user".to_owned()),
        source: Some("user".to_owned()),
        directory: None,
        reported_in: None,
        seen: 1,
    }
}

fn url(text: &str) -> CatalogTransport {
    CatalogTransport::Http {
        url: text.to_owned(),
    }
}

fn catalog() -> Vec<CatalogEntry> {
    vec![
        entry("linear", url("https://mcp.linear.app/mcp?account=secret")),
        entry("plugin:hm:mailspring", url("http://127.0.0.1:2587/mcp")),
        entry(
            "plugin:hm:rea",
            CatalogTransport::Program {
                command: "rea".to_owned(),
                args: vec!["mcp".to_owned()],
                env: Vec::new(),
            },
        ),
        entry(
            "claude.ai Slack",
            CatalogTransport::ClaudeAi {
                url: Some("https://mcp.slack.com/mcp".to_owned()),
            },
        ),
    ]
}

fn set(choices: ConnectorChoices, connector: &str, setting: ConnectorSetting) -> ConnectorChoices {
    choices.changed(&ConnectorChange {
        connector: Some(name(connector)),
        setting: Some(setting),
    })
}

#[test]
fn with_nothing_said_every_connector_is_allowed_and_nothing_is_added() {
    let plan = Plan::new(
        &catalog(),
        &[],
        AccessLevel::FullAccess,
        Path::new("/work"),
        Harness::ClaudeCode,
    );

    assert_eq!(plan.decided.len(), 4);
    assert_eq!(
        Plan {
            decided: Vec::new(),
            programs: Vec::new(),
            ..plan.clone()
        },
        Plan {
            agents: true,
            ..Plan::default()
        }
    );
    assert_eq!(plan.settings(), None);
}

#[test]
fn at_full_access_an_allowed_program_is_hosted_and_nothing_let_through() {
    let asks = set(
        ConnectorChoices::new(),
        "plugin:hm:rea",
        ConnectorSetting::AskFirst,
    );
    let hosted = |layers: &[&ConnectorChoices]| {
        Plan::new(
            &catalog(),
            layers,
            AccessLevel::FullAccess,
            Path::new("/work"),
            Harness::ClaudeCode,
        )
    };

    let allowed = hosted(&[]);
    let asking = hosted(&[&asks]);

    assert_eq!(
        (allowed.hosts, allowed.ports, allowed.programs),
        (
            Vec::new(),
            Vec::new(),
            vec![Program {
                name: name("plugin:hm:rea"),
                command: "rea".to_owned(),
                args: vec!["mcp".to_owned()],
                env: Vec::new(),
            }],
        ),
    );
    assert_eq!(asking.programs, Vec::new());
}

#[test]
fn off_denies_the_server_and_ask_first_asks_for_every_tool() {
    let defaults = set(ConnectorChoices::new(), "linear", ConnectorSetting::Off);
    let task = set(
        ConnectorChoices::new(),
        "claude.ai Slack",
        ConnectorSetting::AskFirst,
    );

    let plan = Plan::new(
        &catalog(),
        &[&task, &defaults],
        AccessLevel::FullAccess,
        Path::new("/work"),
        Harness::ClaudeCode,
    );

    assert_eq!(
        plan.settings(),
        Some(json!({
            "deniedMcpServers": [{"serverName": "linear"}],
            "permissions": {"ask": ["mcp__claude_ai_Slack"]},
        }))
    );
    assert_eq!(
        plan.ask_prefixes(),
        [("mcp__claude_ai_Slack__".to_owned(), name("claude.ai Slack"))]
    );
    assert!(plan.hosts.is_empty() && plan.ports.is_empty());
}

#[test]
fn a_connector_named_only_by_a_layer_is_still_left_out() {
    let automation = ConnectorChoices::only([name("plugin:hm:mailspring")]);
    let project = set(
        ConnectorChoices::new(),
        "added-later",
        ConnectorSetting::Off,
    );

    let plan = Plan::new(
        &[],
        &[&automation, &project],
        AccessLevel::FullAccess,
        Path::new("/work"),
        Harness::ClaudeCode,
    );

    assert_eq!(plan.denied, [name("added-later")]);
}

#[test]
fn below_full_access_what_loads_is_let_through_the_sandbox() {
    let plan = Plan::new(
        &catalog(),
        &[],
        AccessLevel::Sandboxed,
        Path::new("/work"),
        Harness::ClaudeCode,
    );

    assert_eq!(
        (plan.hosts, plan.ports, plan.programs,),
        (
            vec![("mcp.linear.app".parse().unwrap(), 443)],
            vec![2587],
            vec![Program {
                name: name("plugin:hm:rea"),
                command: "rea".to_owned(),
                args: vec!["mcp".to_owned()],
                env: Vec::new(),
            }],
        ),
    );
}

#[test]
fn a_connector_that_is_off_is_not_let_through() {
    let everything_off = ConnectorChoices::only([]);

    let plan = Plan::new(
        &catalog(),
        &[&everything_off],
        AccessLevel::FolderAccess,
        Path::new("/work"),
        Harness::ClaudeCode,
    );

    assert_eq!(plan.denied.len(), 4);
    assert!(plan.hosts.is_empty() && plan.ports.is_empty() && plan.programs.is_empty());
}

#[test]
fn computer_use_and_a_program_without_a_command_are_never_started_on_the_host() {
    let catalog = [
        entry(
            concierge_computer_use::SERVER_NAME,
            CatalogTransport::Program {
                command: "concierge-computer-use-mcp".to_owned(),
                args: Vec::new(),
                env: Vec::new(),
            },
        ),
        entry(
            "blank",
            CatalogTransport::Program {
                command: String::new(),
                args: Vec::new(),
                env: Vec::new(),
            },
        ),
    ];

    assert_eq!(
        Plan::new(
            &catalog,
            &[],
            AccessLevel::HomeAccess,
            Path::new("/work"),
            Harness::ClaudeCode
        )
        .programs,
        Vec::new()
    );
}

fn program(text: &str) -> CatalogEntry {
    entry(
        text,
        CatalogTransport::Program {
            command: text.to_owned(),
            args: Vec::new(),
            env: Vec::new(),
        },
    )
}

#[test]
fn a_program_that_asks_first_stays_in_the_sandbox() {
    let defaults = set(
        ConnectorChoices::new(),
        "plugin:hm:rea",
        ConnectorSetting::AskFirst,
    );

    let plan = Plan::new(
        &catalog(),
        &[&defaults],
        AccessLevel::Sandboxed,
        Path::new("/work"),
        Harness::ClaudeCode,
    );

    assert_eq!(plan.programs, Vec::new());
    assert_eq!(plan.ask_first, [name("plugin:hm:rea")]);
    // An Online service or an App that asks first is still reached.
    assert_eq!(plan.ports, [2587]);
}

#[test]
fn only_a_claude_code_task_gets_a_program_run_on_the_host() {
    let catalog = [program("notes")];
    for (harness, hosted) in [
        (Harness::ClaudeCode, 1),
        (Harness::Codex, 0),
        (Harness::Pi, 0),
    ] {
        let plan = Plan::new(
            &catalog,
            &[],
            AccessLevel::Sandboxed,
            Path::new("/work"),
            harness,
        );

        assert_eq!(plan.programs.len(), hosted, "{harness:?}");
    }
}

#[test]
fn a_directorys_own_connector_applies_in_that_directory_alone() {
    let own = CatalogEntry {
        directory: Some(PathBuf::from("/work/taxes")),
        scope: Some("project".to_owned()),
        source: Some("project".to_owned()),
        ..program("ledger")
    };
    let other = CatalogEntry {
        directory: Some(PathBuf::from("/work/mail")),
        ..entry("mail-files", url("https://files.example.com/"))
    };
    let catalog = [own, other];
    let plan_in = |directory: &str| {
        Plan::new(
            &catalog,
            &[],
            AccessLevel::FolderAccess,
            Path::new(directory),
            Harness::ClaudeCode,
        )
    };

    let there = plan_in("/work/taxes");
    assert_eq!(there.programs.len(), 1);
    assert_eq!(there.hosts, Vec::new());
    let elsewhere = plan_in("/work/elsewhere");
    assert!(elsewhere.programs.is_empty() && elsewhere.hosts.is_empty());
    // Off leaves it out where it applies.
    let off = ConnectorChoices::only([]);
    let denied = Plan::new(
        &catalog,
        &[&off],
        AccessLevel::FolderAccess,
        Path::new("/work/taxes"),
        Harness::ClaudeCode,
    );
    assert_eq!(denied.denied, [name("ledger")]);
}

#[test]
fn what_claude_code_wont_load_opens_nothing() {
    let disabled = CatalogEntry {
        status: CatalogStatus::Disabled,
        ..program("off-in-claude-code")
    };
    let waiting = CatalogEntry {
        status: CatalogStatus::Failed,
        error_code: Some("APPROVAL_REQUIRED".to_owned()),
        ..entry("waiting", url("https://waiting.example.com/"))
    };
    let blocked = CatalogEntry {
        error_code: Some("POLICY_BLOCKED".to_owned()),
        ..entry("blocked", url("http://127.0.0.1:4000/"))
    };
    let wildcard = entry("everywhere", url("https://*.com/mcp"));
    let failed = CatalogEntry {
        status: CatalogStatus::Failed,
        error_code: Some("CONNECT_TIMEOUT".to_owned()),
        ..entry("flaky", url("https://flaky.example.com/"))
    };

    let plan = Plan::new(
        &[disabled, waiting, blocked, wildcard, failed],
        &[],
        AccessLevel::FolderAccess,
        Path::new("/work"),
        Harness::ClaudeCode,
    );

    assert!(
        plan.programs.is_empty() && plan.ports.is_empty(),
        "{plan:?}"
    );
    // A server that failed for another reason is still let through, so
    // it can start once it works.
    assert_eq!(plan.hosts, [("flaky.example.com".parse().unwrap(), 443)]);
}

#[test]
fn a_server_turned_off_in_one_directory_is_still_let_through_in_another() {
    let disabled = CatalogEntry {
        status: CatalogStatus::Disabled,
        reported_in: Some(PathBuf::from("/work/taxes")),
        ..program("rea")
    };
    let catalog = [disabled];
    let plan_in = |directory: &str| {
        Plan::new(
            &catalog,
            &[],
            AccessLevel::HomeAccess,
            Path::new(directory),
            Harness::ClaudeCode,
        )
        .programs
    };

    assert_eq!(plan_in("/work/taxes"), Vec::new());
    assert_eq!(plan_in("/work/mail").len(), 1);
}

#[test]
fn a_server_a_policy_blocks_in_one_directory_is_held_back_in_every_one() {
    let blocked = CatalogEntry {
        status: CatalogStatus::Failed,
        error_code: Some("POLICY_BLOCKED".to_owned()),
        reported_in: Some(PathBuf::from("/home/ada")),
        ..program("rea")
    };
    let catalog = [blocked];
    for directory in ["/home/ada", "/work/mail"] {
        let plan = Plan::new(
            &catalog,
            &[],
            AccessLevel::HomeAccess,
            Path::new(directory),
            Harness::ClaudeCode,
        );
        assert_eq!(plan.programs, Vec::new(), "{directory}");
    }
}

fn app(text: &str, ids: &[&str]) -> CatalogEntry {
    CatalogEntry {
        scope: None,
        source: Some("codex".to_owned()),
        ..entry(
            &format!("Codex {text}"),
            CatalogTransport::CodexApp {
                ids: ids.iter().map(|id| (*id).to_owned()).collect(),
                tool_prefixes: vec![format!("mcp__codex_apps__{}.", text.to_lowercase())],
            },
        )
    }
}

#[test]
fn a_codex_tasks_plan_gives_each_app_id_its_effective_setting() {
    let mut catalog = catalog();
    catalog.push(app("GitHub", &["connector_1", "connector_2"]));
    catalog.push(app("Linear", &["connector_3"]));
    catalog.push(app("Figma", &["connector_4"]));
    let defaults = set(
        ConnectorChoices::new(),
        "Codex GitHub",
        ConnectorSetting::AskFirst,
    );
    let task = set(
        ConnectorChoices::new(),
        "Codex Linear",
        ConnectorSetting::Off,
    );

    let plan = Plan::new(
        &catalog,
        &[&task, &defaults],
        AccessLevel::Sandboxed,
        Path::new("/work"),
        Harness::Codex,
    );

    assert_eq!(
        plan.codex_apps,
        [
            ("connector_4".to_owned(), ConnectorSetting::Allowed),
            ("connector_1".to_owned(), ConnectorSetting::AskFirst),
            ("connector_2".to_owned(), ConnectorSetting::AskFirst),
            ("connector_3".to_owned(), ConnectorSetting::Off),
        ]
    );
    assert_eq!(plan.denied, [name("Codex Linear")]);
    assert_eq!(
        plan.ask_prefixes(),
        [("mcp__codex_apps__github.".to_owned(), name("Codex GitHub"))]
    );
    // What else it gets is what it got before.
    assert_eq!(plan.decided.len(), 7);
    assert_eq!(plan.ports, [2587]);
}

#[test]
fn a_claude_code_tasks_plan_has_no_codex_app_in_what_applies() {
    let mut catalog = catalog();
    catalog.push(app("GitHub", &["connector_1"]));

    for harness in [Harness::ClaudeCode, Harness::Pi] {
        let plan = Plan::new(
            &catalog,
            &[],
            AccessLevel::FullAccess,
            Path::new("/work"),
            harness,
        );

        assert_eq!(plan.decided.len(), 4, "{harness:?}");
        assert!(!plan.decided.contains(&name("Codex GitHub")));
        assert!(plan.codex_apps.is_empty() && plan.app_prefixes.is_empty());
    }
}

#[test]
fn only_a_layer_naming_ensemblr_turns_it_on_and_then_its_settings_tool_always_asks() {
    let everything = ConnectorChoices::new().changed(&ConnectorChange {
        connector: None,
        setting: Some(ConnectorSetting::Allowed),
    });
    let plain = Plan::new(
        &catalog(),
        &[&everything],
        AccessLevel::FullAccess,
        Path::new("/work"),
        Harness::ClaudeCode,
    );
    assert!(!plain.ensemblr);
    assert_eq!(plain.settings(), None);
    assert_eq!(plain.always_ask(), Vec::new());

    let task = set(
        ConnectorChoices::new(),
        "ensemblr",
        ConnectorSetting::Allowed,
    );
    let on = Plan::new(
        &catalog(),
        &[&task, &everything],
        AccessLevel::FullAccess,
        Path::new("/work"),
        Harness::ClaudeCode,
    );
    assert!(on.ensemblr);
    assert_eq!(
        on.settings(),
        Some(json!({"permissions": {"ask": ["mcp__ensemblr__ensemblr_update_app_settings"]}}))
    );
    assert_eq!(
        on.always_ask(),
        [(
            "mcp__ensemblr__ensemblr_update_app_settings".to_owned(),
            name("ensemblr")
        )]
    );
}
