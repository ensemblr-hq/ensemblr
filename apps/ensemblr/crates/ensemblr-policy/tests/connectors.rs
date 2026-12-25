//! The gate's Connector step (ADR 0145): Off refuses a server's tools and
//! its resources in every mode, Ask first asks (or refuses while AFK is
//! on), and Allowed, which keeps no rule, passes.

use std::path::Path;
use std::sync::LazyLock;

use ensemblr_core::HarnessId;
use ensemblr_core::connector::{ConnectorRule, ConnectorSetting};
use ensemblr_core::permission::{PermissionMode, RefuseReason};
use ensemblr_core::queue::QueueSettings;
use ensemblr_policy::{Call, Gate, Moment, Role, Spelling, gate};
use serde_json::{Value, json};

fn rules() -> Vec<ConnectorRule> {
    vec![
        ConnectorRule {
            server: "github".to_owned(),
            prefix: "mcp__github__".to_owned(),
            setting: ConnectorSetting::Off,
        },
        ConnectorRule {
            server: "linear".to_owned(),
            prefix: "mcp__linear__".to_owned(),
            setting: ConnectorSetting::AskFirst,
        },
    ]
}

/// The compute queue as a Machine has it unless its user says otherwise.
static QUEUE: LazyLock<QueueSettings> = LazyLock::new(QueueSettings::default);

/// A moment with the Connector rules `rules` and no mode on.
fn moment(rules: &[ConnectorRule]) -> Moment<'_> {
    Moment {
        stopped: false,
        plan: false,
        afk: false,
        mode: PermissionMode::WorkspaceTrusted,
        role: Role::Root,
        harness: HarnessId::ClaudeCode,
        spelling: Spelling::Mcp,
        trusted: &[],
        queue: &QUEUE,
        linked: &[],
        worktree: Path::new("/home/u/proj"),
        root: None,
        connectors: rules,
        annotated: &[],
    }
}

fn judge(moment: &Moment<'_>, tool: &str, input: &Value) -> Gate {
    gate(
        moment,
        &Call {
            tool,
            input,
            sub_agent: false,
        },
    )
}

#[test]
fn an_off_connectors_tools_are_refused_naming_it() {
    let rules = rules();
    let none = json!({});
    for at in [
        moment(&rules),
        Moment {
            plan: true,
            ..moment(&rules)
        },
        Moment {
            mode: PermissionMode::ReadOnly,
            ..moment(&rules)
        },
    ] {
        let Gate::Refuse(refusal) = judge(&at, "mcp__github__get_pr", &none) else {
            panic!("an Off Connector's tool passed");
        };
        assert_eq!(refusal.code, RefuseReason::ConnectorOff);
        assert!(refusal.message.contains("`github`"), "{}", refusal.message);
    }
}

#[test]
fn an_off_connectors_resources_are_refused() {
    let rules = rules();
    let read = json!({"server": "github", "uri": "repo://a"});
    let Gate::Refuse(refusal) = judge(&moment(&rules), "ReadMcpResourceTool", &read) else {
        panic!("an Off Connector's resource read passed");
    };
    assert_eq!(refusal.code, RefuseReason::ConnectorOff);
    let other = json!({"server": "notes", "uri": "n://a"});
    assert_eq!(
        judge(&moment(&rules), "ReadMcpResourceTool", &other),
        Gate::Pass
    );
}

#[test]
fn a_listing_of_every_servers_resources_is_held_back_by_the_strictest_rule() {
    let every = json!({});
    let rules = rules();
    let Gate::Refuse(refusal) = judge(&moment(&rules), "ListMcpResourcesTool", &every) else {
        panic!("an Off Connector's resources were listed with every server's");
    };
    assert_eq!(refusal.code, RefuseReason::ConnectorOff);

    let ask_first: Vec<ConnectorRule> = rules
        .into_iter()
        .filter(|rule| rule.setting == ConnectorSetting::AskFirst)
        .collect();
    assert_eq!(
        judge(&moment(&ask_first), "ListMcpResourcesTool", &every),
        Gate::AskFirst {
            server: "linear".to_owned()
        }
    );
    assert_eq!(
        judge(&moment(&[]), "ListMcpResourcesTool", &every),
        Gate::Pass
    );
    // Naming a server it holds back nothing of passes.
    let notes = json!({"server": "notes"});
    assert_eq!(
        judge(&moment(&ask_first), "ListMcpResourcesTool", &notes),
        Gate::Pass
    );
}

#[test]
fn an_ask_first_connectors_tools_ask_the_user() {
    let rules = rules();
    assert_eq!(
        judge(&moment(&rules), "mcp__linear__create_issue", &json!({})),
        Gate::AskFirst {
            server: "linear".to_owned()
        }
    );
}

#[test]
fn an_ask_first_connector_is_refused_while_afk_is_on() {
    let rules = rules();
    let afk = Moment {
        afk: true,
        ..moment(&rules)
    };
    let Gate::Refuse(refusal) = judge(&afk, "mcp__linear__create_issue", &json!({})) else {
        panic!("an Ask first call waited while AFK was on");
    };
    assert_eq!(refusal.code, RefuseReason::Afk);
}

#[test]
fn an_allowed_connector_and_other_tools_pass() {
    let rules = rules();
    assert_eq!(
        judge(&moment(&rules), "mcp__notes__search", &json!({})),
        Gate::Pass
    );
    assert_eq!(
        judge(&moment(&rules), "Read", &json!({"file_path": "a"})),
        Gate::Pass
    );
}

#[test]
fn ensemblrs_own_control_tools_pass_whatever_the_connectors() {
    let rules = vec![ConnectorRule {
        server: "ensemblr".to_owned(),
        prefix: "mcp__ensemblr__".to_owned(),
        setting: ConnectorSetting::Off,
    }];
    assert_eq!(
        judge(
            &moment(&rules),
            "mcp__ensemblr__ensemblr_get_workspace_status",
            &json!({})
        ),
        Gate::Pass
    );
}

#[test]
fn plan_mode_still_refuses_an_ask_first_tool_it_cant_vouch_for() {
    let rules = rules();
    let plan = Moment {
        plan: true,
        harness: HarnessId::Fake,
        ..moment(&rules)
    };
    let Gate::Refuse(refusal) = judge(&plan, "mcp__linear__create_issue", &json!({})) else {
        panic!("Plan Mode let an unvouched tool ask");
    };
    assert_eq!(refusal.code, RefuseReason::Unvouched);
}

#[test]
fn kaneo_connector_rules_do_not_hide_native_control_tools() {
    let rules = [ConnectorRule {
        server: "kaneo".to_owned(),
        prefix: "mcp__kaneo__".to_owned(),
        setting: ConnectorSetting::Off,
    }];
    for tool in [
        "ensemblr_kaneo_list_issues",
        "ensemblr_kaneo_get_issue",
        "ensemblr_kaneo_get_metadata",
        "ensemblr_kaneo_create_comment",
        "ensemblr_kaneo_create_issue",
        "ensemblr_kaneo_update_issue",
    ] {
        assert_eq!(
            judge(
                &moment(&rules),
                &format!("mcp__ensemblr__{tool}"),
                &json!({})
            ),
            Gate::Pass
        );
    }
    assert!(matches!(
        judge(&moment(&rules), "mcp__kaneo__list_issues", &json!({})),
        Gate::Refuse(_)
    ));
}
