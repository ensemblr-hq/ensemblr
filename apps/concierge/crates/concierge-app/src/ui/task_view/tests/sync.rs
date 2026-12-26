//! The Task view under the Sync server: a turn at work on another Machine,
//! the messages held for it, the warning about Folders this Machine hasn't
//! mapped, Outputs it doesn't have, and a Project's Conflict copies
//! (ADR 0075 to 0077).

use concierge_client::{
    ClaudeOptions, FolderPlace, HeldMessage, ProjectInfo, TaskInfo, TaskState, TaskStatus, Update,
};
use concierge_core::ProjectId;
use gpui::{Entity, Modifiers, TestAppContext, VisualTestContext};
use serde_json::json;

use super::{Kept, attach, draw, history, info, shown, task_view};
use crate::desktop::Action;
use crate::model::rows::Row;
use crate::state::app::ListFeed;
use crate::state::fake_daemon::{FakeDaemon, refused, wait_until};
use crate::state::task::{TaskFeed, TaskModel};
use crate::ui::outputs::file_location;

const PROJECT: &str = "0190f0e2-6c1e-7b1a-9f00-0000000000bb";

fn place(folder: &str, here: Option<&str>) -> FolderPlace {
    FolderPlace {
        folder: folder.into(),
        here: here.map(Into::into),
        attached_on: None,
    }
}

/// Attaches an empty history to `task`, with `held` waiting.
fn attach_task(
    model: &Entity<TaskModel>,
    task: TaskInfo,
    held: &[HeldMessage],
    cx: &mut VisualTestContext,
) {
    model.update(cx, |model, cx| {
        model.receive(
            TaskFeed::Attached {
                history: Vec::new(),
                state: Box::new(TaskState {
                    task,
                    last_entry: None,
                    partial: None,
                    prompts: Vec::new(),
                    questions: Vec::new(),
                    options: ClaudeOptions::default(),
                    context_window: None,
                    subagents: Vec::new(),
                    held: held.to_vec(),
                    waiting: Vec::new(),
                    sharing: concierge_client::Sharing::default(),
                    typing: Vec::new(),
                }),
            },
            cx,
        );
    });
}

fn elsewhere() -> TaskStatus {
    TaskStatus::Elsewhere {
        machine: "desktop".to_owned(),
        by: None,
    }
}

#[gpui::test]
fn a_task_at_work_on_another_machine_says_so_under_the_history(cx: &mut TestAppContext) {
    let (view, model, cx, kept) = task_view(cx);
    attach(&model, history(kept.files.path()), elsewhere(), cx);
    draw(cx);

    // The title bar's mark beside the name is tested with the marks.
    assert!(cx.debug_bounds("elsewhere-row").is_some());
    // It isn't at work here.
    assert!(cx.debug_bounds("working-spinner").is_none());
    assert!(
        shown(&view, cx)
            .iter()
            .any(|row| matches!(row, Row::Elsewhere { machine, .. } if machine == "desktop"))
    );

    model.update(cx, |model, cx| {
        model.receive(
            TaskFeed::Update(Update::Status {
                status: TaskStatus::Idle,
            }),
            cx,
        );
    });
    draw(cx);
    assert!(cx.debug_bounds("elsewhere-mark").is_none());
    assert!(cx.debug_bounds("elsewhere-row").is_none());
}

#[gpui::test]
fn held_messages_show_as_waiting_bubbles_until_the_daemon_lets_them_go(cx: &mut TestAppContext) {
    let (view, model, cx, _kept) = task_view(cx);
    let hold = HeldMessage {
        text: "Hold this".to_owned(),
        attachments: Vec::new(),
    };
    attach_task(&model, info(elsewhere()), &[hold], cx);
    draw(cx);

    assert!(
        shown(&view, cx)
            .iter()
            .any(|row| matches!(row, Row::Held { text, .. } if text == "Hold this"))
    );
    assert!(cx.debug_bounds("held-message").is_some());

    model.update(cx, |model, cx| {
        model.receive(
            TaskFeed::Update(Update::HeldChanged { held: Vec::new() }),
            cx,
        );
    });
    draw(cx);
    assert!(
        !shown(&view, cx)
            .iter()
            .any(|row| matches!(row, Row::Held { .. }))
    );
}

#[gpui::test]
fn a_held_message_shows_its_attachments_as_file_chips(cx: &mut TestAppContext) {
    let (view, model, cx, kept) = task_view(cx);
    let receipt = kept.files.path().join("receipt.pdf");
    std::fs::write(&receipt, "%PDF-1.4").unwrap();
    let hold = HeldMessage {
        text: "File this".to_owned(),
        attachments: vec![receipt],
    };
    attach_task(&model, info(elsewhere()), &[hold], cx);
    draw(cx);

    assert!(cx.debug_bounds("held-message").is_some());
    let row = shown(&view, cx)
        .iter()
        .position(|row| matches!(row, Row::Held { .. }))
        .unwrap();
    // The file is a chip beside the bubble, as in a message that was sent.
    let chip: &'static str = Box::leak(format!("sent-{}-0", usize::MAX - row).into_boxed_str());
    assert!(cx.debug_bounds(chip).is_some());
}

