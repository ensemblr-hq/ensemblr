use std::cell::{Cell, RefCell};
use std::io;
use std::path::PathBuf;
use std::rc::Rc;

use concierge_client::{ClientError, ProjectInfo, TaskInfo, TaskListEvent, TaskStatus};
use concierge_core::{AccessLevel, ApprovalMode, FolderMode, Name, ProjectId, TaskId};
use gpui::{AppContext as _, Entity, Task, TestAppContext};
use serde_json::json;
use tokio::runtime::Runtime;

use super::{AppState, ListFeed, NOT_CONNECTED};
use crate::layout::{Layout, LayoutFile};
use crate::model::draft::DraftFor;
use crate::model::grants::HELD_BACK;
use crate::model::status::{Connection, Hotkey, Remedy};
use crate::runtime::{self, Io};
use crate::state::fake_daemon::{FakeDaemon, done, refused, wait_until};

fn app(cx: &mut TestAppContext) -> (Entity<AppState>, Runtime) {
    let runtime = runtime::start().unwrap();
    let io = Io::new(runtime.handle().clone());
    (cx.new(|_| AppState::new(io)), runtime)
}

fn task(n: u8, last_activity: u64) -> TaskInfo {
    TaskInfo {
        id: format!("0190f0e2-6c1e-7b1a-9f00-0000000000{n:02}")
            .parse::<TaskId>()
            .unwrap(),
        title: Some(format!("Task {n}")),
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
        status: TaskStatus::Idle,
        created: 0,
        last_activity,
        place: i64::try_from(last_activity).unwrap_or(i64::MAX),
        places: Vec::new(),
        account: concierge_core::AccountChoice::ThisMachineOnly,
        can_change_account: false,
        ensemblr_projects: Vec::new(),
    }
}

fn project(n: u8, name: &str) -> ProjectInfo {
    ProjectInfo {
        id: format!("0190f0e2-6c1e-7b1a-9f00-0000000001{n:02}")
            .parse::<ProjectId>()
            .unwrap(),
        name: name.to_owned(),
        folders: Vec::new(),
        read_only: Vec::new(),
        conflicts: Vec::new(),
        places: Vec::new(),
        account: concierge_core::AccountChoice::ThisMachineOnly,
        ensemblr_projects: Vec::new(),
    }
}

fn sidebar(app: &Entity<AppState>, cx: &TestAppContext) -> Vec<Option<String>> {
    app.read_with(cx, |app, _| {
        app.tasks()
            .unarchived()
            .map(|task| task.title.clone())
            .collect()
    })
}

#[gpui::test]
fn a_daemon_that_isnt_running_offers_to_try_again(cx: &mut TestAppContext) {
    let (app, _runtime) = app(cx);

    app.update(cx, |app, cx| {
        app.receive(
            ListFeed::Failed(ClientError::Unreachable {
                socket: PathBuf::from("/run/user/1000/concierge/daemon.sock"),
                source: io::Error::from(io::ErrorKind::ConnectionRefused),
            }),
            cx,
        );
    });

    app.read_with(cx, |app, _| {
        assert!(matches!(app.connection(), Connection::Unreachable { .. }));
        assert_eq!(app.notices()[0].remedy, Some(Remedy::Reconnect));
        assert!(app.client().is_none());
    });
}

#[gpui::test]
fn a_dropped_connection_reconnects_and_keeps_the_open_task(cx: &mut TestAppContext) {
    let (app, _runtime) = app(cx);
    let open = task(1, 10).id;
    app.update(cx, |app, cx| {
        app.receive(
            ListFeed::Event(TaskListEvent::Resubscribed(vec![task(1, 10)])),
            cx,
        );
        app.select(Some(open), cx);
        app.receive(ListFeed::Event(TaskListEvent::Disconnected), cx);
    });
    app.read_with(cx, |app, _| {
        assert_eq!(*app.connection(), Connection::Reconnecting);
    });

    app.update(cx, |app, cx| {
        app.receive(
            ListFeed::Event(TaskListEvent::Resubscribed(vec![task(1, 10), task(2, 20)])),
            cx,
        );
    });

    app.read_with(cx, |app, _| {
        assert_eq!(*app.connection(), Connection::Ready);
        assert_eq!(app.selected(), Some(open));
    });
    assert_eq!(
        sidebar(&app, cx),
        [Some("Task 2".to_owned()), Some("Task 1".to_owned())]
    );
}

