//! A Task under the Sync server: messages held while another Machine runs a
//! turn, Folders this Machine hasn't mapped, and Outputs it doesn't have
//! (ADR 0076, ADR 0077).

use concierge_client::{
    FolderPlace, FolderTarget, HeldMessage, ProjectInfo, TaskInfo, TaskStatus, Update,
};
use concierge_core::{AccessLevel, ProjectId, TaskId};
use gpui::TestAppContext;
use serde_json::json;

use super::refresh::Refresh;
use super::tests::{TASK, attached, connected, info};
use super::{Refused, TaskFeed, TaskModel};
use crate::state::fake_daemon::{FakeDaemon, done, refused, wait_until};

const PROJECT: &str = "0190f0e2-6c1e-7b1a-9f00-0000000000bb";

fn place(folder: &str, here: Option<&str>, attached_on: Option<&str>) -> FolderPlace {
    FolderPlace {
        folder: folder.into(),
        here: here.map(Into::into),
        attached_on: attached_on.map(str::to_owned),
    }
}

fn project(places: Vec<FolderPlace>) -> ProjectInfo {
    ProjectInfo {
        id: PROJECT.parse().unwrap(),
        name: "Taxes".to_owned(),
        folders: places.iter().map(|place| place.folder.clone()).collect(),
        read_only: Vec::new(),
        places,
        conflicts: Vec::new(),
        account: concierge_core::AccountChoice::ThisMachineOnly,
        ensemblr_projects: Vec::new(),
    }
}

fn held(text: &str, files: &[&str]) -> HeldMessage {
    HeldMessage {
        text: text.to_owned(),
        attachments: files.iter().map(Into::into).collect(),
    }
}

/// `model` told its Task is `task`, as an update says.
fn changed(model: &gpui::Entity<TaskModel>, task: TaskInfo, cx: &mut TestAppContext) {
    model.update(cx, |model, cx| {
        model.receive(TaskFeed::Update(Update::TaskChanged { task }), cx);
    });
}

#[gpui::test]
fn held_messages_follow_the_daemons_list_as_it_changes(cx: &mut TestAppContext) {
    let (model, _runtime) = attached(cx);

    model.update(cx, |model, cx| {
        model.receive(
            TaskFeed::Update(Update::HeldChanged {
                held: vec![held("First", &[]), held("Second", &["/scratch/a.pdf"])],
            }),
            cx,
        );
    });
    model.read_with(cx, |model, _| {
        assert_eq!(
            model.timeline().held(),
            [held("First", &[]), held("Second", &["/scratch/a.pdf"])]
        );
    });

    model.update(cx, |model, cx| {
        model.receive(
            TaskFeed::Update(Update::HeldChanged {
                held: vec![held("Second", &["/scratch/a.pdf"])],
            }),
            cx,
        );
    });
    model.read_with(cx, |model, _| {
        assert_eq!(
            model.timeline().held(),
            [held("Second", &["/scratch/a.pdf"])]
        );
    });
}

#[gpui::test]
fn a_task_at_work_on_another_machine_says_so_and_is_not_on_a_turn_here(cx: &mut TestAppContext) {
    let (model, _runtime) = attached(cx);

    model.update(cx, |model, cx| {
        model.receive(
            TaskFeed::Update(Update::Status {
                status: TaskStatus::Elsewhere {
                    machine: "desktop".to_owned(),
                    by: None,
                },
            }),
            cx,
        );
    });

    model.read_with(cx, |model, _| {
        assert_eq!(model.timeline().elsewhere(), Some("desktop"));
        assert!(!model.is_on_a_turn());
        assert!(model.info().is_some_and(|info| info.status.is_elsewhere()));
    });
}

