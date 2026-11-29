use std::path::PathBuf;

use gpui::{AppContext as _, Entity, TestAppContext};
use serde_json::{Value, json};
use tokio::runtime::Runtime;

use super::StorageModel;
use crate::model::storage::bulk::BulkDeletion;
use crate::model::storage::{ProjectFilter, Shown};
use crate::runtime::{self, Io};
use crate::state::app::{AppState, ListFeed};
use crate::state::fake_daemon::{FakeDaemon, refused, storage, storage_item, trashed, wait_until};

const LIVE: &str = "0190f0e2-6c1e-7b1a-9f00-000000000001";
const DELETED: &str = "0190f0e2-6c1e-7b1a-9f00-000000000002";
const PROJECT: &str = "0190f0e2-6c1e-7b1a-9f00-000000000101";

const DELETED_SCRATCH: &str = "/home/ada/.local/share/concierge/scratch/02";
const DELETED_SESSION: &str = "/home/ada/.claude/projects/-scratch-02/s2.jsonl";
const DELETED_NOTES: &str = "/home/ada/notes.md";

/// A report with a live Task in a Project and a deleted one in none, whose
/// Scratch and session "Clean up deleted Tasks" takes, and an orphan.
fn report() -> Value {
    let output = json!({"type": "output", "change": "created", "in_scratch": false});
    json!({
        "totals": {
            "scratch": 5_000, "attachments": 0, "outputs_elsewhere": 300,
            "claude_sessions": 2_000, "speech_models": 0, "database": 100,
        },
        "tasks": [
            {
                "id": LIVE, "title": "Receipts", "project": PROJECT,
                "project_name": "Taxes", "created": 0, "last_activity": 10,
                "size": 1_000,
                "items": [storage_item(
                    "/home/ada/.local/share/concierge/scratch/01",
                    &json!({"type": "scratch"}), 1_000, false,
                )],
            },
            {
                "id": DELETED, "title": null, "created": 0, "last_activity": 5,
                "deleted": 20, "size": 6_300,
                "items": [
                    storage_item(DELETED_SCRATCH, &json!({"type": "scratch"}), 4_000, true),
                    storage_item(DELETED_NOTES, &output, 300, false),
                    storage_item(DELETED_SESSION, &json!({"type": "claude_code"}), 2_000, true),
                ],
            },
        ],
        "orphans": [storage_item(
            "/home/ada/.local/share/concierge/scratch/03",
            &json!({"type": "scratch"}), 0, false,
        )],
    })
}

/// The report after the deleted Task's Scratch and session went: it keeps
/// only its notes, and the live Task is out of its Project.
fn after_cleanup() -> Value {
    let mut after = report();
    after["totals"]["scratch"] = json!(1_000);
    after["totals"]["claude_sessions"] = json!(0);
    after["tasks"][0]["project"] = Value::Null;
    after["tasks"][0]["project_name"] = Value::Null;
    after["tasks"][1]["size"] = json!(300);
    let notes = after["tasks"][1]["items"][1].clone();
    after["tasks"][1]["items"] = json!([notes]);
    after
}

/// A daemon that measures `report` and answers a move to the trash with
/// `answer` for the paths it was sent.
fn daemon(answer: impl Fn(&Value) -> Value + Send + Sync + 'static) -> FakeDaemon {
    FakeDaemon::start(move |request| match request["type"].as_str() {
        Some("storage") => storage(&report()),
        Some("trash_files") => answer(&request["paths"]),
        _ => refused("unsupported", "not in this test"),
    })
}

/// The report read from `fake`, with the app connected to it.
fn loaded(
    fake: &FakeDaemon,
    cx: &mut TestAppContext,
) -> (Entity<AppState>, Entity<StorageModel>, Runtime) {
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
    let model = cx.new(|cx| StorageModel::new(app.clone(), cx));
    wait_until(cx, |cx| {
        model.read_with(cx, |model, _| model.report().is_some())
    });
    (app, model, runtime)
}

fn trashed_all(model: &Entity<StorageModel>, cx: &mut TestAppContext) {
    wait_until(cx, |cx| {
        model.read_with(cx, |model, _| !model.is_trashing())
    });
}

