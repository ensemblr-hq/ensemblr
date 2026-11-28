use std::path::PathBuf;

use concierge_client::{
    Author, Entry, EntryId, EntryKind, PermissionPrompt, Resolution, TaskInfo, TaskState,
    TaskStatus, Update,
};
use concierge_core::{
    AccessLevel, ApprovalMode, FolderMode, Grant, MachineId, OutputChange, TaskId,
};
use gpui::{AppContext as _, Entity, TestAppContext};
use serde_json::json;
use tokio::runtime::Runtime;

use super::{Refused, TaskFeed, TaskModel};
use crate::model::grants::HELD_BACK;
use crate::model::timeline::Item;
use crate::runtime::{self, Io};
use crate::state::app::{AppState, ListFeed, NOT_CONNECTED};
use crate::state::fake_daemon::{FakeDaemon, done, refused, wait_until};

pub(super) const TASK: &str = "0190f0e2-6c1e-7b1a-9f00-000000000001";
const MACHINE: &str = "0190f0e2-6c1e-7b1a-9f00-0000000000aa";

pub(super) fn info(status: TaskStatus) -> TaskInfo {
    TaskInfo {
        id: TASK.parse::<TaskId>().unwrap(),
        title: Some("Notes".to_owned()),
        archived: false,
        pinned: None,
        project: None,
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
        status,
        created: 0,
        last_activity: 0,
        place: 0,
        places: Vec::new(),
        account: concierge_core::AccountChoice::ThisMachineOnly,
        can_change_account: false,
        ensemblr_projects: Vec::new(),
    }
}

pub(super) fn message(sequence: u64, author: Author, text: &str) -> Entry {
    Entry {
        id: EntryId {
            machine: MACHINE.parse::<MachineId>().unwrap(),
            sequence,
        },
        at: sequence,
        kind: EntryKind::Message {
            author,
            text: text.to_owned(),
            attachments: Vec::new(),
            mentions: Vec::new(),
            sender: None,
        },
        subagent: None,
    }
}

fn prompt(request: &str) -> PermissionPrompt {
    PermissionPrompt {
        request: request.to_owned(),
        tool: "Write".to_owned(),
        display_name: None,
        description: Some("Write notes.md".to_owned()),
        input: "{}".to_owned(),
        reason: None,
        blocked_path: Some("/home/me/notes.md".to_owned()),
        why: concierge_core::AskReason::ApprovalMode,
        trigger: None,
        allow_for_task: None,
    }
}

/// A Task model with no daemon behind it, already attached to a Task
/// whose history holds one message from the user.
pub(super) fn attached(cx: &mut TestAppContext) -> (Entity<TaskModel>, Runtime) {
    let runtime = runtime::start().unwrap();
    let io = Io::new(runtime.handle().clone());
    let app = cx.new(|_| AppState::new(io));
    let id = TASK.parse::<TaskId>().unwrap();
    let model = cx.new(|cx| TaskModel::new(id, app, cx));
    model.update(cx, |model, cx| {
        model.receive(
            TaskFeed::Attached {
                history: vec![message(1, Author::User, "Draft my notes")],
                state: Box::new(TaskState {
                    task: info(TaskStatus::Working),
                    last_entry: None,
                    partial: None,
                    prompts: Vec::new(),
                    questions: Vec::new(),
                    options: concierge_client::ClaudeOptions::default(),
                    context_window: None,
                    subagents: Vec::new(),
                    held: Vec::new(),
                    waiting: Vec::new(),
                    sharing: concierge_client::Sharing::default(),
                    typing: Vec::new(),
                }),
            },
            cx,
        );
    });
    (model, runtime)
}

#[gpui::test]
fn claudes_answer_streams_in_then_settles_into_a_message(cx: &mut TestAppContext) {
    let (model, _runtime) = attached(cx);

    model.update(cx, |model, cx| {
        model.receive(
            TaskFeed::Update(Update::Text {
                delta: "Sure".to_owned(),
            }),
            cx,
        );
    });
    model.read_with(cx, |model, _| {
        assert_eq!(model.timeline().partial(), Some("Sure"));
    });

    model.update(cx, |model, cx| {
        model.receive(
            TaskFeed::Update(Update::Entry {
                entry: message(2, Author::Claude, "Sure, here they are."),
            }),
            cx,
        );
        model.receive(
            TaskFeed::Update(Update::Status {
                status: TaskStatus::Idle,
            }),
            cx,
        );
    });

    model.read_with(cx, |model, _| {
        assert_eq!(model.timeline().partial(), None);
        assert_eq!(
            model.timeline().items().last(),
            Some(&Item::Message {
                author: Author::Claude,
                text: "Sure, here they are.".to_owned(),
                attachments: Vec::new(),
                mentions: Vec::new(),
                sender: None,
            })
        );
        assert_eq!(
            model.info().map(|info| &info.status),
            Some(&TaskStatus::Idle)
        );
    });
}

