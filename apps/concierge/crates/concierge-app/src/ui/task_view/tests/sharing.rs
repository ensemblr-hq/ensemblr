//! The Task view for a Task shared with other Accounts (ADR 0066): who
//! sent each message, who is typing, whose turn runs elsewhere, and the
//! Collaborators panel.

use concierge_client::{
    Author, ClaudeOptions, Collaborator, CollaboratorKey, Entry, EntryKind, ProjectInfo, Sharing,
    TaskInfo, TaskState, TaskStatus, Update,
};
use concierge_core::{AccountId, ProjectId};
use gpui::{Entity, Modifiers, TestAppContext, VisualTestContext};
use gpui_component::WindowExt;

use super::{attach, draw, entry, info, task_view};
use crate::state::task::{TaskFeed, TaskModel};
use crate::ui::task_view::{TaskView, elsewhere_label};

const OWNER: &str = "ana@example.com";
const BO: &str = "bo@example.com";

fn said(sequence: u64, author: Author, text: &str, sender: Option<&str>) -> Entry {
    entry(
        sequence,
        EntryKind::Message {
            author,
            text: text.to_owned(),
            attachments: Vec::new(),
            mentions: Vec::new(),
            sender: sender.map(str::to_owned),
        },
    )
}

/// Ana's Task, shared with Bo: Ana wrote first, Bo answered, Claude replied.
fn conversation() -> Vec<Entry> {
    vec![
        said(1, Author::User, "Plan the trip", None),
        said(2, Author::User, "Add Lisbon", Some(BO)),
        said(3, Author::Claude, "Done.", None),
    ]
}

fn collaborator(email: &str) -> Collaborator {
    Collaborator {
        account: format!("0190f0e2-6c1e-7b1a-9f00-{:012}", email.len())
            .parse::<AccountId>()
            .unwrap(),
        email: email.to_owned(),
    }
}

fn shared_with_bo() -> Sharing {
    Sharing {
        collaborators: vec![collaborator(BO)],
        ..Sharing::default()
    }
}

/// Attaches `history` to `task` with `sharing` and people `typing`.
fn attach_shared(
    model: &Entity<TaskModel>,
    task: TaskInfo,
    history: Vec<Entry>,
    (sharing, typing): (Sharing, Vec<String>),
    cx: &mut VisualTestContext,
) {
    model.update(cx, |model, cx| {
        model.receive(
            TaskFeed::Attached {
                history,
                state: Box::new(TaskState {
                    task,
                    last_entry: None,
                    partial: None,
                    prompts: Vec::new(),
                    questions: Vec::new(),
                    options: ClaudeOptions::default(),
                    context_window: None,
                    subagents: Vec::new(),
                    held: Vec::new(),
                    waiting: Vec::new(),
                    sharing,
                    typing,
                }),
            },
            cx,
        );
    });
}

fn open_collaborators(view: &Entity<TaskView>, cx: &mut VisualTestContext) {
    view.update(cx, |view, cx| view.set_collaborators_open(true, cx));
    draw(cx);
}

#[gpui::test]
fn a_shared_task_labels_each_users_message_with_who_sent_it(cx: &mut TestAppContext) {
    let (_view, model, cx, _kept) = task_view(cx);
    attach_shared(
        &model,
        info(TaskStatus::Idle),
        conversation(),
        (shared_with_bo(), Vec::new()),
        cx,
    );
    draw(cx);

    // Ana's own and Bo's are labelled, Claude's is not.
    assert!(cx.debug_bounds("sender-0").is_some());
    assert!(cx.debug_bounds("sender-1").is_some());
    assert!(cx.debug_bounds("sender-2").is_none());
}

#[gpui::test]
fn a_task_nobody_shares_looks_as_it_did(cx: &mut TestAppContext) {
    let (_view, model, cx, _kept) = task_view(cx);
    attach(&model, conversation(), TaskStatus::Idle, cx);
    draw(cx);

    assert!(cx.debug_bounds("sender-0").is_none());
    assert!(cx.debug_bounds("sender-1").is_none());
    assert!(cx.debug_bounds("task-typing").is_none());
}

#[gpui::test]
fn the_labels_come_when_the_task_becomes_shared(cx: &mut TestAppContext) {
    let (_view, model, cx, _kept) = task_view(cx);
    attach(&model, conversation(), TaskStatus::Idle, cx);
    draw(cx);
    assert!(cx.debug_bounds("sender-0").is_none());

    model.update(cx, |model, cx| {
        model.receive(
            TaskFeed::Update(Update::SharingChanged {
                sharing: shared_with_bo(),
            }),
            cx,
        );
    });
    draw(cx);

    assert!(cx.debug_bounds("sender-0").is_some());
}