#[gpui::test]
fn the_folders_of_the_task_and_its_project_with_no_path_here_are_unmapped(cx: &mut TestAppContext) {
    let (model, _runtime) = attached(cx);
    let id: ProjectId = PROJECT.parse().unwrap();
    let app = model.read_with(cx, |model, _| model.app().clone());
    app.update(cx, |app, cx| {
        app.projects_loaded(
            vec![project(vec![
                place("/home/ada/Taxes", None, Some("desktop")),
                place("/home/ada/Done", Some("/Users/ada/Done"), None),
            ])],
            cx,
        );
    });
    changed(
        &model,
        TaskInfo {
            project: Some(id),
            folders: vec!["/home/ada/Scans".into(), "/home/ada/Inbox".into()],
            read_only: Vec::new(),
            places: vec![
                place("/home/ada/Scans", None, None),
                place("/home/ada/Inbox", Some("/Users/ada/Inbox"), None),
            ],
            ..info(TaskStatus::Idle)
        },
        cx,
    );

    let unmapped = model.read_with(cx, TaskModel::unmapped_folders);

    let found: Vec<_> = unmapped
        .iter()
        .map(|folder| (folder.name(), folder.target))
        .collect();
    assert_eq!(
        found,
        [
            ("Taxes".to_owned(), FolderTarget::Project { id }),
            (
                "Scans".to_owned(),
                FolderTarget::Task {
                    id: TASK.parse::<TaskId>().unwrap()
                }
            ),
        ]
    );
    assert_eq!(unmapped[0].attached_on.as_deref(), Some("desktop"));

    // Mapping the last one leaves nothing to warn about.
    changed(
        &model,
        TaskInfo {
            places: vec![place("/home/ada/Scans", Some("/Users/ada/Scans"), None)],
            folders: vec!["/home/ada/Scans".into()],
            read_only: Vec::new(),
            ..info(TaskStatus::Idle)
        },
        cx,
    );
    app.update(cx, |app, cx| {
        app.projects_loaded(
            vec![project(vec![place(
                "/home/ada/Taxes",
                Some("/Users/ada/Taxes"),
                None,
            )])],
            cx,
        );
    });
    model.read_with(cx, |model, cx| {
        assert_eq!(model.unmapped_folders(cx), []);
    });
}

/// A daemon that refuses a message for unmapped Folders unless it is told to
/// send past them.
fn strict_daemon() -> FakeDaemon {
    FakeDaemon::start(|request| match request["type"].as_str() {
        Some("send_message") if request["without_unmapped"] == json!(true) => done(),
        Some("send_message") => refused("unmapped_folders", "Receipts isn't on this Machine."),
        _ => refused("unsupported", "not in this test"),
    })
}

#[gpui::test]
fn a_message_refused_for_unmapped_folders_stays_in_the_history_and_raises_the_warning(
    cx: &mut TestAppContext,
) {
    let fake = strict_daemon();
    let (model, _runtime) = connected(&fake, cx);

    let sent = model.update(cx, |model, cx| {
        model.send(
            "Sort them".to_owned(),
            Vec::new(),
            Refused::StaysInHistory,
            cx,
        )
    });
    assert!(sent);
    wait_until(cx, |cx| model.read_with(cx, |model, _| !model.is_sending()));

    model.read_with(cx, |model, _| {
        let [pending] = model.timeline().pending() else {
            panic!("the message should stay in the history");
        };
        assert_eq!(pending.text, "Sort them");
        assert!(pending.unmapped);
        assert_eq!(
            pending.failed.as_deref(),
            Some("Receipts isn't on this Machine.")
        );
        assert_eq!(
            model.unmapped_refusal(),
            Some("Receipts isn't on this Machine.")
        );
    });
    let requests = fake.requests("send_message");
    assert_eq!(requests.len(), 1);
    assert_ne!(requests[0]["without_unmapped"], json!(true));
}