#[gpui::test]
fn a_permission_card_shows_until_the_request_is_answered(cx: &mut TestAppContext) {
    let (model, _runtime) = attached(cx);

    model.update(cx, |model, cx| {
        model.receive(
            TaskFeed::Update(Update::PermissionRequested {
                prompt: prompt("r1"),
            }),
            cx,
        );
    });
    model.read_with(cx, |model, _| {
        assert_eq!(model.timeline().prompts().len(), 1);
    });

    model.update(cx, |model, cx| {
        model.receive(
            TaskFeed::Update(Update::PermissionResolved {
                request: "r1".to_owned(),
                resolution: Resolution::Allowed,
            }),
            cx,
        );
    });
    model.read_with(cx, |model, _| {
        assert_eq!(model.timeline().prompts(), []);
    });
}

#[gpui::test]
fn an_answer_stays_pending_until_the_daemon_resolves_the_request(cx: &mut TestAppContext) {
    let (model, _runtime) = attached(cx);

    model.update(cx, |model, cx| {
        model.answering.insert("r1".to_owned());
        model.receive(
            TaskFeed::Update(Update::PermissionResolved {
                request: "r1".to_owned(),
                resolution: Resolution::Allowed,
            }),
            cx,
        );
    });

    model.read_with(cx, |model, _| assert!(!model.is_answering("r1")));
}

#[gpui::test]
fn an_answer_that_didnt_reach_the_daemon_can_be_given_again(cx: &mut TestAppContext) {
    let (model, _runtime) = attached(cx);

    model.update(cx, |model, cx| model.answer("r1".to_owned(), true, cx));

    model.read_with(cx, |model, _| {
        assert!(!model.is_answering("r1"));
        assert!(model.error().is_some());
    });
}

#[gpui::test]
fn reading_the_history_again_is_counted_so_the_view_lays_it_out_afresh(cx: &mut TestAppContext) {
    let (model, _runtime) = attached(cx);
    let before = model.read_with(cx, |model, _| model.rebuilds());

    model.update(cx, |model, cx| {
        model.receive(
            TaskFeed::Attached {
                history: vec![message(1, Author::User, "Draft my notes")],
                state: Box::new(TaskState {
                    task: info(TaskStatus::Idle),
                    last_entry: None,
                    partial: None,
                    prompts: Vec::new(),
                    questions: Vec::new(),
                    options: concierge_client::ClaudeOptions::default(),
                    context_window: None,
                    subagents: Vec::new(),
                    held: Vec::new(),
                    waiting: Vec::new(),
                    sharing: concierge_client::Sharing::default(),
                    typing: Vec::new(),
                }),
            },
            cx,
        );
    });

    assert_eq!(model.read_with(cx, |model, _| model.rebuilds()), before + 1);
}

#[gpui::test]
fn the_header_follows_the_tasks_title_and_approval_mode(cx: &mut TestAppContext) {
    let (model, _runtime) = attached(cx);

    model.update(cx, |model, cx| {
        model.receive(
            TaskFeed::Update(Update::TaskChanged {
                task: TaskInfo {
                    title: Some("Meeting notes".to_owned()),
                    approval_mode: ApprovalMode::Auto,
                    ..info(TaskStatus::Idle)
                },
            }),
            cx,
        );
    });

    model.read_with(cx, |model, _| {
        let info = model.info().unwrap();
        assert_eq!(info.title.as_deref(), Some("Meeting notes"));
        assert_eq!(info.approval_mode, ApprovalMode::Auto);
    });
}

#[gpui::test]
fn a_task_that_cant_be_followed_keeps_its_history_and_says_why(cx: &mut TestAppContext) {
    let (model, _runtime) = attached(cx);

    model.update(cx, |model, cx| {
        model.receive(TaskFeed::Failed("No Task has that id.".to_owned()), cx);
    });

    model.read_with(cx, |model, _| {
        assert_eq!(model.error(), Some("No Task has that id."));
        assert_eq!(model.timeline().items().len(), 1);
    });
}