#[gpui::test]
fn who_is_typing_shows_above_the_composer_until_they_stop(cx: &mut TestAppContext) {
    let (_view, model, cx, _kept) = task_view(cx);
    attach_shared(
        &model,
        info(TaskStatus::Idle),
        conversation(),
        (shared_with_bo(), vec![BO.to_owned()]),
        cx,
    );
    draw(cx);
    assert!(cx.debug_bounds("task-typing").is_some());

    model.update(cx, |model, cx| {
        model.receive(
            TaskFeed::Update(Update::TypingChanged { typing: Vec::new() }),
            cx,
        );
    });
    draw(cx);
    assert!(cx.debug_bounds("task-typing").is_none());
}

#[gpui::test]
fn a_removed_collaborator_cant_send_and_is_told_why(cx: &mut TestAppContext) {
    let (view, model, cx, _kept) = task_view(cx);
    let sharing = Sharing {
        owner: Some(OWNER.to_owned()),
        removed: true,
        ..Sharing::default()
    };
    attach_shared(
        &model,
        info(TaskStatus::Idle),
        conversation(),
        (sharing, Vec::new()),
        cx,
    );
    draw(cx);

    assert!(cx.debug_bounds("task-removed").is_some());
    let state = view.read_with(cx, |view, cx| view.composer().read(cx).state().clone());
    state.update(cx, |state, cx| state.edited("Hello", 5, cx));
    state.read_with(cx, |state, cx| assert!(!state.can_send(cx)));
    let sent = model.update(cx, |model, cx| {
        model.send(
            "Hello".to_owned(),
            Vec::new(),
            crate::state::task::Refused::StaysInHistory,
            cx,
        )
    });
    assert!(!sent);
}

#[gpui::test]
fn a_turn_on_anothers_message_says_whose_message_and_where(cx: &mut TestAppContext) {
    let (_view, model, cx, _kept) = task_view(cx);
    let status = TaskStatus::Elsewhere {
        machine: "desktop".to_owned(),
        by: Some(BO.to_owned()),
    };
    attach_shared(
        &model,
        info(status),
        conversation(),
        (shared_with_bo(), Vec::new()),
        cx,
    );
    draw(cx);

    // The mark beside the Task's name is the title bar's; the history says
    // it too.
    assert!(cx.debug_bounds("elsewhere-row").is_some());
    assert_eq!(
        elsewhere_label("desktop", Some(BO)),
        "Working on bo@example.com's message on desktop"
    );
    assert_eq!(elsewhere_label("desktop", None), "At work on desktop");
}

#[gpui::test]
fn the_starter_can_invite_and_remove_from_the_collaborators_panel(cx: &mut TestAppContext) {
    let (view, model, cx, _kept) = task_view(cx);
    attach_shared(
        &model,
        info(TaskStatus::Idle),
        conversation(),
        (shared_with_bo(), Vec::new()),
        cx,
    );
    draw(cx);
    assert!(cx.debug_bounds("collaborators-button").is_some());
    assert!(cx.debug_bounds("collaborators-panel").is_none());

    open_collaborators(&view, cx);

    assert!(cx.debug_bounds("collaborators-panel").is_some());
    assert!(cx.debug_bounds("collaborators-invite").is_some());
    assert!(cx.debug_bounds("collaborator-0").is_some());
    assert!(cx.debug_bounds("collaborators-started-by").is_none());
}

#[gpui::test]
fn removing_someone_asks_over_the_panel_which_comes_back_after(cx: &mut TestAppContext) {
    let (view, model, cx, _kept) = task_view(cx);
    attach_shared(
        &model,
        info(TaskStatus::Idle),
        conversation(),
        (shared_with_bo(), Vec::new()),
        cx,
    );
    open_collaborators(&view, cx);
    let remove = cx.debug_bounds("collaborator-remove-0").unwrap();

    cx.simulate_click(remove.center(), Modifiers::none());
    draw(cx);

    // The panel would paint over the question, so it hides while it is up.
    assert!(cx.debug_bounds("dialog-layer").is_some());
    assert!(cx.debug_bounds("collaborators-panel").is_none());

    cx.update(WindowExt::close_dialog);
    draw(cx);

    assert!(cx.debug_bounds("dialog-layer").is_none());
    assert!(cx.debug_bounds("collaborators-panel").is_some());
}

