use clap::Parser;
use concierge_client::{
    ConnectorInfo, ConnectorScope, ConnectorStatus, ConnectorTool, ConnectorsReport,
    NamedConnectorSetting,
};
use concierge_core::{ConnectorKind, ConnectorSetting, TaskId};

use super::{
    ConnectorsArgs, ConnectorsCommand, Target, entry, limit_to, listing, parse_words, pick_name,
    status_words, when_it_applies,
};

#[derive(Debug, Parser)]
struct Wrapper {
    #[command(flatten)]
    connectors: ConnectorsArgs,
}

fn parse(arguments: &[&str]) -> Result<Wrapper, clap::Error> {
    Wrapper::try_parse_from(std::iter::once("connectors").chain(arguments.iter().copied()))
}

fn info(name: &str, kind: ConnectorKind) -> ConnectorInfo {
    ConnectorInfo {
        name: name.to_owned(),
        kind,
        status: ConnectorStatus::Connected,
        error: None,
        location: None,
        tools: vec![
            ConnectorTool {
                name: "list_threads".to_owned(),
                description: Some("List threads\nmore".to_owned()),
                read_only: true,
                destructive: false,
            },
            ConnectorTool {
                name: "trash".to_owned(),
                description: None,
                read_only: false,
                destructive: true,
            },
        ],
        default: ConnectorSetting::Allowed,
        inherited: ConnectorSetting::Allowed,
        effective: ConnectorSetting::Allowed,
        seen: 1,
    }
}

fn catalog() -> ConnectorsReport {
    ConnectorsReport {
        connectors: vec![
            info("plugin:hm:mailspring", ConnectorKind::ProgramOnThisComputer),
            info("claude.ai Slack", ConnectorKind::OnlineService),
            info("plugin:other:Slack", ConnectorKind::OnlineService),
        ],
        named: Vec::new(),
        others: None,
        ensemblr: None,
    }
}

fn picked_as(typed: &str, unseen: bool) -> Result<(String, bool), String> {
    pick_name(&catalog(), typed, unseen)
        .map(|picked| (picked.name, picked.known))
        .map_err(|error| error.to_string())
}

fn picked(typed: &str) -> Result<(String, bool), String> {
    picked_as(typed, false)
}

#[test]
fn a_scope_flag_before_or_after_set_names_the_same_scope() {
    let before = parse(&["--task", "ab12", "set", "mailspring", "off"]).unwrap();
    let after = parse(&["set", "mailspring", "off", "--task", "ab12"]).unwrap();

    let Some(ConnectorsCommand::Set(after_set)) = after.connectors.command else {
        panic!("not a set");
    };
    assert!(after_set.scope.task.is_some());
    assert!(before.connectors.scope.task.is_some());
}

#[test]
fn a_scope_given_twice_around_set_is_refused() {
    let parsed = parse(&["--task", "ab12", "set", "x", "off", "--task", "cd34"]).unwrap();
    let Some(ConnectorsCommand::Set(set)) = parsed.connectors.command else {
        panic!("not a set");
    };

    assert!(parsed.connectors.scope.merge(set.scope).is_err());
}

#[test]
fn two_scopes_conflict() {
    assert!(parse(&["--task", "ab12", "--project", "Home"]).is_err());
    assert!(
        parse(&[
            "set",
            "x",
            "off",
            "--task",
            "ab12",
            "--automation",
            "digest"
        ])
        .is_err()
    );
}

#[test]
fn set_needs_something_to_set() {
    assert!(parse(&["set"]).is_err());
    assert!(parse(&["set", "--others", "off"]).is_ok());
}