#[gpui::test]
fn a_task_the_daemon_has_no_record_of_is_deleted_and_not_an_error(cx: &mut TestAppContext) {
    let fake = FakeDaemon::start(|_| refused("unknown_task", "There's no Task."));
    let runtime = runtime::start().unwrap();
    let client = fake.client(&runtime, cx);
    let app = cx.new(|_| AppState::new(Io::new(runtime.handle().clone())));
    app.update(cx, |app, cx| {
        app.receive(
            ListFeed::Connected {
                client,
                tasks: Vec::new(),
            },
            cx,
        );
    });
    let model = cx.new(|cx| {
        let mut model = TaskModel::new(TASK.parse::<TaskId>().unwrap(), app, cx);
        model.follow(cx);
        model
    });

    wait_until(cx, |cx| model.read_with(cx, |model, _| model.is_deleted()));

    model.read_with(cx, |model, _| {
        assert_eq!(model.error(), None);
        assert!(!model.is_attached());
    });
}

#[gpui::test]
fn another_refusal_of_a_task_is_an_error_and_not_a_deletion(cx: &mut TestAppContext) {
    let fake = FakeDaemon::start(|_| refused("internal", "Something broke."));
    let runtime = runtime::start().unwrap();
    let client = fake.client(&runtime, cx);
    let app = cx.new(|_| AppState::new(Io::new(runtime.handle().clone())));
    app.update(cx, |app, cx| {
        app.receive(
            ListFeed::Connected {
                client,
                tasks: Vec::new(),
            },
            cx,
        );
    });
    let model = cx.new(|cx| {
        let mut model = TaskModel::new(TASK.parse::<TaskId>().unwrap(), app, cx);
        model.follow(cx);
        model
    });

    wait_until(cx, |cx| {
        model.read_with(cx, |model, _| model.error().is_some())
    });

    model.read_with(cx, |model, _| assert!(!model.is_deleted()));
}

#[gpui::test]
fn a_task_deleted_while_open_is_marked_deleted(cx: &mut TestAppContext) {
    let (model, _runtime) = attached(cx);

    model.update(cx, |model, cx| {
        model.receive(
            TaskFeed::Update(Update::TaskDeleted {
                task: TASK.parse::<TaskId>().unwrap(),
            }),
            cx,
        );
    });

    model.read_with(cx, |model, _| assert!(model.is_deleted()));
}

#[gpui::test]
fn a_cancelled_folder_chooser_attaches_nothing_and_says_nothing(cx: &mut TestAppContext) {
    let (model, _runtime) = attached(cx);

    model.update(cx, |model, cx| {
        model.choose_and_attach(FolderMode::ReadAndWrite, cx);
    });
    cx.run_until_parked();
    assert!(cx.did_prompt_for_paths());
    cx.simulate_path_prompt_response(|options| {
        assert!(options.directories && !options.files && !options.multiple);
        None
    });
    cx.run_until_parked();

    model.read_with(cx, |model, _| assert_eq!(model.error(), None));
}

#[gpui::test]
fn attaching_a_folder_without_the_daemon_opens_no_chooser_and_says_so(cx: &mut TestAppContext) {
    let (model, _runtime) = attached(cx);

    model.update(cx, |model, cx| {
        model.attach_folder(FolderMode::ReadAndWrite, cx);
    });
    cx.run_until_parked();

    assert!(!cx.did_prompt_for_paths());
    model.read_with(cx, |model, _| {
        assert_eq!(model.error(), Some(NOT_CONNECTED.get()));
    });
}

#[gpui::test]
fn a_folder_chosen_after_the_daemon_went_away_says_so(cx: &mut TestAppContext) {
    let (model, _runtime) = attached(cx);

    model.update(cx, |model, cx| {
        model.choose_and_attach(FolderMode::ReadAndWrite, cx);
    });
    cx.run_until_parked();
    cx.simulate_path_prompt_response(|_| Some(vec!["/home/me/Invoices".into()]));
    cx.run_until_parked();

    model.read_with(cx, |model, _| {
        assert_eq!(model.error(), Some(NOT_CONNECTED.get()));
    });
}

#[gpui::test]
fn a_folder_already_being_detached_is_not_detached_again(cx: &mut TestAppContext) {
    let (model, _runtime) = attached(cx);
    let folder = PathBuf::from("/home/me/Invoices");
    model.update(cx, |model, _| {
        model.detaching.insert(folder.clone());
    });

    model.update(cx, |model, cx| model.detach_folder(folder.clone(), cx));

    // A second request would have reached for the missing daemon.
    model.read_with(cx, |model, _| {
        assert_eq!(model.error(), None);
        assert!(model.is_detaching(&folder));
    });
}

