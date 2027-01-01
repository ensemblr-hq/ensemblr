use concierge_core::{
    AccessLevel, ConnectorChange, ConnectorChoices, ConnectorName, ConnectorSetting, Harness,
};
use concierge_protocol::{ConnectorChangeSpec, FailureKind};
use serde_json::json;

use super::{Launched, Plan, Undecided, changed, changes};

fn name(text: &str) -> ConnectorName {
    ConnectorName::new(text).unwrap()
}

#[test]
fn a_servers_tool_is_known_however_a_harness_names_it() {
    for (server, name, tool) in [
        ("ensemblr", "mcp__ensemblr__list", Some("list")),
        ("ensemblr", "mcp__ensemblr_a6b5c4d3e2f1__list", Some("list")),
        ("one-two", "mcp__one-two__list", Some("list")),
        ("one-two", "mcp__one_two__list", Some("list")),
        ("one-two", "mcp__one_two_a6b5c4d3e2f1__list", Some("list")),
        ("ensemblr", "mcp__other__list", None),
        ("ensemblr", "mcp__ensemblr__other__write", None),
        ("ensemblr", "mcp__ensemblr__", None),
        ("ensemblr", "mcp__ensemblr_zzzzzzzzzzzz__list", None),
    ] {
        assert_eq!(super::tool_of(server, name, Harness::Codex), tool, "{name}");
    }
    let another = "mcp__ensemblr_a6b5c4d3e2f1__list";
    for harness in [Harness::ClaudeCode, Harness::Pi, Harness::Muse] {
        assert_eq!(super::tool_of("ensemblr", another, harness), None);
    }
}

#[test]
fn a_call_to_what_nothing_was_decided_about_says_what_it_reaches() {
    let on = |harness| {
        let plan = Plan {
            harness,
            decided: vec![name("linear"), name("Codex Figma")],
            ..Plan::default()
        };
        Launched::new(&plan, "/work".into(), Vec::new()).held_by(harness)
    };
    let server = |text: &str| Some(Undecided::Server(name(text)));
    let read = |server: &str| json!({"server": server, "uri": "file:///x"});
    let none = json!({});

    for harness in [Harness::ClaudeCode, Harness::Codex, Harness::Pi] {
        let launched = on(harness);
        assert_eq!(launched.undecided_by("mcp__linear__list", &none), None);
        assert_eq!(
            launched.undecided_by("mcp__new__list", &none),
            server("new")
        );
        assert_eq!(launched.undecided_by("Bash", &none), None);
    }
    let pi = on(Harness::Pi);
    let tool = "read_mcp_resource";
    assert_eq!(pi.undecided_by(tool, &read("new")), server("new"));
    assert_eq!(pi.undecided_by(tool, &read("linear")), None);
    assert_eq!(pi.undecided_by(tool, &none), Some(Undecided::EveryServer));
    assert_eq!(
        on(Harness::Codex).undecided_by(tool, &read("new")),
        None,
        "only Pi's name a server"
    );
    let app = "mcp__codex_apps__figma.get_file";
    assert_eq!(
        on(Harness::Codex).undecided_by(app, &none),
        Some(Undecided::CodexApp)
    );
}

#[test]
fn a_name_no_connector_can_have_is_an_invalid_request() {
    let failure = changes(vec![ConnectorChangeSpec {
        connector: Some("  ".to_owned()),
        setting: Some(ConnectorSetting::Off),
    }])
    .unwrap_err();

    assert_eq!(failure.kind, FailureKind::InvalidRequest);
}

#[test]
fn replacing_forgets_what_was_said_before_the_changes() {
    let current = ConnectorChoices::only([name("linear")]);
    let change = ConnectorChange {
        connector: Some(name("rea")),
        setting: Some(ConnectorSetting::AskFirst),
    };

    let kept = changed(current.clone(), false, std::slice::from_ref(&change));
    let replaced = changed(current, true, &[change]);

    assert_eq!(kept.others(), Some(ConnectorSetting::Off));
    assert_eq!(replaced.others(), None);
    assert_eq!(replaced.get(&name("linear")), None);
    assert_eq!(replaced.get(&name("rea")), Some(ConnectorSetting::AskFirst));
}

#[test]
fn only_the_tools_of_an_ask_first_connector_ask_first() {
    let plan = Plan {
        ask_first: vec![name("plugin:hm:mailspring")],
        ..Plan::default()
    };
    let launched = Launched::new(&plan, "/work".into(), Vec::new());
    let cases = [
        (
            "mcp__plugin_hm_mailspring__send_draft",
            Some(name("plugin:hm:mailspring")),
        ),
        ("mcp__plugin_hm_mailspring_two__send", None),
        ("Bash", None),
    ];
    for (tool, expected) in cases {
        assert_eq!(launched.asks_first(tool).cloned(), expected, "{tool}");
    }
}