#[test]
fn set_words_are_a_name_and_a_setting_or_just_a_setting_for_others() {
    let words = |text: &[&str]| text.iter().map(ToString::to_string).collect::<Vec<_>>();

    assert_eq!(
        parse_words(&words(&["mailspring", "ask"]), false).unwrap(),
        (
            Target::Named("mailspring".to_owned()),
            Some(ConnectorSetting::AskFirst)
        )
    );
    assert_eq!(
        parse_words(&words(&["Off"]), true).unwrap(),
        (Target::Others, Some(ConnectorSetting::Off))
    );
    assert_eq!(
        parse_words(&words(&["default"]), true).unwrap(),
        (Target::Others, None)
    );
    assert_eq!(
        parse_words(&words(&["x", "ask-first"]), false).unwrap().1,
        Some(ConnectorSetting::AskFirst)
    );
    assert!(parse_words(&words(&["mailspring"]), false).is_err());
    assert!(parse_words(&words(&["mailspring", "off"]), true).is_err());
    assert!(parse_words(&words(&["mailspring", "sometimes"]), false).is_err());
}

#[test]
fn a_whole_name_picks_that_connector_even_when_its_title_is_shared() {
    assert_eq!(
        picked("claude.ai Slack"),
        Ok(("claude.ai Slack".to_owned(), true))
    );
}

#[test]
fn a_title_picks_the_connector_in_any_case() {
    assert_eq!(
        picked("Mailspring"),
        Ok(("plugin:hm:mailspring".to_owned(), true))
    );
    assert_eq!(
        picked("CLAUDE.AI SLACK"),
        Ok(("claude.ai Slack".to_owned(), true))
    );
}

#[test]
fn a_title_two_connectors_share_is_ambiguous_and_lists_them() {
    let error = picked("slack").unwrap_err();

    assert!(error.contains("2 Connectors match slack"), "{error}");
    assert!(error.contains("claude.ai Slack"), "{error}");
    assert!(error.contains("plugin:other:Slack"), "{error}");
}

#[test]
fn a_name_nothing_matches_is_taken_as_unseen_only_when_asked() {
    assert_eq!(
        picked_as("plugin:hm:ledger", true),
        Ok(("plugin:hm:ledger".to_owned(), false))
    );
    let error = picked("plugin:hm:ledger").unwrap_err();
    assert!(
        error.contains("this computer has no Connector called plugin:hm:ledger"),
        "{error}"
    );
    assert!(error.contains("--unseen"), "{error}");
}

#[test]
fn a_typo_is_refused_with_the_closest_titles() {
    let error = picked("mailsprng").unwrap_err();

    assert!(
        error.contains("did you mean mailspring (plugin:hm:mailspring)?"),
        "{error}"
    );
    assert!(!error.contains("Slack"), "{error}");

    let far = picked("zzzzzzzz").unwrap_err();
    assert!(!far.contains("did you mean"), "{far}");
}

#[test]
fn set_takes_unseen_for_a_name_but_not_with_others() {
    assert!(parse(&["set", "plugin:hm:ledger", "off", "--unseen"]).is_ok());
    assert!(parse(&["set", "--others", "off", "--unseen"]).is_err());
}

#[test]
fn a_change_for_a_task_says_which_changes_stop_its_agent_and_which_wait() {
    let task: TaskId = "00000000-0000-0000-0000-000000000007".parse().unwrap();

    assert_eq!(
        when_it_applies(ConnectorScope::Task { task }, "Claude"),
        "Opening Connectors up waits for the turn to end; any other change stops Claude in this \
         Task at once. Your next message starts it again."
    );
    assert_eq!(
        when_it_applies(ConnectorScope::Task { task }, "Codex"),
        "Opening Connectors up waits for the turn to end; any other change stops Codex in this \
         Task at once. Your next message starts it again."
    );
    assert_eq!(
        when_it_applies(ConnectorScope::Defaults, "Claude"),
        "A Task's agent takes it the next time it starts."
    );
}