#[gpui::test]
fn sending_without_the_unmapped_folders_goes_once_and_clears_the_warning(cx: &mut TestAppContext) {
    let fake = strict_daemon();
    let (model, _runtime) = connected(&fake, cx);
    model.update(cx, |model, cx| {
        model.send(
            "Sort them".to_owned(),
            Vec::new(),
            Refused::StaysInHistory,
            cx,
        );
    });
    wait_until(cx, |cx| model.read_with(cx, |model, _| !model.is_sending()));

    let resent = model.update(cx, TaskModel::resend_refused_without_unmapped);
    assert!(resent);
    wait_until(cx, |cx| model.read_with(cx, |model, _| !model.is_sending()));

    model.read_with(cx, |model, _| {
        assert_eq!(model.unmapped_refusal(), None);
        assert_eq!(model.error(), None);
        // Waiting for the daemon's copy, no longer refused.
        assert!(
            model
                .timeline()
                .pending()
                .iter()
                .all(|p| p.failed.is_none())
        );
    });
    let requests = fake.requests("send_message");
    assert_eq!(requests.len(), 2);
    assert_eq!(requests[1]["without_unmapped"], json!(true));
    assert_eq!(requests[1]["text"], json!("Sort them"));

    // Going without them counted for that message only: the next one goes
    // as the default again, and the daemon refuses it the same way.
    model.update(cx, |model, cx| {
        model.send(
            "And these".to_owned(),
            Vec::new(),
            Refused::StaysInHistory,
            cx,
        );
    });
    wait_until(cx, |cx| model.read_with(cx, |model, _| !model.is_sending()));
    let requests = fake.requests("send_message");
    assert_eq!(requests.len(), 3);
    assert_eq!(requests[2]["text"], json!("And these"));
    assert_ne!(requests[2]["without_unmapped"], json!(true));
    model.read_with(cx, |model, _| {
        assert!(model.timeline().pending().iter().any(|p| p.unmapped));
    });
}

#[gpui::test]
fn a_message_sent_past_unmapped_folders_carries_the_flag_and_the_default_does_not(
    cx: &mut TestAppContext,
) {
    let fake = strict_daemon();
    let (model, _runtime) = connected(&fake, cx);

    model.update(cx, |model, cx| {
        model.send_with(
            "Anyway".to_owned(),
            Vec::new(),
            Refused::StaysInHistory,
            true,
            cx,
        );
    });
    wait_until(cx, |cx| model.read_with(cx, |model, _| !model.is_sending()));

    let requests = fake.requests("send_message");
    assert_eq!(requests[0]["without_unmapped"], json!(true));
    model.read_with(cx, |model, _| assert_eq!(model.unmapped_refusal(), None));

    // The default carries no flag, so the daemon refuses it.
    model.update(cx, |model, cx| {
        model.send(
            "As usual".to_owned(),
            Vec::new(),
            Refused::StaysInHistory,
            cx,
        );
    });
    wait_until(cx, |cx| model.read_with(cx, |model, _| !model.is_sending()));
    let requests = fake.requests("send_message");
    assert_eq!(requests[1]["text"], json!("As usual"));
    assert_ne!(requests[1]["without_unmapped"], json!(true));
    model.read_with(cx, |model, _| {
        assert!(model.unmapped_refusal().is_some());
    });
}

#[gpui::test]
fn mapping_a_task_folder_sends_the_chosen_directory_and_forgetting_sends_none(
    cx: &mut TestAppContext,
) {
    let fake = FakeDaemon::start(|request| match request["type"].as_str() {
        Some("map_folder") => done(),
        _ => refused("unsupported", "not in this test"),
    });
    let (model, _runtime) = connected(&fake, cx);
    let target = FolderTarget::Task {
        id: TASK.parse().unwrap(),
    };

    model.update(cx, |model, cx| {
        model.map_folder(target, "/home/ada/Scans".into(), cx);
    });
    cx.run_until_parked();
    assert!(cx.did_prompt_for_paths());
    cx.simulate_path_prompt_response(|options| {
        assert!(options.directories && !options.files);
        Some(vec!["/Users/ada/Scans".into()])
    });
    wait_until(cx, |_| fake.requests("map_folder").len() == 1);

    model.update(cx, |model, cx| {
        model.forget_mapping(target, "/home/ada/Scans".into(), cx);
    });
    wait_until(cx, |_| fake.requests("map_folder").len() == 2);

    let requests = fake.requests("map_folder");
    assert_eq!(requests[0]["target"]["type"], json!("task"));
    assert_eq!(requests[0]["target"]["id"], json!(TASK));
    assert_eq!(requests[0]["folder"], json!("/home/ada/Scans"));
    assert_eq!(requests[0]["path"], json!("/Users/ada/Scans"));
    assert_eq!(requests[1]["path"], json!(null));
}