/// The paths "Clean up deleted Tasks" offers in `model`'s report.
fn cleanup(model: &Entity<StorageModel>, cx: &mut TestAppContext) -> Vec<PathBuf> {
    model.read_with(cx, |model, _| {
        model
            .report()
            .unwrap()
            .deleted_task_cleanup()
            .iter()
            .map(|item| item.path.clone())
            .collect()
    })
}

#[gpui::test]
fn the_report_lists_live_and_deleted_tasks_largest_first(cx: &mut TestAppContext) {
    let fake = daemon(|_| refused("unsupported", "not in this test"));
    let (_app, model, _runtime) = loaded(&fake, cx);

    model.update(cx, |model, cx| {
        let ids: Vec<String> = model
            .listed()
            .iter()
            .map(|task| task.id.to_string())
            .collect();
        assert_eq!(ids, [DELETED, LIVE]);

        model.set_shown(Shown::Live, cx);
        assert_eq!(model.listed().len(), 1);
        model.set_shown(Shown::All, cx);
        model.set_project(ProjectFilter::NoProject, cx);
        assert_eq!(model.listed()[0].id.to_string(), DELETED);
    });
}

#[gpui::test]
fn cleaning_up_sends_exactly_the_deleted_tasks_files_and_shows_the_new_report(
    cx: &mut TestAppContext,
) {
    let fake = daemon(|_| {
        trashed(
            &[DELETED_SCRATCH, DELETED_SESSION],
            6_000,
            &[],
            &after_cleanup(),
        )
    });
    let (_app, model, _runtime) = loaded(&fake, cx);
    let paths = cleanup(&model, cx);
    assert_eq!(
        paths,
        [
            PathBuf::from(DELETED_SCRATCH),
            PathBuf::from(DELETED_SESSION)
        ]
    );

    assert!(model.update(cx, |model, cx| model.trash(paths, cx)));
    trashed_all(&model, cx);

    let sent = fake.requests("trash_files");
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0]["paths"], json!([DELETED_SCRATCH, DELETED_SESSION]));
    model.read_with(cx, |model, _| {
        let report = model.report().unwrap();
        assert_eq!(report.totals.sum(), 1_400);
        assert_eq!(report.deleted_task_cleanup().len(), 0);
        let notice = model.notice().unwrap();
        assert_eq!(
            notice.moved.as_deref(),
            Some("Moved 2 items (6.0 KB) to the trash.")
        );
        assert_eq!(notice.refused.len(), 0);
    });
}

#[gpui::test]
fn a_path_the_daemon_kept_shows_with_its_reason(cx: &mut TestAppContext) {
    let fake = daemon(|_| {
        trashed(
            &[],
            0,
            &[(DELETED_NOTES, "It's a symlink now, so Concierge leaves it.")],
            &report(),
        )
    });
    let (_app, model, _runtime) = loaded(&fake, cx);

    model.update(cx, |model, cx| {
        model.trash(vec![PathBuf::from(DELETED_NOTES)], cx);
    });
    trashed_all(&model, cx);

    model.read_with(cx, |model, _| {
        let notice = model.notice().unwrap();
        assert_eq!(notice.moved, None);
        assert_eq!(notice.refused[0].path, PathBuf::from(DELETED_NOTES));
        assert_eq!(
            notice.refused[0].reason,
            "It's a symlink now, so Concierge leaves it."
        );
    });
}

#[gpui::test]
fn a_refused_move_says_why_and_keeps_the_report(cx: &mut TestAppContext) {
    let fake = daemon(|_| refused("invalid_request", "The trash isn't available."));
    let (_app, model, _runtime) = loaded(&fake, cx);

    model.update(cx, |model, cx| {
        model.trash(vec![PathBuf::from(DELETED_SCRATCH)], cx);
    });
    trashed_all(&model, cx);

    model.read_with(cx, |model, _| {
        assert_eq!(
            model.refusal(),
            Some("Couldn't move them to the trash. Try again. (The trash isn't available.)")
        );
        assert_eq!(model.report().unwrap().totals.sum(), 7_400);
        assert_eq!(model.notice(), None);
    });
}