#[test]
fn a_codex_app_that_is_turned_off_says_it_is_off_in_codex() {
    let mut app = info("Codex GitHub", ConnectorKind::OnlineService);
    app.status = ConnectorStatus::Disabled;
    let mut own = info("filesystem", ConnectorKind::ProgramOnThisComputer);
    own.status = ConnectorStatus::Disabled;

    assert_eq!(status_words(&app), "turned off in Codex");
    assert_eq!(status_words(&own), "turned off in Claude Code");
}

#[test]
fn a_scope_shows_what_the_layers_below_give_not_the_global_default() {
    let task: TaskId = "00000000-0000-0000-0000-000000000007".parse().unwrap();
    let mut report = catalog();
    // The defaults allow mailspring, but the Task's Project turned it off.
    report.connectors[0].inherited = ConnectorSetting::Off;
    report.connectors[0].effective = ConnectorSetting::Off;

    let task_view = listing(&report, ConnectorScope::Task { task }, false);
    let defaults_view = listing(&report, ConnectorScope::Defaults, false);

    assert!(
        task_view.contains("mailspring  (plugin:hm:mailspring)\n  Program on this computer, connected, 2 tools\n  Without a choice here: Off\n  Task says: nothing\n  This Task gets: Off\n"),
        "{task_view}"
    );
    assert!(!task_view.contains("Default:"), "{task_view}");
    assert!(
        !defaults_view.contains("Without a choice here"),
        "{defaults_view}"
    );
    assert!(
        defaults_view.contains("  Setting: Off\n"),
        "{defaults_view}"
    );
}

#[test]
fn a_name_no_connector_can_have_is_refused() {
    let error = picked("   ").unwrap_err();

    assert!(error.contains("isn't a Connector's name"), "{error}");
}

#[test]
fn the_list_shows_title_name_kind_status_and_tool_count() {
    let mut report = catalog();
    report.connectors[1].status = ConnectorStatus::NeedsSignIn;
    report.connectors[2].status = ConnectorStatus::Failed;
    report.connectors[2].error = Some("answered 502".to_owned());

    let shown = listing(&report, ConnectorScope::Defaults, false);

    assert!(
        shown.contains(
            "mailspring  (plugin:hm:mailspring)\n  Program on this computer, connected, 2 tools\n"
        ),
        "{shown}"
    );
    assert!(
        shown.contains("Online service, needs sign-in, 2 tools"),
        "{shown}"
    );
    assert!(
        shown.contains("Online service, failed: answered 502, 2 tools"),
        "{shown}"
    );
    assert!(!shown.contains("list_threads"), "{shown}");
}

#[test]
fn a_program_on_this_computer_carries_the_warning_unless_it_is_off() {
    let mut report = catalog();
    let allowed = listing(&report, ConnectorScope::Defaults, false);
    report.connectors[0].default = ConnectorSetting::Off;
    report.connectors[0].effective = ConnectorSetting::Off;
    let off = listing(&report, ConnectorScope::Defaults, false);

    assert_eq!(
        allowed
            .matches("Runs on this computer with your permissions")
            .count(),
        1,
        "{allowed}"
    );
    assert!(
        allowed.contains("Tasks at any Access level can use it to reach your files."),
        "{allowed}"
    );
    assert!(!off.contains("Runs on this computer"), "{off}");
}

#[test]
fn tools_are_listed_with_what_they_may_do_when_asked_for() {
    let shown = listing(&catalog(), ConnectorScope::Defaults, true);

    assert!(
        shown.contains("    list_threads [reads only]  List threads\n"),
        "{shown}"
    );
    assert!(
        shown.contains("    trash [may destroy something]\n"),
        "{shown}"
    );
}