#[test]
fn a_pi_task_matches_the_tools_of_a_dashed_connector_by_pis_name_too() {
    let plan = Plan {
        ask_first: vec![name("brave-search")],
        denied: vec![name("computer-use")],
        ..Plan::default()
    };
    let launched = Launched::new(&plan, "/work".into(), Vec::new());
    let pi = launched.clone().refusing_denied().naming_tools_as_pi();

    assert_eq!(
        pi.asks_first("mcp__brave_search__search"),
        Some(&name("brave-search"))
    );
    assert_eq!(
        pi.asks_first("mcp__brave-search__search"),
        Some(&name("brave-search"))
    );
    assert_eq!(
        pi.turned_off("mcp__computer_use__screenshot"),
        Some(&name("computer-use"))
    );
    assert_eq!(pi.asks_first("mcp__brave_search_two__search"), None);
    // Claude Code's tools keep the dash, so another server's isn't taken
    // for this one's.
    assert_eq!(launched.asks_first("mcp__brave_search__search"), None);
    let codex = launched.refusing_denied();
    assert_eq!(codex.turned_off("mcp__computer_use__screenshot"), None);
    assert_eq!(
        codex.turned_off("mcp__computer-use__screenshot"),
        Some(&name("computer-use"))
    );
}

#[test]
fn a_pi_task_reaches_a_connectors_resources_through_the_server_argument() {
    let plan = Plan {
        ask_first: vec![name("brave-search")],
        denied: vec![name("linear")],
        ..Plan::default()
    };
    let pi = Launched::new(&plan, "/work".into(), Vec::new())
        .refusing_denied()
        .naming_tools_as_pi();
    let read = |server: &str| json!({ "server": server, "uri": "file:///x" });

    assert_eq!(
        pi.turned_off_for_resources("read_mcp_resource", &read(" linear\n")),
        Some(&name("linear"))
    );
    assert_eq!(
        pi.turned_off_for_resources("read_mcp_resource", &read("brave-search")),
        None
    );
    assert_eq!(
        pi.asks_first_for_resources("read_mcp_resource", &read("brave-search")),
        Some(&name("brave-search"))
    );
    assert_eq!(
        pi.asks_first_for_resources("read_mcp_resource", &read("rea")),
        None
    );
    // A listing that names no server reaches every one of them, an
    // Off or Ask first Connector's included.
    for listing in ["list_mcp_resources", "list_mcp_resource_templates"] {
        assert!(pi.turned_off_for_resources(listing, &json!({})).is_some());
        assert!(
            pi.asks_first_for_resources(listing, &json!({"server": ""}))
                .is_some()
        );
        assert!(
            pi.turned_off_for_resources(listing, &json!({"server": "rea"}))
                .is_none()
        );
    }
    assert_eq!(pi.turned_off_for_resources("Bash", &json!({})), None);
}

#[test]
fn only_a_pi_task_reads_resources_through_the_server_argument() {
    let plan = Plan {
        denied: vec![name("linear")],
        ..Plan::default()
    };
    let codex = Launched::new(&plan, "/work".into(), Vec::new()).refusing_denied();

    assert_eq!(
        codex.turned_off_for_resources("read_mcp_resource", &json!({"server": "linear"})),
        None
    );
}

#[test]
fn a_server_new_to_a_claude_follows_its_tasks_layers() {
    use ensemblr_harness::{McpServerConfig, McpServerState, McpServerStatus};

    let reported = |text: &str| McpServerStatus {
        name: text.to_owned(),
        state: McpServerState::Connected,
        error: None,
        error_code: None,
        scope: Some("user".to_owned()),
        source: Some("user".to_owned()),
        config: McpServerConfig::Http {
            url: "https://example.com/".to_owned(),
        },
        tools: Vec::new(),
    };
    let plan = Plan {
        decided: vec![name("plugin:hm:mailspring")],
        ..Plan::default()
    };
    let mut launched = Launched::new(&plan, "/work".into(), Vec::new());
    let automation =
        ConnectorChoices::only([name("plugin:hm:mailspring")]).changed(&ConnectorChange {
            connector: Some(name("rea")),
            setting: Some(ConnectorSetting::AskFirst),
        });

    let new = launched.undecided(&[
        reported("plugin:hm:mailspring"),
        reported("linear"),
        reported("rea"),
    ]);
    let names: Vec<&ConnectorName> = new.iter().map(|(name, _)| name).collect();
    assert_eq!(names, [&name("linear"), &name("rea")]);
    launched.decide(new, &[automation]);

    assert_eq!(
        launched.turned_off("mcp__linear__list_issues"),
        Some(&name("linear"))
    );
    assert_eq!(launched.turned_off("mcp__plugin_hm_mailspring__send"), None);
    assert!(launched.asks_first("mcp__rea__decompile").is_some());
    assert_eq!(launched.undecided(&[reported("linear")]), []);
}

