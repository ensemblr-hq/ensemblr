use concierge_client::{
    ClientError, ConnectorChangeSpec, ConnectorInfo, ConnectorStatus, ConnectorTool,
    ConnectorsReport, Failure, FailureKind, NamedConnectorSetting,
};
use concierge_core::{ConnectorKind, ConnectorSetting};
use ensemblr_lang::Msg;

use super::{
    CODEX_SIGN_IN, COULDNT_CONNECT, ConnectorRow, OFFERED_NONE, PROGRAM_WARNING,
    TOOLS_ONCE_CONNECTED, all_said, allowed_count, change_subject, count_label, empty_tools_note,
    followed, is_unsupported, origin, others_choice, own, title, tools_label, unsaid, warning,
    warns, with_change,
};
use crate::model::connectors::ensemblr::WARNING as ENSEMBLR_WARNING;
use crate::model::diagnostics::status::Tone;

fn info(name: &str, kind: ConnectorKind, effective: ConnectorSetting) -> ConnectorInfo {
    ConnectorInfo {
        name: name.to_owned(),
        kind,
        status: ConnectorStatus::Connected,
        error: None,
        location: None,
        tools: Vec::new(),
        default: ConnectorSetting::Allowed,
        inherited: ConnectorSetting::Allowed,
        effective,
        seen: 1,
    }
}

fn tool(name: &str) -> ConnectorTool {
    ConnectorTool {
        name: name.to_owned(),
        description: None,
        read_only: false,
        destructive: false,
    }
}

fn change(connector: Option<&str>, setting: Option<ConnectorSetting>) -> ConnectorChangeSpec {
    ConnectorChangeSpec {
        connector: connector.map(str::to_owned),
        setting,
    }
}

/// A Task's report: Slack follows the default, mailspring is Off for the
/// Task itself.
fn task_report() -> ConnectorsReport {
    ConnectorsReport {
        connectors: vec![
            info(
                "claude.ai Slack",
                ConnectorKind::OnlineService,
                ConnectorSetting::Allowed,
            ),
            info(
                "plugin:office:mailspring",
                ConnectorKind::AppOnThisComputer,
                ConnectorSetting::Off,
            ),
        ],
        named: vec![NamedConnectorSetting {
            name: "plugin:office:mailspring".to_owned(),
            setting: ConnectorSetting::Off,
        }],
        others: None,
        ensemblr: None,
    }
}

#[test]
fn a_row_names_the_connector_without_where_it_comes_from_and_says_that_quieter() {
    assert_eq!(title("plugin:office:mailspring"), "mailspring");
    assert_eq!(title("claude.ai Slack"), "Slack");
    assert_eq!(title("Codex GitHub"), "GitHub");
    assert_eq!(title("linear"), "linear");
    assert_eq!(
        origin("plugin:office:mailspring").as_deref(),
        Some("office plugin")
    );
    assert_eq!(origin("claude.ai Slack").as_deref(), Some("claude.ai"));
    assert_eq!(origin("Codex GitHub").as_deref(), Some("Codex"));
    assert_eq!(origin("linear"), None);
}

#[test]
fn a_codex_app_that_needs_signing_in_says_to_sign_in_to_codex() {
    let signed_out = ConnectorInfo {
        status: ConnectorStatus::NeedsSignIn,
        ..info(
            "Codex GitHub",
            ConnectorKind::OnlineService,
            ConnectorSetting::Allowed,
        )
    };

    let status = ConnectorRow::of(&signed_out).status;

    assert_eq!(status.word, "Needs sign-in");
    assert_eq!(status.reason.as_deref(), Some(CODEX_SIGN_IN.get()));
}

#[test]
fn a_codex_app_that_is_turned_off_says_it_is_off_in_codex() {
    let disabled = ConnectorInfo {
        status: ConnectorStatus::Disabled,
        ..info(
            "Codex GitHub",
            ConnectorKind::OnlineService,
            ConnectorSetting::Allowed,
        )
    };

    assert_eq!(
        ConnectorRow::of(&disabled).status.word,
        "Turned off in Codex"
    );
}