#[test]
fn a_scope_shows_what_it_says_by_name_for_the_rest_and_what_a_task_gets() {
    let task: TaskId = "00000000-0000-0000-0000-000000000007".parse().unwrap();
    let mut report = catalog();
    report.named = vec![
        NamedConnectorSetting {
            name: "plugin:hm:mailspring".to_owned(),
            setting: ConnectorSetting::AskFirst,
        },
        NamedConnectorSetting {
            name: "plugin:hm:ledger".to_owned(),
            setting: ConnectorSetting::Off,
        },
    ];
    report.others = Some(ConnectorSetting::Off);
    report.connectors[0].effective = ConnectorSetting::AskFirst;
    report.connectors[1].effective = ConnectorSetting::Off;

    let shown = listing(&report, ConnectorScope::Task { task }, false);

    assert!(shown.contains("  Task says: Ask first\n"), "{shown}");
    assert!(shown.contains("  This Task gets: Ask first\n"), "{shown}");
    assert!(
        shown.contains("  Task says: Off, as for every Connector it doesn't name\n"),
        "{shown}"
    );
    assert!(
        shown.contains(
            "The Task also names Connectors this computer hasn't seen:\n  plugin:hm:ledger: Off\n"
        ),
        "{shown}"
    );
    assert!(
        shown.contains("The Task says about Connectors it doesn't name: Off\n"),
        "{shown}"
    );
}

#[test]
fn no_connectors_says_when_concierge_learns_them() {
    let shown = listing(
        &ConnectorsReport::default(),
        ConnectorScope::Defaults,
        false,
    );

    assert!(
        shown.starts_with("No Connectors yet. Concierge lists the MCP servers Claude Code loads once a Task has started, and the apps of your Codex account once Codex reports them."),
        "{shown}"
    );
}

#[test]
fn a_change_is_shown_as_the_connector_it_made_or_as_a_line_for_a_name_unseen() {
    let mut report = catalog();
    report.connectors[0].effective = ConnectorSetting::Off;
    report.named = vec![NamedConnectorSetting {
        name: "plugin:hm:ledger".to_owned(),
        setting: ConnectorSetting::AskFirst,
    }];
    report.others = Some(ConnectorSetting::Off);
    let scope = ConnectorScope::Defaults;

    let known = entry(
        &report,
        scope,
        &Target::Named("plugin:hm:mailspring".to_owned()),
    );
    let unseen = entry(
        &report,
        scope,
        &Target::Named("plugin:hm:ledger".to_owned()),
    );
    let forgotten = entry(&report, scope, &Target::Named("plugin:hm:other".to_owned()));
    let others = entry(&report, scope, &Target::Others);

    assert!(known.contains("Setting: Off\n"), "{known}");
    assert_eq!(unseen, "plugin:hm:ledger: Ask first\n");
    assert_eq!(forgotten, "plugin:hm:other: follows the default\n");
    assert_eq!(others, "Connectors not named: Off\n");
}

#[test]
fn limiting_an_automation_allows_the_named_connectors_and_turns_the_rest_off() {
    let changes = limit_to(&["a".to_owned(), "b".to_owned()]);

    assert_eq!(changes.len(), 3);
    assert_eq!(changes[0].connector.as_deref(), Some("a"));
    assert_eq!(changes[1].setting, Some(ConnectorSetting::Allowed));
    assert_eq!(changes[2].connector, None);
    assert_eq!(changes[2].setting, Some(ConnectorSetting::Off));
}

#[test]
fn a_connectors_name_matches_in_any_case_outside_ascii() {
    let catalog = ConnectorsReport {
        connectors: vec![
            info("claude.ai Ärger", ConnectorKind::OnlineService),
            info("claude.ai ΟΣ", ConnectorKind::OnlineService),
            info("claude.ai Straße", ConnectorKind::OnlineService),
        ],
        ..catalog()
    };
    let greek = pick_name(&catalog, "οσ", false).unwrap();
    assert_eq!(greek.name, "claude.ai ΟΣ");
    let sharp = pick_name(&catalog, "STRAẞE", false).unwrap();
    assert_eq!(sharp.name, "claude.ai Straße");

    let picked = pick_name(&catalog, "ärger", false).unwrap();

    assert_eq!(picked.name, "claude.ai Ärger");
}