#[gpui::test]
fn nothing_to_move_sends_nothing(cx: &mut TestAppContext) {
    let fake = daemon(|_| refused("unsupported", "not in this test"));
    let (_app, model, _runtime) = loaded(&fake, cx);

    let sent = model.update(cx, |model, cx| model.trash(Vec::new(), cx));
    cx.run_until_parked();

    assert!(!sent);
    assert_eq!(fake.requests("trash_files").len(), 0);
}

#[gpui::test]
fn a_project_filter_no_task_is_in_any_longer_is_dropped(cx: &mut TestAppContext) {
    let fake = daemon(|_| trashed(&[DELETED_SCRATCH], 4_000, &[], &after_cleanup()));
    let (_app, model, _runtime) = loaded(&fake, cx);
    let taxes = ProjectFilter::Project(PROJECT.parse().unwrap());

    model.update(cx, |model, cx| {
        model.set_project(taxes, cx);
        assert_eq!(model.listed().len(), 1);
        model.trash(vec![PathBuf::from(DELETED_SCRATCH)], cx);
    });
    trashed_all(&model, cx);

    model.read_with(cx, |model, _| {
        assert_eq!(model.listing().project, ProjectFilter::Any);
        assert_eq!(model.listed().len(), 2);
    });
}

#[gpui::test]
fn expanding_a_task_shows_its_files_until_it_is_folded_again(cx: &mut TestAppContext) {
    let fake = daemon(|_| refused("unsupported", "not in this test"));
    let (_app, model, _runtime) = loaded(&fake, cx);
    let task = DELETED.parse().unwrap();

    model.update(cx, |model, cx| {
        assert!(!model.is_expanded(task));
        model.toggle(task, cx);
        assert!(model.is_expanded(task));
        model.toggle(task, cx);
        assert!(!model.is_expanded(task));
    });
}

#[gpui::test]
fn a_measurement_overtaken_by_a_move_to_the_trash_keeps_the_newer_report(cx: &mut TestAppContext) {
    let asked = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let counted = std::sync::Arc::clone(&asked);
    // The first measurement answers at once; the second takes a while and
    // still sees the files the trash took.
    let fake = FakeDaemon::start(move |request| match request["type"].as_str() {
        Some("storage") => {
            if counted.fetch_add(1, std::sync::atomic::Ordering::SeqCst) > 0 {
                std::thread::sleep(std::time::Duration::from_millis(300));
            }
            storage(&report())
        }
        _ => refused("unsupported", "not in this test"),
    });
    let (_app, model, _runtime) = loaded(&fake, cx);
    let outcome: concierge_client::TrashOutcome = serde_json::from_value(
        trashed(
            &[DELETED_SCRATCH, DELETED_SESSION],
            6_000,
            &[],
            &after_cleanup(),
        )["ok"]["outcome"]
            .clone(),
    )
    .unwrap();

    model.update(cx, |model, cx| {
        model.load(cx);
        model.show_outcome(outcome, cx);
    });
    wait_until(cx, |cx| {
        model.read_with(cx, |model, _| !model.is_measuring())
    });

    assert_eq!(fake.requests("storage").len(), 2);
    model.read_with(cx, |model, _| {
        assert_eq!(model.report().unwrap().totals.sum(), 1_400);
    });
}

/// A daemon that measures a report signed in to a server, and takes
/// `remove_from_server` for `answer`; after it the deleted Task is gone.
fn removing_daemon(answer: Value) -> FakeDaemon {
    FakeDaemon::start(move |request| match request["type"].as_str() {
        Some("storage") => {
            let mut report = report();
            report["sync_server"] = json!("https://sync.example.com");
            storage(&report)
        }
        Some("remove_from_server") => answer.clone(),
        _ => refused("unsupported", "not in this test"),
    })
}