#[gpui::test]
fn a_detach_that_didnt_reach_the_daemon_can_be_asked_again(cx: &mut TestAppContext) {
    let (model, _runtime) = attached(cx);
    let folder = PathBuf::from("/home/me/Invoices");

    model.update(cx, |model, cx| model.detach_folder(folder.clone(), cx));

    model.read_with(cx, |model, _| {
        assert!(!model.is_detaching(&folder));
        assert_eq!(model.error(), Some(NOT_CONNECTED.get()));
    });
}

/// A Task model whose app reached `fake`, attached to a Task at Home
/// access with no Grants.
pub(super) fn connected(
    fake: &FakeDaemon,
    cx: &mut TestAppContext,
) -> (Entity<TaskModel>, Runtime) {
    let runtime = runtime::start().unwrap();
    let client = fake.client(&runtime, cx);
    let io = Io::new(runtime.handle().clone());
    let app = cx.new(|_| AppState::new(io));
    app.update(cx, |app, cx| {
        app.receive(
            ListFeed::Connected {
                client,
                tasks: Vec::new(),
            },
            cx,
        );
    });
    let id = TASK.parse::<TaskId>().unwrap();
    let model = cx.new(|cx| TaskModel::new(id, app, cx));
    model.update(cx, |model, cx| {
        model.receive(
            TaskFeed::Attached {
                history: Vec::new(),
                state: Box::new(TaskState {
                    task: TaskInfo {
                        access: AccessLevel::HomeAccess,
                        ..info(TaskStatus::Idle)
                    },
                    last_entry: None,
                    partial: None,
                    prompts: Vec::new(),
                    questions: Vec::new(),
                    options: concierge_client::ClaudeOptions::default(),
                    context_window: None,
                    subagents: Vec::new(),
                    held: Vec::new(),
                    waiting: Vec::new(),
                    sharing: concierge_client::Sharing::default(),
                    typing: Vec::new(),
                }),
            },
            cx,
        );
    });
    (model, runtime)
}

#[gpui::test]
fn a_grant_the_daemon_refuses_says_why_and_can_be_asked_again(cx: &mut TestAppContext) {
    let fake = FakeDaemon::start(|request| match request["type"].as_str() {
        Some("set_grant") => refused(
            "grant_needs_higher_access",
            "Computer use needs Full access or higher, and this Task has Home access",
        ),
        _ => refused("unsupported", "not in this test"),
    });
    let (model, _runtime) = connected(&fake, cx);

    model.update(cx, |model, cx| {
        model.set_grant(Grant::ComputerUse, true, cx);
        model.set_grant(Grant::ComputerUse, true, cx);
    });
    model.read_with(cx, |model, _| {
        assert!(model.is_switching(Grant::ComputerUse));
    });
    wait_until(cx, |cx| {
        model.read_with(cx, |model, _| !model.is_switching(Grant::ComputerUse))
    });

    model.read_with(cx, |model, _| {
        assert_eq!(
            model.error(),
            Some(
                "Couldn't switch Computer use on. Try again. (Computer use needs Full access or \
                 higher, and this Task has Home access)"
            )
        );
    });
    assert_eq!(
        fake.requests("set_grant"),
        [json!({"type": "set_grant", "task": TASK, "grant": "computer_use", "enabled": true})]
    );
}

#[gpui::test]
fn a_new_access_level_goes_to_the_daemon_once(cx: &mut TestAppContext) {
    let fake = FakeDaemon::start(|request| match request["type"].as_str() {
        Some("set_access_level") => done(),
        _ => refused("unsupported", "not in this test"),
    });
    let (model, _runtime) = connected(&fake, cx);

    model.update(cx, |model, cx| {
        model.set_access_level(AccessLevel::HomeAccess, cx);
        model.set_access_level(AccessLevel::FullAccess, cx);
        model.set_access_level(AccessLevel::FullAccess, cx);
    });
    wait_until(cx, |cx| {
        model.read_with(cx, |model, _| !model.is_changing_access())
    });

    model.read_with(cx, |model, _| assert_eq!(model.error(), None));
    assert_eq!(
        fake.requests("set_access_level"),
        [json!({"type": "set_access_level", "task": TASK, "access": "full_access"})]
    );
}