#[gpui::test]
fn a_collaborator_sees_who_started_the_task_and_cant_invite(cx: &mut TestAppContext) {
    let (view, model, cx, _kept) = task_view(cx);
    let sharing = Sharing {
        owner: Some(OWNER.to_owned()),
        collaborators: vec![collaborator(BO)],
        removed: false,
    };
    attach_shared(
        &model,
        info(TaskStatus::Idle),
        conversation(),
        (sharing, Vec::new()),
        cx,
    );
    open_collaborators(&view, cx);

    assert!(cx.debug_bounds("collaborators-started-by").is_some());
    assert!(cx.debug_bounds("collaborators-invite").is_none());
    assert!(cx.debug_bounds("collaborator-0").is_some());
    assert!(cx.debug_bounds("collaborators-removed").is_none());
}

#[gpui::test]
fn each_person_shows_their_fingerprint_and_a_changed_key_warns(cx: &mut TestAppContext) {
    let (view, model, cx, _kept) = task_view(cx);
    let sharing = Sharing {
        owner: Some(OWNER.to_owned()),
        collaborators: vec![collaborator(BO)],
        removed: false,
    };
    attach_shared(
        &model,
        info(TaskStatus::Idle),
        conversation(),
        (sharing, Vec::new()),
        cx,
    );
    open_collaborators(&view, cx);
    let key = |email: &str, account: AccountId, changed: bool| CollaboratorKey {
        account,
        email: email.to_owned(),
        fingerprint: "3f9a 1c07 b2e4 88d1 0a5e 77c2 e910 4b6d".to_owned(),
        changed,
    };
    let ana: AccountId = "0190f0e2-6c1e-7b1a-9f00-0000000000a1".parse().unwrap();
    model.update(cx, |model, cx| {
        model.collaborator_keys_loaded(
            vec![
                key(OWNER, ana, false),
                key(BO, collaborator(BO).account, true),
            ],
            cx,
        );
    });
    draw(cx);

    // The starter heads the list, so the line that names them goes.
    assert!(cx.debug_bounds("collaborators-started-by").is_none());
    assert!(cx.debug_bounds("collaborator-fingerprint-0").is_some());
    assert!(cx.debug_bounds("collaborator-fingerprint-1").is_some());
    assert!(cx.debug_bounds("collaborator-key-changed-0").is_none());
    assert!(cx.debug_bounds("collaborator-key-changed-1").is_some());
}

#[gpui::test]
fn a_removed_collaborator_reads_that_the_starter_removed_them(cx: &mut TestAppContext) {
    let (view, model, cx, _kept) = task_view(cx);
    let sharing = Sharing {
        owner: Some(OWNER.to_owned()),
        removed: true,
        ..Sharing::default()
    };
    attach_shared(
        &model,
        info(TaskStatus::Idle),
        conversation(),
        (sharing, Vec::new()),
        cx,
    );
    open_collaborators(&view, cx);

    assert!(cx.debug_bounds("collaborators-removed").is_some());
    assert!(cx.debug_bounds("collaborators-invite").is_none());
}

#[gpui::test]
fn a_task_in_a_project_cant_be_shared(cx: &mut TestAppContext) {
    let (view, model, cx, _kept) = task_view(cx);
    let id: ProjectId = "0190f0e2-6c1e-7b1a-9f00-0000000000bb".parse().unwrap();
    let app = model.read_with(cx, |model, _| model.app().clone());
    app.update(cx, |app, cx| {
        app.projects_loaded(
            vec![ProjectInfo {
                id,
                name: "Taxes".to_owned(),
                folders: Vec::new(),
                read_only: Vec::new(),
                places: Vec::new(),
                conflicts: Vec::new(),
                account: concierge_core::AccountChoice::ThisMachineOnly,
                ensemblr_projects: Vec::new(),
            }],
            cx,
        );
    });
    let in_a_project = TaskInfo {
        project: Some(id),
        ..info(TaskStatus::Idle)
    };
    attach_shared(
        &model,
        in_a_project,
        conversation(),
        (Sharing::default(), Vec::new()),
        cx,
    );
    open_collaborators(&view, cx);

    assert!(cx.debug_bounds("collaborators-off").is_some());
    assert!(cx.debug_bounds("collaborators-button").is_none());
    // Nothing opens, so there is no form to invite with.
    assert!(cx.debug_bounds("collaborators-panel").is_none());
    assert!(cx.debug_bounds("collaborators-invite").is_none());
}