#[gpui::test]
fn an_open_task_deleted_while_the_daemon_was_away_gives_way_to_the_welcome(
    cx: &mut TestAppContext,
) {
    let (app, _runtime) = app(cx);
    let open = task(1, 10).id;
    app.update(cx, |app, cx| {
        app.receive(
            ListFeed::Event(TaskListEvent::Resubscribed(vec![task(1, 10), task(2, 20)])),
            cx,
        );
        app.select(Some(open), cx);
        app.receive(ListFeed::Event(TaskListEvent::Disconnected), cx);
        app.receive(
            ListFeed::Event(TaskListEvent::Resubscribed(vec![task(2, 20)])),
            cx,
        );
    });

    app.read_with(cx, |app, _| assert_eq!(app.selection(), None));
}

#[gpui::test]
fn a_task_that_changes_moves_up_the_sidebar_and_redraws_it(cx: &mut TestAppContext) {
    let (app, _runtime) = app(cx);
    app.update(cx, |app, cx| {
        app.receive(
            ListFeed::Event(TaskListEvent::Resubscribed(vec![task(1, 10), task(2, 20)])),
            cx,
        );
    });
    let redraws = Rc::new(Cell::new(0));
    let counted = Rc::clone(&redraws);
    let _observing = cx.update(|cx| cx.observe(&app, move |_, _| counted.set(counted.get() + 1)));

    app.update(cx, |app, cx| {
        app.receive(ListFeed::Event(TaskListEvent::Changed(task(1, 30))), cx);
    });

    assert_eq!(redraws.get(), 1);
    assert_eq!(
        sidebar(&app, cx),
        [Some("Task 1".to_owned()), Some("Task 2".to_owned())]
    );
}

#[gpui::test]
fn a_new_chat_needs_the_daemon(cx: &mut TestAppContext) {
    let (app, _runtime) = app(cx);

    app.update(cx, AppState::new_chat);

    app.read_with(cx, |app, _| {
        assert!(!app.is_creating());
        assert_eq!(app.selected(), None);
    });
}

/// Asks for a detached Chat and returns what `deliver` was handed, or
/// `None` if it never ran.
fn ask_for_chat(
    app: &Entity<AppState>,
    taken: bool,
    cx: &mut TestAppContext,
) -> Rc<RefCell<Option<Result<TaskId, String>>>> {
    let delivered = Rc::new(RefCell::new(None));
    let sink = Rc::clone(&delivered);
    app.update(cx, |app, cx| {
        app.create_chat_detached(
            None,
            None,
            "What's on my calendar?".to_owned(),
            Vec::new(),
            move |created, _| {
                *sink.borrow_mut() = Some(created);
                taken
            },
            cx,
        );
    });
    cx.run_until_parked();
    delivered
}

#[gpui::test]
fn a_detached_chat_needs_the_daemon_and_leaves_the_main_window_alone(cx: &mut TestAppContext) {
    let (app, _runtime) = app(cx);

    let delivered = ask_for_chat(&app, true, cx);

    assert_eq!(
        delivered.borrow().clone(),
        Some(Err(NOT_CONNECTED.to_string()))
    );
    app.read_with(cx, |app, _| {
        assert!(!app.is_creating_detached());
        assert_eq!(app.selected(), None);
        assert_eq!(app.error(), None);
    });
}