#[gpui::test]
fn a_cancelled_map_sends_nothing(cx: &mut TestAppContext) {
    let fake = FakeDaemon::start(|_| done());
    let (model, _runtime) = connected(&fake, cx);

    model.update(cx, |model, cx| {
        model.map_folder(
            FolderTarget::Task {
                id: TASK.parse().unwrap(),
            },
            "/home/ada/Scans".into(),
            cx,
        );
    });
    cx.run_until_parked();
    cx.simulate_path_prompt_response(|_| None);
    cx.run_until_parked();

    assert_eq!(fake.requests("map_folder"), Vec::<serde_json::Value>::new());
    model.read_with(cx, |model, _| assert_eq!(model.error(), None));
}

#[gpui::test]
fn mapping_a_project_folder_reads_the_projects_again(cx: &mut TestAppContext) {
    let fake = FakeDaemon::start(|request| match request["type"].as_str() {
        Some("map_folder") => done(),
        Some("list_projects") => json!({"ok": {"type": "projects", "projects": []}}),
        _ => refused("unsupported", "not in this test"),
    });
    let (model, _runtime) = connected(&fake, cx);
    // Connecting reads the Projects once; only a read after that is the
    // mapping's.
    wait_until(cx, |_| !fake.requests("list_projects").is_empty());
    let before = fake.requests("list_projects").len();

    model.update(cx, |model, cx| {
        model.map_folder(
            FolderTarget::Project {
                id: PROJECT.parse().unwrap(),
            },
            "/home/ada/Taxes".into(),
            cx,
        );
    });
    cx.run_until_parked();
    cx.simulate_path_prompt_response(|_| Some(vec!["/Users/ada/Taxes".into()]));
    wait_until(cx, |_| fake.requests("list_projects").len() > before);

    let requests = fake.requests("map_folder");
    assert_eq!(requests[0]["target"]["type"], json!("project"));
    assert_eq!(requests[0]["target"]["id"], json!(PROJECT));
}

#[gpui::test]
fn files_only_another_machine_has_are_read_from_the_daemons_outputs(cx: &mut TestAppContext) {
    let fake = FakeDaemon::start(|request| match request["type"].as_str() {
        Some("outputs") => json!({"ok": {"type": "outputs", "outputs": [
            {"path": "/home/ada/Taxes/a.pdf", "change": "created", "work_file": false, "elsewhere": "desktop"},
            {"path": "/s/report.md", "change": "created", "work_file": false},
        ]}}),
        _ => refused("unsupported", "not in this test"),
    });
    let (model, _runtime) = connected(&fake, cx);

    wait_until(cx, |cx| {
        model.read_with(cx, |model, _| !model.elsewhere_files().is_empty())
    });

    model.read_with(cx, |model, _| {
        assert_eq!(model.elsewhere_files().len(), 1);
        assert_eq!(
            model
                .elsewhere_files()
                .get(std::path::Path::new("/home/ada/Taxes/a.pdf"))
                .map(String::as_str),
            Some("desktop")
        );
    });
}

#[gpui::test]
fn a_task_with_no_places_from_the_daemon_has_nothing_unmapped(cx: &mut TestAppContext) {
    let (model, _runtime) = attached(cx);
    changed(
        &model,
        TaskInfo {
            folders: vec!["/home/ada/Scans".into()],
            read_only: Vec::new(),
            access: AccessLevel::FolderAccess,
            ..info(TaskStatus::Idle)
        },
        cx,
    );

    model.read_with(cx, |model, cx| {
        assert_eq!(model.unmapped_folders(cx), []);
    });
}

/// A daemon that holds every message, as while another Machine runs a turn.
fn holding_daemon() -> FakeDaemon {
    FakeDaemon::start(|request| match request["type"].as_str() {
        Some("send_message") => json!({"ok": {"type": "held"}}),
        _ => refused("unsupported", "not in this test"),
    })
}