#[gpui::test]
fn removing_a_task_from_the_server_asks_for_it_and_measures_again(cx: &mut TestAppContext) {
    let fake = removing_daemon(crate::state::fake_daemon::done());
    let (_app, model, _runtime) = loaded(&fake, cx);
    model.read_with(cx, |model, _| {
        assert_eq!(
            model.report().and_then(|r| r.sync_server.as_deref()),
            Some("https://sync.example.com")
        );
    });
    let before = fake.requests("storage").len();
    model.update(cx, |model, cx| {
        model.failed("an earlier Refresh failed", cx);
    });

    let went = model.update(cx, |model, cx| {
        model.remove_from_server(DELETED.parse().unwrap(), cx)
    });
    assert!(went);
    trashed_all(&model, cx);
    wait_until(cx, |_| fake.requests("storage").len() > before);

    assert_eq!(
        fake.requests("remove_from_server")[0]["task"],
        json!(DELETED)
    );
    model.read_with(cx, |model, _| {
        assert_eq!(model.refusal(), None);
        // The fresh report the removal brought ends the failed Refresh.
        assert_eq!(model.load_failed(), None);
    });
}

#[gpui::test]
fn a_refused_removal_says_why_and_keeps_the_report(cx: &mut TestAppContext) {
    let fake = removing_daemon(refused("sync_server", "Another Account started this Task."));
    let (_app, model, _runtime) = loaded(&fake, cx);

    model.update(cx, |model, cx| {
        model.remove_from_server(DELETED.parse().unwrap(), cx);
    });
    trashed_all(&model, cx);

    model.read_with(cx, |model, _| {
        assert!(
            model
                .refusal()
                .is_some_and(|text| text.contains("Another Account started this Task."))
        );
        assert!(model.report().is_some());
    });
}

#[gpui::test]
fn a_removal_while_another_runs_says_so(cx: &mut TestAppContext) {
    let fake = removing_daemon(crate::state::fake_daemon::done());
    let (_app, model, _runtime) = loaded(&fake, cx);
    let task = DELETED.parse().unwrap();

    assert!(model.update(cx, |model, cx| model.remove_from_server(task, cx)));
    assert!(!model.update(cx, |model, cx| model.remove_from_server(task, cx)));
    model.read_with(cx, |model, _| {
        assert_eq!(
            model.refusal(),
            Some(crate::model::publishing::STILL_RUNNING.get())
        );
    });
    trashed_all(&model, cx);
    assert_eq!(fake.requests("remove_from_server").len(), 1);
    // The first removal went through, so the message about the second goes.
    model.read_with(cx, |model, _| assert_eq!(model.refusal(), None));
}

/// A daemon that measures `report`, answers each `delete_task` with
/// `delete`, and moves the deleted Task's Scratch and session to the trash.
fn deleting_daemon(delete: Value) -> FakeDaemon {
    FakeDaemon::start(move |request| match request["type"].as_str() {
        Some("storage") => storage(&report()),
        Some("delete_task") => delete.clone(),
        Some("trash_files") => trashed(
            &[DELETED_SCRATCH, DELETED_SESSION],
            6_000,
            &[],
            &after_cleanup(),
        ),
        _ => refused("unsupported", "not in this test"),
    })
}

fn picked(model: &Entity<StorageModel>, cx: &mut TestAppContext) -> Vec<String> {
    model.read_with(cx, |model, _| {
        model
            .selected()
            .iter()
            .map(|task| task.id.to_string())
            .collect()
    })
}

#[gpui::test]
fn a_filter_lets_go_of_the_picked_tasks_it_hides(cx: &mut TestAppContext) {
    let fake = daemon(|_| refused("unsupported", "not in this test"));
    let (_app, model, _runtime) = loaded(&fake, cx);

    model.update(cx, |model, cx| {
        model.select_all(true, cx);
        assert_eq!(model.selectable_count(), 2);
        model.set_shown(Shown::Live, cx);
    });
    assert_eq!(picked(&model, cx), [LIVE]);

    model.update(cx, |model, cx| model.set_shown(Shown::All, cx));
    assert_eq!(picked(&model, cx), [LIVE]);

    model.update(cx, |model, cx| {
        model.set_selected(DELETED.parse().unwrap(), true, cx);
        model.set_selected(LIVE.parse().unwrap(), false, cx);
    });
    assert_eq!(picked(&model, cx), [DELETED]);
    model.update(cx, |model, cx| model.select_all(false, cx));
    assert_eq!(picked(&model, cx), Vec::<String>::new());
}