#[gpui::test]
fn a_chat_made_after_the_panel_closed_still_clears_the_flag_and_lists_the_chat(
    cx: &mut TestAppContext,
) {
    let (app, _runtime) = app(cx);
    app.update(cx, |app, cx| {
        app.creating_detached = true;
        let made = std::future::ready(Some(Ok::<_, ClientError>(task(1, 10))));
        let gone = |_: Result<TaskId, String>, _: &mut gpui::App| false;
        AppState::finish_detached_chat(Ok(made), "Plan my week".to_owned(), Vec::new(), gone, cx);
    });
    cx.run_until_parked();

    app.read_with(cx, |app, _| {
        assert!(!app.is_creating_detached(), "the flag stayed set");
        assert_eq!(app.selected(), None);
    });
    assert_eq!(sidebar(&app, cx), [Some("Task 1".to_owned())]);
}

#[gpui::test]
fn a_chat_that_failed_clears_the_flag_and_tells_whoever_is_listening(cx: &mut TestAppContext) {
    let (app, _runtime) = app(cx);
    let delivered = Rc::new(RefCell::new(None));
    let sink = Rc::clone(&delivered);
    app.update(cx, |app, cx| {
        app.creating_detached = true;
        let failed = std::future::ready(Some(Err::<TaskInfo, _>(ClientError::Handshake(
            "refused".to_owned(),
        ))));
        let take = move |created: Result<TaskId, String>, _: &mut gpui::App| {
            *sink.borrow_mut() = Some(created);
            true
        };
        AppState::finish_detached_chat(Ok(failed), "Plan my week".to_owned(), Vec::new(), take, cx);
    });
    cx.run_until_parked();

    app.read_with(cx, |app, _| assert!(!app.is_creating_detached()));
    let told = delivered.borrow().clone().unwrap().unwrap_err();
    assert!(told.starts_with("Couldn't start a Chat"), "{told}");
}

#[gpui::test]
fn a_chat_that_failed_after_the_panel_closed_puts_the_question_back_in_the_new_chats_draft(
    cx: &mut TestAppContext,
) {
    let (app, _runtime) = app(cx);
    app.update(cx, |app, cx| {
        app.creating_detached = true;
        let failed = std::future::ready(Some(Err::<TaskInfo, _>(ClientError::Handshake(
            "refused".to_owned(),
        ))));
        let gone = |_: Result<TaskId, String>, _: &mut gpui::App| false;
        let files = vec![PathBuf::from("/tmp/calendar.ics")];
        AppState::finish_detached_chat(Ok(failed), "Plan my week".to_owned(), files, gone, cx);
    });
    cx.run_until_parked();

    app.read_with(cx, |app, _| {
        let draft = app.composer_draft(DraftFor::NewChat).unwrap();
        assert_eq!(draft.text(), "Plan my week");
        assert_eq!(draft.files(), [PathBuf::from("/tmp/calendar.ics")]);
    });
}

#[gpui::test]
fn a_question_the_new_chat_cant_send_after_the_panel_closed_waits_in_its_draft(
    cx: &mut TestAppContext,
) {
    let (app, _runtime) = app(cx);
    // The daemon refuses this Chat's messages, so the send doesn't go.
    let chat = TaskInfo {
        harness_missing: true,
        ..task(1, 0)
    };
    let id = chat.id;
    app.update(cx, |app, cx| {
        app.creating_detached = true;
        let made = std::future::ready(Some(Ok::<_, ClientError>(chat)));
        let gone = |_: Result<TaskId, String>, _: &mut gpui::App| false;
        let files = vec![PathBuf::from("/tmp/calendar.ics")];
        AppState::finish_detached_chat(Ok(made), "Plan my week".to_owned(), files, gone, cx);
    });
    cx.run_until_parked();

    app.read_with(cx, |app, _| {
        let draft = app.composer_draft(DraftFor::Task(id)).unwrap();
        assert_eq!(draft.text(), "Plan my week");
        assert_eq!(draft.files(), [PathBuf::from("/tmp/calendar.ics")]);
    });
}