#[gpui::test]
fn while_another_task_uses_the_computer_nothing_widens_and_its_requests_wait(
    cx: &mut TestAppContext,
) {
    let (model, _runtime) = attached(cx);
    let other = "0190f0e2-6c1e-7b1a-9f00-000000000002"
        .parse::<TaskId>()
        .unwrap();
    let app = model.read_with(cx, |model, _| model.app().clone());
    app.update(cx, |app, cx| app.set_computer_use_session(Some(other), cx));

    model.update(cx, |model, cx| {
        model.set_grant(Grant::BrowserControl, true, cx);
    });
    model.read_with(cx, |model, cx| {
        assert!(model.held_back(cx) && model.outside_session(cx));
        assert_eq!(model.error(), Some(HELD_BACK.get()));
        assert!(!model.is_switching(Grant::BrowserControl));
    });
    model.update(cx, |model, cx| model.answer("r1".to_owned(), true, cx));
    model.read_with(cx, |model, _| {
        assert!(!model.is_answering("r1"));
        assert_eq!(model.error(), Some(HELD_BACK.get()));
    });

    // Narrowing still goes out; with no daemon here it says so.
    model.update(cx, |model, cx| {
        model.set_approval_mode(ApprovalMode::Ask, cx);
        model.set_access_level(AccessLevel::HomeAccess, cx);
    });
    model.read_with(cx, |model, _| {
        assert_eq!(model.error(), Some(NOT_CONNECTED.get()));
    });
}

#[gpui::test]
fn the_task_using_the_computer_can_still_answer_its_own_requests(cx: &mut TestAppContext) {
    let (model, _runtime) = attached(cx);
    let own = TASK.parse::<TaskId>().unwrap();
    let app = model.read_with(cx, |model, _| model.app().clone());
    app.update(cx, |app, cx| app.set_computer_use_session(Some(own), cx));

    model.read_with(cx, |model, cx| {
        assert!(model.held_back(cx));
        assert!(!model.outside_session(cx));
    });
    model.update(cx, |model, cx| model.answer("r1".to_owned(), true, cx));
    // The answer went for the daemon, which isn't here.
    model.read_with(cx, |model, _| {
        assert_eq!(model.error(), Some(NOT_CONNECTED.get()));
    });
}

pub(super) fn start_session(
    model: &Entity<TaskModel>,
    task: Option<TaskId>,
    cx: &mut TestAppContext,
) {
    let app = model.read_with(cx, |model, _| model.app().clone());
    app.update(cx, |app, cx| app.set_computer_use_session(task, cx));
}

#[gpui::test]
fn while_another_task_uses_the_computer_no_message_goes_to_this_one(cx: &mut TestAppContext) {
    let fake = FakeDaemon::start(|request| match request["type"].as_str() {
        Some("send_message") => done(),
        _ => refused("unsupported", "not in this test"),
    });
    let (model, _runtime) = connected(&fake, cx);
    let other = "0190f0e2-6c1e-7b1a-9f00-000000000002"
        .parse::<TaskId>()
        .unwrap();
    start_session(&model, Some(other), cx);

    let sent = model.update(cx, |model, cx| {
        model.send("Hello".to_owned(), Vec::new(), Refused::StaysInHistory, cx)
    });

    assert!(!sent);
    model.read_with(cx, |model, _| {
        assert!(!model.is_sending());
        assert_eq!(model.error(), Some(HELD_BACK.get()));
    });
    assert_eq!(fake.requests("send_message").len(), 0);

    // Once the session ends, the same message goes out.
    start_session(&model, None, cx);
    let sent = model.update(cx, |model, cx| {
        model.send("Hello".to_owned(), Vec::new(), Refused::StaysInHistory, cx)
    });
    assert!(sent);
    wait_until(cx, |cx| model.read_with(cx, |model, _| !model.is_sending()));
    assert_eq!(fake.requests("send_message").len(), 1);
}

#[gpui::test]
fn the_task_using_the_computer_can_still_be_sent_messages(cx: &mut TestAppContext) {
    let fake = FakeDaemon::start(|request| match request["type"].as_str() {
        Some("send_message") => done(),
        _ => refused("unsupported", "not in this test"),
    });
    let (model, _runtime) = connected(&fake, cx);
    start_session(&model, Some(TASK.parse::<TaskId>().unwrap()), cx);

    let sent = model.update(cx, |model, cx| {
        model.send("Go on".to_owned(), Vec::new(), Refused::StaysInHistory, cx)
    });

    assert!(sent);
    wait_until(cx, |cx| model.read_with(cx, |model, _| !model.is_sending()));
    model.read_with(cx, |model, _| assert_eq!(model.error(), None));
    assert_eq!(fake.requests("send_message").len(), 1);
}