#[test]
fn a_row_says_how_the_connector_did_the_last_time_claude_loaded_it() {
    let failed = ConnectorInfo {
        status: ConnectorStatus::Failed,
        error: Some("answered 502".to_owned()),
        ..info(
            "plugin:office:n8n-mcp",
            ConnectorKind::OnlineService,
            ConnectorSetting::Allowed,
        )
    };
    let row = ConnectorRow::of(&failed);
    assert_eq!(row.status.word, "Didn't start");
    assert_eq!(row.status.tone, Tone::Warning);
    assert_eq!(
        row.status.reason.as_deref(),
        Some(COULDNT_CONNECT.get()),
        "the row leads with what happens next; the raw error is its tooltip"
    );
    assert_eq!(row.tools, None, "it never connected, so there are none");

    let signed_out = ConnectorInfo {
        status: ConnectorStatus::NeedsSignIn,
        ..failed.clone()
    };
    assert_eq!(ConnectorRow::of(&signed_out).status.word, "Needs sign-in");
    let disabled = ConnectorInfo {
        status: ConnectorStatus::Disabled,
        ..failed
    };
    let row = ConnectorRow::of(&disabled);
    assert_eq!(row.status.word, "Turned off in Claude Code");
    assert_eq!(row.status.tone, Tone::Muted);
}

#[test]
fn a_row_counts_the_tools_and_says_where_the_connector_is() {
    let program = ConnectorInfo {
        location: Some("npx -y @modelcontextprotocol/server-filesystem ~".to_owned()),
        tools: vec![tool("read_file")],
        ..info(
            "filesystem",
            ConnectorKind::ProgramOnThisComputer,
            ConnectorSetting::Allowed,
        )
    };
    let row = ConnectorRow::of(&program);
    assert_eq!(row.tools.as_deref(), Some("1 tool"));
    assert_eq!(
        row.location.as_deref(),
        Some("Runs `npx -y @modelcontextprotocol/server-filesystem ~`")
    );
    let service = ConnectorInfo {
        location: Some("https://mcp.linear.app/mcp".to_owned()),
        tools: vec![tool("a"), tool("b")],
        ..info(
            "linear",
            ConnectorKind::OnlineService,
            ConnectorSetting::Allowed,
        )
    };
    let row = ConnectorRow::of(&service);
    assert_eq!(row.tools.as_deref(), Some("2 tools"));
    assert_eq!(
        row.location.as_deref(),
        Some("At `https://mcp.linear.app/mcp`")
    );
    let bare = info(
        "claude.ai Slack",
        ConnectorKind::OnlineService,
        ConnectorSetting::Allowed,
    );
    assert_eq!(ConnectorRow::of(&bare).tools.as_deref(), Some("No tools"));
}

#[test]
fn only_a_program_on_this_computer_that_isnt_off_warns() {
    assert!(warns(
        ConnectorKind::ProgramOnThisComputer,
        ConnectorSetting::AskFirst
    ));
    assert!(!warns(
        ConnectorKind::ProgramOnThisComputer,
        ConnectorSetting::Off
    ));
    assert!(!warns(
        ConnectorKind::AppOnThisComputer,
        ConnectorSetting::Allowed
    ));
}

#[test]
fn default_comes_to_what_the_task_gets_unless_the_task_names_the_connector() {
    let report = task_report();
    let [slack, mailspring] = [&report.connectors[0], &report.connectors[1]];

    assert_eq!(own(&report, &slack.name), None);
    assert_eq!(followed(&report, slack), ConnectorSetting::Allowed);
    assert_eq!(own(&report, &mailspring.name), Some(ConnectorSetting::Off));
    // The Task names it, so the defaults stand in for the layer below.
    assert_eq!(followed(&report, mailspring), ConnectorSetting::Allowed);

    let limited = ConnectorsReport {
        others: Some(ConnectorSetting::AskFirst),
        ..report.clone()
    };
    assert_eq!(followed(&limited, mailspring), ConnectorSetting::AskFirst);
}