#[gpui::test]
fn a_second_chat_asked_while_one_is_being_made_is_refused_without_clearing_the_flag(
    cx: &mut TestAppContext,
) {
    let (app, _runtime) = app(cx);
    app.update(cx, |app, cx| {
        app.creating_detached = true;
        let refused: Result<std::future::Ready<Option<Result<TaskInfo, ClientError>>>, _> =
            Err(super::ALREADY_STARTING.to_string());
        let nobody = |_: Result<TaskId, String>, _: &mut gpui::App| true;
        AppState::finish_detached_chat(refused, "Again".to_owned(), Vec::new(), nobody, cx);
    });
    cx.run_until_parked();

    // The first Chat is still being made; its own finish clears the flag.
    app.read_with(cx, |app, _| assert!(app.is_creating_detached()));
}

#[gpui::test]
fn a_hidden_hotkey_notice_stays_hidden(cx: &mut TestAppContext) {
    let (app, _runtime) = app(cx);
    let hotkey_notice = |app: &AppState| {
        app.notices()
            .iter()
            .any(|notice| notice.remedy == Some(Remedy::HideHotkeyNotice))
    };

    app.update(cx, |app, cx| {
        app.set_hotkey(
            Hotkey::Unavailable {
                reason: "no portal".to_owned(),
            },
            cx,
        );
    });
    app.read_with(cx, |app, _| assert!(hotkey_notice(app)));

    app.update(cx, AppState::hide_hotkey_notice);
    app.read_with(cx, |app, _| assert!(!hotkey_notice(app)));
}

#[gpui::test]
fn creating_a_project_without_the_daemon_says_so(cx: &mut TestAppContext) {
    let (app, _runtime) = app(cx);

    app.update(cx, |app, cx| {
        app.create_project(Name::new("Taxes").unwrap(), None, cx);
    });

    app.read_with(cx, |app, _| {
        assert_eq!(app.error(), Some(NOT_CONNECTED.get()));
        assert_eq!(app.projects().iter().count(), 0);
    });
}

#[gpui::test]
fn a_new_cowork_task_needs_the_daemon_before_asking_for_a_folder(cx: &mut TestAppContext) {
    let (app, _runtime) = app(cx);

    app.update(cx, AppState::new_cowork_task);
    cx.run_until_parked();

    app.read_with(cx, |app, _| {
        assert!(!app.is_creating());
        assert_eq!(app.selected(), None);
    });
    assert!(!cx.did_prompt_for_paths());
}

#[gpui::test]
fn a_new_task_in_a_project_needs_the_daemon(cx: &mut TestAppContext) {
    let (app, _runtime) = app(cx);
    let taxes = project(1, "Taxes");

    app.update(cx, |app, cx| app.new_project_task(taxes.id, cx));

    app.read_with(cx, |app, _| {
        assert_eq!(app.error(), Some(NOT_CONNECTED.get()));
        assert!(!app.is_creating());
        assert_eq!(app.selected(), None);
    });
}

#[gpui::test]
fn a_task_in_an_unknown_project_asks_for_one_project_read_not_one_per_update(
    cx: &mut TestAppContext,
) {
    let (app, _runtime) = app(cx);
    let in_taxes = TaskInfo {
        project: Some(project(1, "Taxes").id),
        ..task(1, 10)
    };

    // No daemon answers here, so a read can't really start: this checks
    // the decision to start one.
    app.update(cx, |app, _| {
        assert!(app.needs_project_load(&in_taxes));
        assert!(!app.needs_project_load(&task(2, 20)));

        app.loading_projects = Some(Task::ready(()));
        assert!(!app.needs_project_load(&in_taxes));

        app.loading_projects = None;
        app.projects.reset(vec![project(1, "Taxes")]);
        assert!(!app.needs_project_load(&in_taxes));
    });
}