#[gpui::test]
fn the_composer_warns_about_a_folder_with_no_path_here_before_anything_is_sent(
    cx: &mut TestAppContext,
) {
    let (_view, model, cx, _kept) = task_view(cx);
    let task = TaskInfo {
        folders: vec!["/home/ada/Receipts".into(), "/home/ada/Done".into()],
        read_only: Vec::new(),
        places: vec![
            place("/home/ada/Receipts", None),
            place("/home/ada/Done", Some("/Users/ada/Done")),
        ],
        ..info(TaskStatus::Idle)
    };
    attach_task(&model, task, &[], cx);
    draw(cx);

    assert!(cx.debug_bounds("unmapped-folders").is_some());

    // Once the Folder is mapped the warning goes.
    let mapped = TaskInfo {
        folders: vec!["/home/ada/Receipts".into()],
        read_only: Vec::new(),
        places: vec![place("/home/ada/Receipts", Some("/Users/ada/Receipts"))],
        ..info(TaskStatus::Idle)
    };
    model.update(cx, |model, cx| {
        model.receive(TaskFeed::Update(Update::TaskChanged { task: mapped }), cx);
    });
    draw(cx);
    assert!(cx.debug_bounds("unmapped-folders").is_none());
}

/// Connects the app `model` belongs to to `fake`.
fn connect(model: &Entity<TaskModel>, fake: &FakeDaemon, kept: &Kept, cx: &mut VisualTestContext) {
    let client = fake.client(&kept.runtime, cx);
    let app = model.read_with(cx, |model, _| model.app().clone());
    app.update(cx, |app, cx| {
        app.receive(
            ListFeed::Connected {
                client,
                tasks: Vec::new(),
            },
            cx,
        );
    });
}

#[gpui::test]
fn an_output_only_another_machine_has_shows_where_it_is_and_opens_nothing(cx: &mut TestAppContext) {
    let (_view, model, cx, kept) = task_view(cx);
    let files = kept.files.path().to_path_buf();
    let chart = files.join("chart.png");
    let listed = chart.clone();
    let fake = FakeDaemon::start(move |request| match request["type"].as_str() {
        Some("outputs") => json!({"ok": {"type": "outputs", "outputs": [
            {"path": listed, "change": "created", "work_file": false, "elsewhere": "desktop"},
        ]}}),
        _ => refused("unsupported", "not in this test"),
    });
    connect(&model, &fake, &kept, cx);
    attach(&model, history(&files), TaskStatus::Idle, cx);
    wait_until(cx, |cx| {
        model.read_with(cx, |model, _| !model.elsewhere_files().is_empty())
    });
    draw(cx);

    // The picture's tile and the panel's row, which both open nothing.
    let tile = cx.debug_bounds("elsewhere-output").unwrap();
    cx.simulate_click(tile.center(), Modifiers::none());
    cx.run_until_parked();
    let app = model.read_with(cx, |model, _| model.app().clone());
    assert_eq!(app.read_with(cx, |app, _| app.desktop_asked().to_vec()), []);
    // What they say is where the file is: the Machine, not a folder.
    let (tooltip, line) = file_location(&chart, Some("desktop"));
    assert_eq!(tooltip, format!("On desktop: {}", chart.display()));
    assert_eq!(line, "On desktop");
}

#[gpui::test]
fn a_project_with_conflict_copies_shows_a_badge_by_its_tasks_title(cx: &mut TestAppContext) {
    let (_view, model, cx, _kept) = task_view(cx);
    let id: ProjectId = PROJECT.parse().unwrap();
    let app = model.read_with(cx, |model, _| model.app().clone());
    let project = |conflicts: Vec<std::path::PathBuf>| ProjectInfo {
        id,
        name: "Taxes".to_owned(),
        folders: Vec::new(),
        read_only: Vec::new(),
        places: Vec::new(),
        conflicts,
        account: concierge_core::AccountChoice::ThisMachineOnly,
        ensemblr_projects: Vec::new(),
    };
    app.update(cx, |app, cx| {
        app.projects_loaded(vec![project(Vec::new())], cx);
    });
    attach_task(
        &model,
        TaskInfo {
            project: Some(id),
            ..info(TaskStatus::Idle)
        },
        &[],
        cx,
    );
    draw(cx);
    assert!(cx.debug_bounds("conflict-badge").is_none());

    let copy = std::path::PathBuf::from("/home/ada/Taxes/CLAUDE.conflict-laptop.md");
    app.update(cx, |app, cx| {
        app.projects_loaded(vec![project(vec![copy.clone()])], cx);
    });
    draw(cx);
    let badge = cx.debug_bounds("conflict-badge").unwrap();

    // The menu lists the copy by its file name, and a click opens the file
    // at the path the daemon gave: not through the Instructions, which the
    // daemon would create.
    cx.simulate_click(badge.center(), Modifiers::none());
    draw(cx);
    let item = cx.debug_bounds("conflict-copy-0").unwrap();
    cx.simulate_click(item.center(), Modifiers::none());
    cx.run_until_parked();

    let asked = app.read_with(cx, |app, _| app.desktop_asked().to_vec());
    assert_eq!(asked, [Action::Open(copy)]);
}