#[gpui::test]
fn a_message_the_daemon_holds_leaves_the_pending_ones_at_once_and_the_held_list_shows_it(
    cx: &mut TestAppContext,
) {
    let fake = holding_daemon();
    let (model, _runtime) = connected(&fake, cx);

    let sent = model.update(cx, |model, cx| {
        model.send(
            "Next one".to_owned(),
            vec!["/home/ada/a.pdf".into()],
            Refused::StaysInHistory,
            cx,
        )
    });
    assert!(sent);
    assert!(model.read_with(cx, |model, _| model.is_working()));
    wait_until(cx, |cx| model.read_with(cx, |model, _| !model.is_sending()));

    // Answered "held": no bubble on its way, nothing at work here.
    model.read_with(cx, |model, _| {
        assert_eq!(model.timeline().pending(), []);
        assert!(!model.timeline().is_posting());
        assert!(!model.is_working());
    });

    // The held list is the daemon's, with the files it copied.
    model.update(cx, |model, cx| {
        model.receive(
            TaskFeed::Update(Update::HeldChanged {
                held: vec![held("Next one", &["/scratch/attachments/a.pdf"])],
            }),
            cx,
        );
    });
    model.read_with(cx, |model, _| {
        assert_eq!(
            model.timeline().held(),
            [held("Next one", &["/scratch/attachments/a.pdf"])]
        );
        assert!(!model.is_working());
    });

    // The daemon drops it: nothing comes back as being sent.
    model.update(cx, |model, cx| {
        model.receive(
            TaskFeed::Update(Update::HeldChanged { held: Vec::new() }),
            cx,
        );
    });
    model.read_with(cx, |model, _| {
        assert_eq!(model.timeline().held(), []);
        assert_eq!(model.timeline().pending(), []);
        assert!(!model.is_working());
    });
}

#[gpui::test]
fn a_held_answer_to_a_message_that_goes_back_to_the_draft_also_withdraws_it(
    cx: &mut TestAppContext,
) {
    let fake = holding_daemon();
    let (model, _runtime) = connected(&fake, cx);

    model.update(cx, |model, cx| {
        model.send("Quick".to_owned(), Vec::new(), Refused::BackToDraft, cx);
    });
    wait_until(cx, |cx| model.read_with(cx, |model, _| !model.is_sending()));

    model.read_with(cx, |model, _| {
        assert_eq!(model.timeline().pending(), []);
        assert!(!model.is_working());
    });
}

/// A daemon that lists one file only `desktop` has and counts how often it
/// is asked, answering slowly enough for updates to arrive meanwhile.
fn outputs_daemon() -> FakeDaemon {
    FakeDaemon::start(|request| match request["type"].as_str() {
        Some("outputs") => json!({"ok": {"type": "outputs", "outputs": [
            {"path": "/home/ada/Taxes/a.pdf", "change": "created", "work_file": false, "elsewhere": "desktop"},
        ]}}),
        _ => refused("unsupported", "not in this test"),
    })
}

#[gpui::test]
fn the_outputs_are_read_again_when_a_task_changes_its_places_and_not_otherwise(
    cx: &mut TestAppContext,
) {
    let fake = outputs_daemon();
    let (model, _runtime) = connected(&fake, cx);
    wait_until(cx, |_| fake.requests("outputs").len() == 1);

    // Nothing about places changed: no read.
    changed(&model, info(TaskStatus::Working), cx);
    cx.run_until_parked();
    assert_eq!(fake.requests("outputs").len(), 1);

    changed(
        &model,
        TaskInfo {
            folders: vec!["/home/ada/Scans".into()],
            read_only: Vec::new(),
            places: vec![place("/home/ada/Scans", Some("/Users/ada/Scans"), None)],
            ..info(TaskStatus::Idle)
        },
        cx,
    );
    wait_until(cx, |_| fake.requests("outputs").len() == 2);
}