#[gpui::test]
fn a_new_chat_waits_for_the_folder_chooser_and_the_task_being_created(cx: &mut TestAppContext) {
    let (app, _runtime) = app(cx);

    app.update(cx, |app, cx| {
        app.choosing = true;
        app.new_chat(cx);
        app.new_project_task(project(1, "Taxes").id, cx);
        app.creating = true;
        app.choosing = false;
        app.new_chat(cx);
    });

    app.read_with(cx, |app, _| {
        assert!(app.is_busy());
        assert_eq!(app.error(), None);
    });
}

#[gpui::test]
fn a_task_started_while_another_is_being_created_says_so(cx: &mut TestAppContext) {
    let (app, _runtime) = app(cx);

    app.update(cx, |app, cx| {
        app.creating = true;
        app.start_task("Couldn't start a Chat", None, Vec::new(), cx);
    });

    app.read_with(cx, |app, _| {
        assert_eq!(app.error(), Some("Concierge is already starting a Task."));
    });
}

/// An app connected to `fake`, which refuses everything: what a request
/// that shouldn't go out would be answered with.
pub(crate) fn connected(fake: &FakeDaemon, cx: &mut TestAppContext) -> (Entity<AppState>, Runtime) {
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
    (app, runtime)
}

#[gpui::test]
fn while_a_session_runs_no_task_is_started_and_no_folder_chosen(cx: &mut TestAppContext) {
    let fake = FakeDaemon::start(|_| refused("unsupported", "not in this test"));
    let (app, _runtime) = connected(&fake, cx);
    app.update(cx, |app, cx| {
        app.set_computer_use_session(Some(task(1, 0).id), cx);
    });

    for start in [
        AppState::new_chat as fn(&mut AppState, &mut gpui::Context<'_, AppState>),
        AppState::new_cowork_task,
        |app, cx| app.new_project_task(project(1, "Taxes").id, cx),
        |app, cx| {
            app.attach_project_folder(project(1, "Taxes").id, FolderMode::ReadAndWrite, cx);
        },
    ] {
        app.update(cx, AppState::dismiss_error);
        app.update(cx, start);
        cx.run_until_parked();

        app.read_with(cx, |app, _| {
            assert!(app.start_blocked());
            assert!(!app.is_busy());
            assert_eq!(app.error(), Some(HELD_BACK.get()));
            assert_eq!(app.selected(), None);
        });
        assert!(!cx.did_prompt_for_paths());
    }
    assert_eq!(fake.requests("create_task").len(), 0);
    assert_eq!(fake.requests("attach_project_folder").len(), 0);

    // Once the session ends, a Chat can be started again.
    app.update(cx, |app, cx| app.set_computer_use_session(None, cx));
    app.read_with(cx, |app, _| assert!(!app.start_blocked()));
}

#[gpui::test]
fn while_a_session_runs_the_quick_panel_gets_no_new_chat_and_the_notice_stays_clear(
    cx: &mut TestAppContext,
) {
    let fake = FakeDaemon::start(|_| refused("unsupported", "not in this test"));
    let (app, _runtime) = connected(&fake, cx);
    app.update(cx, |app, cx| {
        app.set_computer_use_session(Some(task(1, 0).id), cx);
    });

    let delivered = ask_for_chat(&app, true, cx);

    assert_eq!(delivered.borrow().clone(), Some(Err(HELD_BACK.to_string())));
    app.read_with(cx, |app, _| {
        assert!(!app.is_creating_detached());
        assert_eq!(app.error(), None);
    });
    assert_eq!(fake.requests("create_task").len(), 0);
}

#[gpui::test]
fn the_layout_the_user_leaves_is_the_one_the_next_run_opens_with(cx: &mut TestAppContext) {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("concierge/main-window.json");
    let first = task(1, 0).id;
    let second = task(2, 0).id;
    let (app, _runtime) = app(cx);
    app.update(cx, |app, cx| {
        app.restore_layout(LayoutFile::at(path.clone()), cx);
        app.toggle_sidebar(cx);
        app.toggle_outputs(first, cx);
    });
    cx.run_until_parked();

    let (next_run, _next_runtime) = self::app(cx);
    next_run.update(cx, |app, cx| app.restore_layout(LayoutFile::at(path), cx));
    next_run.read_with(cx, |app, _| {
        assert!(app.layout().sidebar_hidden());
        assert!(app.layout().outputs_hidden(first));
        assert!(!app.layout().outputs_hidden(second));
    });
}

#[gpui::test]
fn a_damaged_layout_file_opens_with_everything_shown(cx: &mut TestAppContext) {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("main-window.json");
    std::fs::write(&path, "not json").unwrap();
    let (app, _runtime) = app(cx);

    app.update(cx, |app, cx| {
        app.restore_layout(LayoutFile::at(path.clone()), cx);
    });
    app.read_with(cx, |app, _| assert_eq!(*app.layout(), Layout::default()));

    // The next change writes over the damage.
    app.update(cx, AppState::toggle_sidebar);
    cx.run_until_parked();
    assert!(LayoutFile::at(path).load().unwrap().sidebar_hidden());
}

/// A daemon with Claude Code and Codex installed, Codex the default, that
/// starts every Task asked for, so the test can read what it was asked.
fn daemon_with_both_harnesses() -> FakeDaemon {
    FakeDaemon::start(|request| match request["type"].as_str() {
        Some("new_task_defaults") => json!({"ok": {
            "type": "new_task_defaults",
            "defaults": {
                "access": "full_access",
                "approval_mode": "ask",
                "grants": [],
                "follow_last_choice": true,
                "harness": "codex",
            },
            "models": [],
            "installed_harnesses": ["claude-code", "codex"],
            "starred_models": [],
            "harness_models": [],
        }}),
        Some("create_task") => json!({"ok": {
            "type": "task",
            "task": task(1, 0),
        }}),
        _ => refused("unsupported", "not in this test"),
    })
}

#[gpui::test]
fn a_new_task_starts_on_the_default_harness(cx: &mut TestAppContext) {
    let fake = daemon_with_both_harnesses();
    let (app, _runtime) = connected(&fake, cx);
    wait_until(cx, |cx| {
        app.read_with(cx, |app, _| !app.new_task_harness().offered().is_empty())
    });

    app.update(cx, AppState::new_chat);
    wait_until(cx, |cx| app.read_with(cx, |app, _| !app.is_creating()));

    let started = fake.requests("create_task");
    let harnesses: Vec<&serde_json::Value> = started.iter().map(|sent| &sent["harness"]).collect();
    assert_eq!(harnesses, [&json!("codex")]);
}

/// A daemon with both Harnesses installed, Claude Code signed out and Codex
/// ready, whose saved default is `saved`; it starts every Task asked for.
fn daemon_with_claude_signed_out(saved: Option<&'static str>) -> FakeDaemon {
    let program = |name: &str| format!("/home/ada/.local/bin/{name}");
    FakeDaemon::start(move |request| match request["type"].as_str() {
        Some("new_task_defaults") => json!({"ok": {
            "type": "new_task_defaults",
            "defaults": {
                "access": "full_access",
                "approval_mode": "ask",
                "grants": [],
                "follow_last_choice": true,
                "harness": saved,
            },
            "models": [],
            "installed_harnesses": ["claude-code", "codex"],
            "starred_models": [],
            "harness_models": [],
        }}),
        Some("check_setup") => json!({"ok": {"type": "setup", "check": {
            "claude": {
                "status": {"state": "logged_out"},
                "program": program("claude"),
                "version": "2.1.296",
                "oldest_supported": "2.1.290",
                "outdated": false,
                "account": null,
                "sign_in": null,
                "fixes": {"install_ways": [], "install": null},
                "restarting": false,
            },
            "harnesses": [{
                "harness": "codex",
                "status": {"state": "ready"},
                "program": program("codex"),
                "version": "0.163.0",
                "oldest_supported": "0.163.0",
                "outdated": false,
                "sign_in": null,
                "restarting": false,
            }],
        }}}),
        Some("create_task") => json!({"ok": {"type": "task", "task": task(1, 0)}}),
        _ => refused("unsupported", "not in this test"),
    })
}

#[gpui::test]
fn a_new_task_skips_a_signed_out_harness_for_a_ready_one(cx: &mut TestAppContext) {
    for saved in [None, Some("claude-code")] {
        let fake = daemon_with_claude_signed_out(saved);
        let (app, _runtime) = connected(&fake, cx);
        app.update(cx, AppState::check_setup);
        wait_until(cx, |cx| {
            app.read_with(cx, |app, _| {
                app.claude().is_some() && !app.new_task_harness().offered().is_empty()
            })
        });

        app.update(cx, AppState::new_chat);
        wait_until(cx, |cx| app.read_with(cx, |app, _| !app.is_creating()));

        let started = fake.requests("create_task");
        let harnesses: Vec<&serde_json::Value> =
            started.iter().map(|sent| &sent["harness"]).collect();
        assert_eq!(harnesses, [&json!("codex")], "saved default {saved:?}");
    }
}

#[gpui::test]
fn a_detached_chat_starts_on_the_harness_it_is_asked_for_else_the_default(cx: &mut TestAppContext) {
    let fake = daemon_with_both_harnesses();
    let (app, _runtime) = connected(&fake, cx);
    wait_until(cx, |cx| {
        app.read_with(cx, |app, _| !app.new_task_harness().offered().is_empty())
    });

    for harness in [Some(concierge_core::Harness::ClaudeCode), None] {
        app.update(cx, |app, cx| {
            app.create_chat_detached(harness, None, "Hi".to_owned(), Vec::new(), |_, _| true, cx);
        });
        wait_until(cx, |cx| {
            app.read_with(cx, |app, _| !app.is_creating_detached())
        });
    }

    let started = fake.requests("create_task");
    let harnesses: Vec<&serde_json::Value> = started.iter().map(|sent| &sent["harness"]).collect();
    assert_eq!(harnesses, [&json!("claude-code"), &json!("codex")]);
}

#[gpui::test]
fn a_project_folder_made_read_only_goes_to_the_daemon_for_the_project(cx: &mut TestAppContext) {
    let fake = FakeDaemon::start(|request| match request["type"].as_str() {
        Some("set_folder_mode") => done(),
        Some("list_projects") => json!({"ok": {"type": "projects", "projects": []}}),
        _ => refused("unsupported", "not in this test"),
    });
    let (app, _runtime) = connected(&fake, cx);
    let taxes = project(1, "Taxes").id;

    app.update(cx, |app, cx| {
        app.set_project_folder_mode(taxes, "/home/me/Taxes".into(), FolderMode::ReadOnly, cx);
    });
    wait_until(cx, |_| !fake.requests("set_folder_mode").is_empty());

    assert_eq!(
        fake.requests("set_folder_mode"),
        [json!({
            "type": "set_folder_mode",
            "target": {"type": "project", "id": taxes.to_string()},
            "folder": "/home/me/Taxes",
            "read_only": true
        })]
    );
}

#[gpui::test]
fn a_narrow_window_folds_the_sidebar_and_its_toggle_opens_it(cx: &mut TestAppContext) {
    let (app, _runtime) = app(cx);
    app.update(cx, |app, cx| {
        app.fit_window(1280.);
        assert!(app.sidebar_shown());

        app.fit_window(800.);
        assert!(!app.sidebar_shown());
        app.toggle_sidebar(cx);
        assert!(app.sidebar_shown());
        // The saved layout keeps the sidebar for wide windows.
        assert!(!app.layout().sidebar_hidden());

        app.fit_window(1280.);
        assert!(app.sidebar_shown());
    });
}
