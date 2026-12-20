use concierge_client::{
    ConnectorInfo, ConnectorStatus, ConnectorsReport, EnsemblrBridge, EnsemblrState,
    NamedConnectorSetting, ProjectInfo, TaskInfo, TaskStatus,
};
use concierge_core::{
    AccessLevel, ApprovalMode, ConnectorKind, ConnectorSetting, ENSEMBLR_CONNECTOR, ProjectId,
    TaskId,
};

use super::{
    BridgeChoice, NONE, bridge_choices, bridge_shown, info_status, is_hidden, state_status,
    without_hidden,
};
use crate::model::diagnostics::status::Tone;
use crate::model::projects::ProjectList;
use crate::model::tasks::TaskList;

const HOUR: u64 = 60 * 60 * 1000;
const NOW: u64 = 100 * HOUR;

fn id(n: u8) -> TaskId {
    format!("0190f0e2-6c1e-7b1a-9f00-0000000000{n:02}")
        .parse()
        .unwrap()
}

fn project_id() -> ProjectId {
    "0190f0e2-6c1e-7b1a-9f00-100000000001".parse().unwrap()
}

fn task(n: u8, title: &str, project: bool, hours_ago: u64) -> TaskInfo {
    TaskInfo {
        id: id(n),
        title: Some(title.to_owned()),
        archived: false,
        pinned: None,
        project: project.then(project_id),
        folders: Vec::new(),
        read_only: Vec::new(),
        access: AccessLevel::FullAccess,
        grants: Vec::new(),
        approval_mode: ApprovalMode::Ask,
        model: None,
        thinking_level: None,
        harness: concierge_core::Harness::ClaudeCode,
        harness_missing: false,
        can_change_harness: false,
        status: TaskStatus::Idle,
        created: 0,
        last_activity: NOW - hours_ago * HOUR,
        place: 0,
        places: Vec::new(),
        account: concierge_core::AccountChoice::ThisMachineOnly,
        can_change_account: false,
        ensemblr_projects: Vec::new(),
    }
}

fn projects() -> ProjectList {
    let mut list = ProjectList::default();
    let project = ProjectInfo {
        id: project_id(),
        name: "api".to_owned(),
        folders: Vec::new(),
        read_only: Vec::new(),
        conflicts: Vec::new(),
        places: Vec::new(),
        account: concierge_core::AccountChoice::ThisMachineOnly,
        ensemblr_projects: Vec::new(),
    };
    list.reset(vec![project]);
    list
}

fn tasks() -> TaskList {
    let mut list = TaskList::default();
    let rows = [
        task(1, "Watch the agents", true, 2),
        task(2, "Plan the release", false, 1),
        TaskInfo {
            archived: true,
            ..task(3, "Last week's supervisor", false, 3)
        },
    ];
    list.reset(rows.into());
    list
}

#[test]
fn each_state_has_its_words_and_tone_and_never_more_than_its_reason() {
    let running = state_status(&EnsemblrState::Running);
    assert_eq!(
        (running.tone, running.word.as_str(), running.reason),
        (Tone::Good, "Ensemblr is running", None)
    );
    let stopped = state_status(&EnsemblrState::NotRunning);
    assert_eq!(
        (stopped.tone, stopped.word.as_str()),
        (Tone::Muted, "Ensemblr isn't running")
    );
    let silent = state_status(&EnsemblrState::NotAnswering {
        reason: "it didn't answer within 2 seconds".to_owned(),
    });
    assert_eq!(
        (silent.tone, silent.word.as_str(), silent.reason.as_deref()),
        (
            Tone::Warning,
            "Ensemblr didn't answer",
            Some("It didn't answer within 2 seconds.")
        )
    );
    let untrusted = state_status(&EnsemblrState::Untrusted {
        reason: " ".to_owned(),
    });
    assert_eq!(
        (untrusted.tone, untrusted.word.as_str(), untrusted.reason),
        (Tone::Danger, "Ensemblr is blocked to keep it safe", None)
    );
}

#[test]
fn a_version_mismatch_names_both_versions_and_asks_to_update_both() {
    let mismatch = state_status(&EnsemblrState::VersionMismatch {
        ensemblr: "0.3.1".to_owned(),
        concierge: "0.3.0".to_owned(),
    });

    assert_eq!(
        (mismatch.tone, mismatch.word.as_str(), mismatch.reason),
        (
            Tone::Warning,
            "Ensemblr 0.3.1 and Concierge 0.3.0 must match. Update both.",
            None
        )
    );
}