#[test]
fn the_header_counts_the_connectors_the_task_gets() {
    let report = task_report();
    assert_eq!(allowed_count(&report), 1);

    // One Claude Code turned off doesn't load, whatever Concierge says.
    let mut turned_off = report.clone();
    turned_off.connectors[0].status = ConnectorStatus::Disabled;
    assert_eq!(allowed_count(&turned_off), 0);

    assert_eq!(count_label(1), "1 Connector");
    assert_eq!(count_label(3), "3 Connectors");
    assert_eq!(count_label(0), "No Connectors");
}

#[test]
fn a_change_for_a_scope_names_the_connector_and_works_out_what_the_task_gets() {
    let report = task_report();

    let asked = with_change(
        &report,
        &change(Some("claude.ai Slack"), Some(ConnectorSetting::AskFirst)),
        false,
    );
    assert_eq!(asked.connectors[0].effective, ConnectorSetting::AskFirst);
    assert_eq!(
        asked
            .named
            .iter()
            .map(|n| n.name.as_str())
            .collect::<Vec<_>>(),
        ["claude.ai Slack", "plugin:office:mailspring"]
    );

    let followed = with_change(
        &report,
        &change(Some("plugin:office:mailspring"), None),
        false,
    );
    assert_eq!(followed.named.len(), 0);
    assert_eq!(followed.connectors[1].effective, ConnectorSetting::Allowed);

    let limited = with_change(&report, &change(None, Some(ConnectorSetting::Off)), false);
    assert_eq!(limited.others, Some(ConnectorSetting::Off));
    assert_eq!(limited.connectors[0].effective, ConnectorSetting::Off);
    assert_eq!(limited.connectors[1].effective, ConnectorSetting::Off);
}

#[test]
fn a_change_to_the_defaults_is_every_tasks_default() {
    let report = ConnectorsReport {
        connectors: vec![info(
            "linear",
            ConnectorKind::OnlineService,
            ConnectorSetting::Allowed,
        )],
        named: Vec::new(),
        others: None,
        ensemblr: None,
    };

    let off = with_change(
        &report,
        &change(Some("linear"), Some(ConnectorSetting::Off)),
        true,
    );
    assert_eq!(off.connectors[0].default, ConnectorSetting::Off);
    assert_eq!(off.connectors[0].effective, ConnectorSetting::Off);
    let back = with_change(&off, &change(Some("linear"), None), true);
    assert_eq!(back.connectors[0].default, ConnectorSetting::Allowed);
}

#[test]
fn a_new_automation_starts_from_what_its_project_gives_and_sends_everything_it_says() {
    // The Project turns mailspring off; a new Automation in it says nothing
    // yet, so mailspring follows the Project.
    let fresh = unsaid(task_report());
    assert_eq!(fresh.named.len(), 0);
    assert_eq!(fresh.connectors[1].effective, ConnectorSetting::Off);
    assert_eq!(fresh.connectors[1].inherited, ConnectorSetting::Off);
    assert_eq!(
        followed(&fresh, &fresh.connectors[1]),
        ConnectorSetting::Off
    );
    assert_eq!(all_said(&fresh).len(), 0);

    let chosen = with_change(
        &with_change(
            &fresh,
            &change(Some("claude.ai Slack"), Some(ConnectorSetting::Allowed)),
            false,
        ),
        &change(None, Some(ConnectorSetting::Off)),
        false,
    );
    assert_eq!(
        all_said(&chosen),
        [
            change(Some("claude.ai Slack"), Some(ConnectorSetting::Allowed)),
            change(None, Some(ConnectorSetting::Off)),
        ]
    );
}

#[test]
fn a_refusal_names_what_it_was_about() {
    assert_eq!(
        change_subject(&change(Some("plugin:office:mailspring"), None)),
        "mailspring"
    );
    assert_eq!(change_subject(&change(None, None)), "Other Connectors");
}

#[test]
fn a_daemon_that_doesnt_know_connectors_is_told_apart() {
    let unsupported = ClientError::Daemon(Failure {
        sign_in: None,
        kind: FailureKind::Unsupported,
        message: "unknown request".to_owned(),
    });
    assert!(is_unsupported(&unsupported));
    assert!(!is_unsupported(&ClientError::Disconnected));
}

