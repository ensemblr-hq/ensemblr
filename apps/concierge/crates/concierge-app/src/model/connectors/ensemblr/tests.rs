use concierge_client::{
    ConnectorInfo, ConnectorStatus, EnsemblrState, ProjectInfo, TaskInfo, TaskStatus,
};
use concierge_core::{
    AccessLevel, ApprovalMode, ConnectorKind, ConnectorSetting, ENSEMBLR_CONNECTOR, ProjectId,
    TaskId,
};

use super::{BridgeChoice, NONE, bridge_choices, bridge_shown, info_status, state_status};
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
        (
            Tone::Danger,
            "Ensemblr's control file isn't private to you",
            None
        )
    );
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
                label: NONE.to_owned(),
                detail: "Concierge takes no messages from Ensemblr's agents".to_owned(),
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