#[test]
fn only_an_ensemblr_never_run_here_hides_the_bridge() {
    let bridge = |state| EnsemblrBridge { state, task: None };

    assert!(is_hidden(Some(&bridge(EnsemblrState::NotInstalled))));
    assert!(!is_hidden(Some(&bridge(EnsemblrState::NotRunning))));
    assert!(!is_hidden(Some(&bridge(EnsemblrState::VersionMismatch {
        ensemblr: "0.3.1".to_owned(),
        concierge: "0.3.0".to_owned(),
    }))));
    assert!(!is_hidden(None));
}

fn connector(name: &str) -> ConnectorInfo {
    ConnectorInfo {
        name: name.to_owned(),
        kind: ConnectorKind::AppOnThisComputer,
        status: ConnectorStatus::Failed,
        error: None,
        location: None,
        tools: Vec::new(),
        default: ConnectorSetting::Off,
        inherited: ConnectorSetting::Off,
        effective: ConnectorSetting::Off,
        seen: 0,
    }
}

fn report(ensemblr: Option<EnsemblrBridge>) -> ConnectorsReport {
    ConnectorsReport {
        connectors: vec![connector(ENSEMBLR_CONNECTOR), connector("claude.ai Slack")],
        named: vec![NamedConnectorSetting {
            name: ENSEMBLR_CONNECTOR.to_owned(),
            setting: ConnectorSetting::Allowed,
        }],
        others: None,
        ensemblr,
    }
}

#[test]
fn a_report_from_a_computer_without_ensemblr_shows_no_part_of_the_bridge() {
    let shown = without_hidden(report(Some(EnsemblrBridge {
        state: EnsemblrState::NotInstalled,
        task: None,
    })));

    let names: Vec<&str> = shown
        .connectors
        .iter()
        .map(|info| info.name.as_str())
        .collect();
    assert_eq!(names, vec!["claude.ai Slack"]);
    assert_eq!(shown.ensemblr, None);
    // What the scope says stays, so nothing saved from it loses a choice.
    assert_eq!(shown.named.len(), 1);
}

#[test]
fn a_report_that_says_nothing_of_the_bridge_or_finds_ensemblr_shows_it_all() {
    assert_eq!(without_hidden(report(None)), report(None));
    let running = report(Some(EnsemblrBridge {
        state: EnsemblrState::Running,
        task: None,
    }));
    assert_eq!(without_hidden(running.clone()), running);
}

#[test]
fn a_list_says_ensemblr_isnt_running_unless_it_connected() {
    let info = |status| ConnectorInfo {
        name: ENSEMBLR_CONNECTOR.to_owned(),
        kind: ConnectorKind::AppOnThisComputer,
        status,
        error: Some("Ensemblr isn't running".to_owned()),
        location: None,
        tools: Vec::new(),
        default: ConnectorSetting::Off,
        inherited: ConnectorSetting::Off,
        effective: ConnectorSetting::Off,
        seen: 0,
    };
    assert_eq!(
        info_status(&info(ConnectorStatus::Failed)).word,
        "Isn't running"
    );
    assert_eq!(
        info_status(&info(ConnectorStatus::Connected)).tone,
        Tone::Good
    );
}

#[test]
fn the_picker_offers_none_then_the_unarchived_tasks_most_recent_first() {
    let choices = bridge_choices(&tasks(), &projects(), NOW);

    assert_eq!(
        choices,
        vec![
            BridgeChoice {
                task: None,
                label: NONE.get().to_owned(),
                detail: "Turns off only the fallback for messages no Task takes".to_owned(),
            },
            BridgeChoice {
                task: Some(id(2)),
                label: "Plan the release".to_owned(),
                detail: "1 h ago".to_owned(),
            },
            BridgeChoice {
                task: Some(id(1)),
                label: "Watch the agents".to_owned(),
                detail: "api · 2 h ago".to_owned(),
            },
        ]
    );
}

#[test]
fn an_archived_bridge_task_isnt_offered_but_its_stale_selection_is_shown() {
    let choices = bridge_choices(&tasks(), &projects(), NOW);

    assert!(!choices.iter().any(|choice| choice.task == Some(id(3))));
    assert_eq!(
        bridge_shown(&tasks(), Some(id(3))),
        "Last week's supervisor"
    );
    assert_eq!(
        bridge_shown(&tasks(), Some(id(9))),
        "A Task not listed here"
    );
    assert_eq!(bridge_shown(&tasks(), None), NONE);
}