#[gpui::test]
fn the_outputs_are_read_again_when_the_tasks_project_is_mapped_or_a_turn_finishes(
    cx: &mut TestAppContext,
) {
    let fake = outputs_daemon();
    let (model, _runtime) = connected(&fake, cx);
    let id: ProjectId = PROJECT.parse().unwrap();
    let app = model.read_with(cx, |model, _| model.app().clone());
    app.update(cx, |app, cx| {
        app.projects_loaded(
            vec![project(vec![place(
                "/home/ada/Taxes",
                None,
                Some("desktop"),
            )])],
            cx,
        );
    });
    changed(
        &model,
        TaskInfo {
            project: Some(id),
            ..info(TaskStatus::Idle)
        },
        cx,
    );
    // Every read asked for so far has gone out and been answered, so the
    // count below can't grow from one still on its way.
    let settled = |cx: &mut TestAppContext| {
        model.read_with(cx, |model, _| model.outputs_read == Refresh::Idle)
    };
    wait_until(cx, |cx| !fake.requests("outputs").is_empty() && settled(cx));
    cx.run_until_parked();
    let before = fake.requests("outputs").len();

    // The Project's mapping changes, as a ProjectsChanged refetch brings it.
    app.update(cx, |app, cx| {
        app.projects_loaded(
            vec![project(vec![place(
                "/home/ada/Taxes",
                Some("/Users/ada/Taxes"),
                Some("desktop"),
            )])],
            cx,
        );
    });
    wait_until(cx, |cx| {
        fake.requests("outputs").len() > before && settled(cx)
    });
    cx.run_until_parked();
    let before = fake.requests("outputs").len();

    // Another change to the Project that leaves its places alone reads
    // nothing.
    app.update(cx, |app, cx| {
        let mut renamed = project(vec![place(
            "/home/ada/Taxes",
            Some("/Users/ada/Taxes"),
            Some("desktop"),
        )]);
        renamed.name = "Taxes 2026".to_owned();
        app.projects_loaded(vec![renamed], cx);
    });
    cx.run_until_parked();
    assert_eq!(fake.requests("outputs").len(), before);

    model.update(cx, |model, cx| {
        model.receive(
            TaskFeed::Update(Update::TurnFinished {
                outcome: concierge_client::TurnOutcome::Completed,
            }),
            cx,
        );
    });
    wait_until(cx, |_| fake.requests("outputs").len() > before);
}

#[gpui::test]
fn mapping_a_folder_here_reads_the_outputs_again(cx: &mut TestAppContext) {
    let fake = FakeDaemon::start(|request| match request["type"].as_str() {
        Some("map_folder") => done(),
        Some("outputs") => json!({"ok": {"type": "outputs", "outputs": []}}),
        _ => refused("unsupported", "not in this test"),
    });
    let (model, _runtime) = connected(&fake, cx);
    wait_until(cx, |_| fake.requests("outputs").len() == 1);

    model.update(cx, |model, cx| {
        model.forget_mapping(
            FolderTarget::Task {
                id: TASK.parse().unwrap(),
            },
            "/home/ada/Scans".into(),
            cx,
        );
    });

    wait_until(cx, |_| fake.requests("outputs").len() == 2);
}

#[gpui::test]
fn a_burst_of_changes_reads_the_outputs_once_after_the_one_on_its_way(cx: &mut TestAppContext) {
    let fake = outputs_daemon();
    let (model, _runtime) = connected(&fake, cx);
    // The read made on attach has gone out and been answered, so the burst
    // below starts from nothing in flight however slowly the daemon answers.
    wait_until(cx, |cx| {
        fake.requests("outputs").len() == 1
            && model.read_with(cx, |model, _| model.outputs_read == Refresh::Idle)
    });

    // Many files arriving, and a place changing, all before the next read
    // could answer.
    model.update(cx, |model, cx| {
        for _ in 0..20 {
            model.receive(
                TaskFeed::Update(Update::TurnFinished {
                    outcome: concierge_client::TurnOutcome::Completed,
                }),
                cx,
            );
        }
    });
    wait_until(cx, |_| fake.requests("outputs").len() == 3);
    cx.run_until_parked();

    // The first of them started a read; the rest asked for one more after
    // it, not one each.
    assert_eq!(fake.requests("outputs").len(), 3);
}