/// A Task's report with the Ensemblr Connector, which the Project allows,
/// beside a Connector that follows the default.
fn ensemblr_report() -> ConnectorsReport {
    ConnectorsReport {
        connectors: vec![
            info(
                "ensemblr",
                ConnectorKind::AppOnThisComputer,
                ConnectorSetting::Allowed,
            ),
            info(
                "claude.ai Slack",
                ConnectorKind::OnlineService,
                ConnectorSetting::Allowed,
            ),
        ],
        named: Vec::new(),
        others: None,
        ensemblr: None,
    }
}

#[test]
fn a_scopes_others_never_reaches_the_ensemblr_connector() {
    let report = ensemblr_report();

    let limited = with_change(&report, &change(None, Some(ConnectorSetting::Off)), false);

    assert_eq!(limited.connectors[0].effective, ConnectorSetting::Allowed);
    assert_eq!(limited.connectors[1].effective, ConnectorSetting::Off);
    assert_eq!(
        followed(&limited, &limited.connectors[0]),
        ConnectorSetting::Allowed
    );
    // Its own name still decides it.
    let named = with_change(
        &limited,
        &change(Some("ensemblr"), Some(ConnectorSetting::AskFirst)),
        false,
    );
    assert_eq!(named.connectors[0].effective, ConnectorSetting::AskFirst);
}

#[test]
fn the_ensemblr_connector_is_named_ensemblr_bridge_and_warns_unless_off() {
    let ensemblr = info(
        "ensemblr",
        ConnectorKind::AppOnThisComputer,
        ConnectorSetting::Off,
    );
    assert_eq!(title("ensemblr"), "Ensemblr Bridge");
    assert_eq!(ConnectorRow::of(&ensemblr).title, "Ensemblr Bridge");
    assert_eq!(
        warning(&ensemblr, ConnectorSetting::AskFirst),
        Some(ENSEMBLR_WARNING.get())
    );
    assert_eq!(warning(&ensemblr, ConnectorSetting::Off), None);
    let program = info(
        "filesystem",
        ConnectorKind::ProgramOnThisComputer,
        ConnectorSetting::Allowed,
    );
    assert_eq!(
        warning(&program, ConnectorSetting::Allowed),
        Some(PROGRAM_WARNING.get())
    );
}

#[test]
fn other_connectors_shows_a_setting_only_the_cli_makes_as_a_third_choice() {
    assert_eq!(others_choice(None), (0, None));
    assert_eq!(others_choice(Some(ConnectorSetting::Off)), (1, None));
    assert_eq!(
        others_choice(Some(ConnectorSetting::AskFirst)),
        (2, Some(ConnectorSetting::AskFirst))
    );
    assert_eq!(
        others_choice(Some(ConnectorSetting::Allowed)),
        (2, Some(ConnectorSetting::Allowed))
    );
}

#[test]
fn only_a_connected_connector_without_tools_says_that_it_offered_none() {
    for (status, note) in [
        (ConnectorStatus::Connected, OFFERED_NONE),
        (ConnectorStatus::NeedsSignIn, TOOLS_ONCE_CONNECTED),
        (ConnectorStatus::Failed, TOOLS_ONCE_CONNECTED),
        (ConnectorStatus::Starting, TOOLS_ONCE_CONNECTED),
        (ConnectorStatus::Disabled, TOOLS_ONCE_CONNECTED),
    ] {
        let connector = ConnectorInfo {
            status,
            ..info(
                "linear",
                ConnectorKind::OnlineService,
                ConnectorSetting::Allowed,
            )
        };

        assert_eq!(
            empty_tools_note(&connector).map(Msg::get),
            Some(note.get()),
            "{status:?}"
        );
    }
}

#[test]
fn a_connector_that_kept_its_tools_shows_them_and_their_number_while_down() {
    let failed = ConnectorInfo {
        status: ConnectorStatus::Failed,
        tools: vec![ConnectorTool {
            name: "list_issues".to_owned(),
            description: None,
            read_only: true,
            destructive: false,
        }],
        ..info(
            "linear",
            ConnectorKind::OnlineService,
            ConnectorSetting::Allowed,
        )
    };

    assert!(empty_tools_note(&failed).is_none());
    assert_eq!(tools_label(&failed).as_deref(), Some("1 tool"));
}