#[gpui::test]
fn while_any_task_uses_the_computer_no_folder_is_attached_to_this_one(cx: &mut TestAppContext) {
    let fake = FakeDaemon::start(|_| refused("unsupported", "not in this test"));
    let other = "0190f0e2-6c1e-7b1a-9f00-000000000002"
        .parse::<TaskId>()
        .unwrap();

    // The session's own Task gets no Folder either.
    for session in [other, TASK.parse::<TaskId>().unwrap()] {
        let (model, _runtime) = connected(&fake, cx);
        start_session(&model, Some(session), cx);

        model.update(cx, |model, cx| {
            model.attach_folder(FolderMode::ReadAndWrite, cx);
        });
        cx.run_until_parked();

        model.read_with(cx, |model, _| {
            assert_eq!(model.error(), Some(HELD_BACK.get()));
        });
        assert!(!cx.did_prompt_for_paths());
    }
    assert_eq!(fake.requests("attach_folder").len(), 0);
}

/// Whether the app has the Task's Outputs panel hidden.
fn outputs_hidden(model: &Entity<TaskModel>, cx: &mut TestAppContext) -> bool {
    model.read_with(cx, |model, cx| {
        model.app().read(cx).layout().outputs_hidden(model.id())
    })
}

#[gpui::test]
fn a_task_without_outputs_keeps_its_panel_shown(cx: &mut TestAppContext) {
    let (model, _runtime) = attached(cx);

    model.update(cx, TaskModel::toggle_outputs);

    assert!(!outputs_hidden(&model, cx));
}

/// The Task made the file at `path`, a Work file when `work_file`.
fn made(model: &Entity<TaskModel>, path: &str, work_file: bool, cx: &mut TestAppContext) {
    model.update(cx, |model, cx| {
        model.receive(
            TaskFeed::Update(Update::Entry {
                entry: Entry {
                    id: EntryId {
                        machine: MACHINE.parse::<MachineId>().unwrap(),
                        sequence: 2,
                    },
                    at: 2,
                    kind: EntryKind::Output {
                        path: PathBuf::from(path),
                        change: OutputChange::Created,
                        work_file,
                    },
                    subagent: None,
                },
            }),
            cx,
        );
    });
}

#[gpui::test]
fn a_task_with_outputs_hides_its_panel_and_shows_it_again(cx: &mut TestAppContext) {
    let (model, _runtime) = attached(cx);
    made(&model, "notes.md", false, cx);

    model.update(cx, TaskModel::toggle_outputs);
    assert!(outputs_hidden(&model, cx));

    model.update(cx, TaskModel::toggle_outputs);
    assert!(!outputs_hidden(&model, cx));
}

#[gpui::test]
fn a_task_with_only_work_files_hides_its_panel_too(cx: &mut TestAppContext) {
    let (model, _runtime) = attached(cx);
    made(&model, ".work/page-1.yml", true, cx);

    model.update(cx, TaskModel::toggle_outputs);
    assert!(outputs_hidden(&model, cx));
}

#[gpui::test]
fn the_context_window_reading_follows_each_answer_and_drops_after_a_compaction(
    cx: &mut TestAppContext,
) {
    use concierge_client::ContextWindowUsage;

    let (model, _runtime) = attached(cx);
    model.read_with(cx, |model, _| assert_eq!(model.context_window(), None));

    let full = ContextWindowUsage {
        used: 170_000,
        window: 200_000,
    };
    let compacted = ContextWindowUsage {
        used: 19_848,
        window: 200_000,
    };
    model.update(cx, |model, cx| {
        model.receive(
            TaskFeed::Update(Update::ContextWindowChanged {
                context_window: Some(full),
            }),
            cx,
        );
    });
    model.read_with(cx, |model, _| {
        assert_eq!(model.context_window(), Some(full));
    });

    model.update(cx, |model, cx| {
        model.receive(
            TaskFeed::Update(Update::ContextWindowChanged {
                context_window: Some(compacted),
            }),
            cx,
        );
    });
    model.read_with(cx, |model, _| {
        assert_eq!(model.context_window(), Some(compacted));
    });
}

mod approval;
mod publishing;
mod sending;
mod sharing;