#[gpui::test]
fn deleting_picked_tasks_deletes_the_live_ones_and_trashes_what_the_deleted_ones_left(
    cx: &mut TestAppContext,
) {
    let fake = deleting_daemon(crate::state::fake_daemon::done());
    let (_app, model, _runtime) = loaded(&fake, cx);

    let went = model.update(cx, |model, cx| {
        model.select_all(true, cx);
        let bulk = BulkDeletion::of(&model.selected());
        model.delete_tasks(bulk, cx)
    });
    assert!(went);
    trashed_all(&model, cx);

    let deleted = fake.requests("delete_task");
    assert_eq!(deleted.len(), 1);
    assert_eq!(deleted[0]["task"], json!(LIVE));
    assert_eq!(deleted[0].get("trash"), None);
    let sent = fake.requests("trash_files");
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0]["paths"], json!([DELETED_SCRATCH, DELETED_SESSION]));
    model.read_with(cx, |model, _| {
        assert_eq!(
            model.notice().unwrap().moved.as_deref(),
            Some("Deleted 1 Task. Moved 2 items (6.0 KB) to the trash.")
        );
        assert_eq!(model.refusal(), None);
        assert_eq!(model.report().unwrap().totals.sum(), 1_400);
        assert_eq!(model.selected().len(), 0);
    });
}

#[gpui::test]
fn a_task_the_daemon_wont_delete_is_named_and_the_rest_still_goes(cx: &mut TestAppContext) {
    let fake = deleting_daemon(refused("unknown_task", "There's no such Task."));
    let (_app, model, _runtime) = loaded(&fake, cx);

    model.update(cx, |model, cx| {
        model.select_all(true, cx);
        let bulk = BulkDeletion::of(&model.selected());
        model.delete_tasks(bulk, cx);
    });
    trashed_all(&model, cx);

    assert_eq!(fake.requests("trash_files").len(), 1);
    model.read_with(cx, |model, _| {
        assert_eq!(
            model.refusal(),
            Some("Couldn't delete the Task. (There's no such Task.)")
        );
        assert_eq!(
            model.notice().unwrap().moved.as_deref(),
            Some("Moved 2 items (6.0 KB) to the trash.")
        );
    });
}

#[gpui::test]
fn deleting_only_live_tasks_measures_again(cx: &mut TestAppContext) {
    let fake = deleting_daemon(crate::state::fake_daemon::done());
    let (_app, model, _runtime) = loaded(&fake, cx);
    let before = fake.requests("storage").len();

    model.update(cx, |model, cx| {
        model.set_selected(LIVE.parse().unwrap(), true, cx);
        let bulk = BulkDeletion::of(&model.selected());
        model.delete_tasks(bulk, cx);
    });
    trashed_all(&model, cx);

    assert_eq!(fake.requests("trash_files").len(), 0);
    assert_eq!(fake.requests("storage").len(), before + 1);
    model.read_with(cx, |model, _| {
        assert_eq!(
            model.notice().unwrap().moved.as_deref(),
            Some("Deleted 1 Task.")
        );
    });
}

#[gpui::test]
fn a_bulk_deletion_while_another_runs_says_so(cx: &mut TestAppContext) {
    let fake = deleting_daemon(crate::state::fake_daemon::done());
    let (_app, model, _runtime) = loaded(&fake, cx);

    let (first, second) = model.update(cx, |model, cx| {
        model.select_all(true, cx);
        let bulk = BulkDeletion::of(&model.selected());
        (
            model.delete_tasks(bulk.clone(), cx),
            model.delete_tasks(bulk, cx),
        )
    });

    assert!(first);
    assert!(!second);
    model.read_with(cx, |model, _| {
        assert_eq!(
            model.refusal(),
            Some(crate::model::publishing::STILL_RUNNING.get())
        );
    });
    trashed_all(&model, cx);
    assert_eq!(fake.requests("delete_task").len(), 1);
}