fn codex_app(text: &str, id: &str) -> ensemblr_harness::McpServerStatus {
    use ensemblr_harness::{McpServerConfig, McpServerState, McpServerStatus};

    McpServerStatus {
        name: format!("Codex {text}"),
        state: McpServerState::Connected,
        error: None,
        error_code: None,
        scope: None,
        source: Some("codex".to_owned()),
        config: McpServerConfig::CodexApp {
            ids: if id.is_empty() {
                Vec::new()
            } else {
                vec![id.to_owned()]
            },
            tool_prefixes: vec![format!("mcp__codex_apps__{}.", text.to_lowercase())],
        },
        tools: Vec::new(),
    }
}

fn codex_catalog(apps: &[(&str, &str)]) -> Vec<concierge_store::CatalogEntry> {
    let report: Vec<_> = apps.iter().map(|(text, id)| codex_app(text, id)).collect();
    let reporter = super::Reporter {
        harness: Harness::Codex,
        known: true,
        ..super::Reporter::default()
    };
    super::fold::fold(&[], &report, &reporter, 1).save
}

#[test]
fn a_codex_task_asks_first_for_and_refuses_its_codex_apps_by_their_prefixes() {
    let catalog = codex_catalog(&[("GitHub", "connector_1"), ("Linear", "connector_2")]);
    let layers = ConnectorChoices::new()
        .changed(&ConnectorChange {
            connector: Some(name("Codex GitHub")),
            setting: Some(ConnectorSetting::AskFirst),
        })
        .changed(&ConnectorChange {
            connector: Some(name("Codex Linear")),
            setting: Some(ConnectorSetting::Off),
        });
    let plan = Plan::new(
        &catalog,
        &[&layers],
        AccessLevel::FullAccess,
        std::path::Path::new("/work"),
        Harness::Codex,
    );

    let codex = Launched::new(&plan, "/work".into(), Vec::new()).refusing_denied();

    assert_eq!(codex.reporter.harness, Harness::Codex);
    assert_eq!(
        codex.asks_first("mcp__codex_apps__github.get_issue"),
        Some(&name("Codex GitHub"))
    );
    assert_eq!(
        codex.turned_off("mcp__codex_apps__linear.list_issues"),
        Some(&name("Codex Linear"))
    );
    assert_eq!(
        codex.asks_first("mcp__codex_apps__linear.list_issues"),
        None
    );
    assert_eq!(codex.turned_off("mcp__codex_apps__github.get_issue"), None);
}

#[test]
fn a_codex_app_new_to_a_codex_task_is_decided_by_its_own_prefixes() {
    let task = ConnectorChoices::new().changed(&ConnectorChange {
        connector: Some(name("Codex Figma")),
        setting: Some(ConnectorSetting::Off),
    });
    let plan = Plan::new(
        &[],
        &[&task],
        AccessLevel::FullAccess,
        std::path::Path::new("/work"),
        Harness::Codex,
    );
    let mut launched = Launched::new(&plan, "/work".into(), Vec::new());

    let new = launched.undecided(&[
        codex_app("Figma", "connector_9"),
        // Codex couldn't list its apps: nothing to decide about.
        codex_app("Apps", ""),
    ]);
    assert_eq!(
        new,
        [(
            name("Codex Figma"),
            vec!["mcp__codex_apps__figma.".to_owned()]
        )]
    );
    launched.decide(new, &[task]);

    assert_eq!(
        launched.turned_off("mcp__codex_apps__figma.get_file"),
        Some(&name("Codex Figma"))
    );
    assert_eq!(launched.turned_off("mcp__Codex_Figma__get_file"), None);
    assert_eq!(launched.undecided(&[codex_app("Figma", "connector_9")]), []);
    assert_eq!(
        launched.undecided_by("mcp__codex_apps__figma.get_file", &json!({})),
        None
    );
}
