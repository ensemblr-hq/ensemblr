//! The tests of the Automations' state on the app.

use concierge_client::TaskListEvent;
use concierge_client::{
    AutomationInfo, AutomationSpec, RunCause, RunInfo, RunState, TaskStatus, TriggerSpec,
};
use concierge_core::{AccessLevel, ApprovalMode, AutomationId, ProjectId, TaskId};
use gpui::{AppContext as _, Entity, Task, TestAppContext};
use serde_json::{Value, json};
use tokio::runtime::Runtime;

use crate::runtime::{self, Io};
use crate::state::app::{AppState, ListFeed};
use crate::state::fake_daemon::{FakeDaemon, done, refused, wait_until};

fn app(cx: &mut TestAppContext) -> (Entity<AppState>, Runtime) {
    let runtime = runtime::start().unwrap();
    let io = Io::new(runtime.handle().clone());
    (cx.new(|_| AppState::new(io)), runtime)
}

fn automation_id() -> AutomationId {
    "0190f0e2-6c1e-7b1a-9f00-000000000201".parse().unwrap()
}

fn task(n: u8) -> TaskId {
    format!("0190f0e2-6c1e-7b1a-9f00-0000000000{n:02}")
        .parse()
        .unwrap()
}

fn receipts() -> AutomationInfo {
    AutomationInfo {
        id: automation_id(),
        slug: "receipts".to_owned(),
        spec: AutomationSpec {
            name: "Receipts".to_owned(),
            prompt: "Sort the new receipts".to_owned(),
            project: None,
            folders: Vec::new(),
            read_only: Vec::new(),
            access: AccessLevel::FolderAccess,
            grants: Vec::new(),
            approval_mode: ApprovalMode::Auto,
            trigger: TriggerSpec::LoginOrWake,
            machines: None,
        },
        machine_names: Vec::new(),
        runs_here: true,
        enabled: true,
        armed: true,
        problem: None,
        next_run: None,
        last_run: None,
        webhook: None,
        account: concierge_core::AccountChoice::ThisMachineOnly,
    }
}

fn run() -> RunInfo {
    RunInfo {
        id: "0190f0e2-6c1e-7b1a-9f00-000000000301".parse().unwrap(),
        automation: automation_id(),
        task: task(1),
        cause: RunCause::Schedule,
        started: 0,
        title: None,
        task_deleted: false,
        status: TaskStatus::Idle,
        outcome: None,
        state: RunState::Running,
    }
}

fn open(app: &Entity<AppState>, cx: &mut TestAppContext) {
    app.update(cx, |app, cx| {
        app.automations_loaded(vec![receipts()], cx);
        app.select_automation(automation_id(), cx);
    });
}

#[gpui::test]
fn runs_that_cant_be_read_say_so_instead_of_loading_forever(cx: &mut TestAppContext) {
    let (app, _runtime) = app(cx);

    // No daemon answers here, so the read can't even start.
    open(&app, cx);

    app.read_with(cx, |app, _| {
        assert!(app.automations().runs_failed(automation_id()));
        assert!(!app.automations().has_runs(automation_id()));
    });
}

#[gpui::test]
fn runs_already_shown_stay_when_a_later_read_fails(cx: &mut TestAppContext) {
    let (app, _runtime) = app(cx);
    open(&app, cx);
    app.update(cx, |app, cx| {
        app.runs_loaded(automation_id(), vec![run()], cx);
        app.load_runs(automation_id(), cx);
    });

    app.read_with(cx, |app, _| {
        assert!(!app.automations().runs_failed(automation_id()));
        assert_eq!(app.automations().runs(automation_id()).len(), 1);
    });
}

#[gpui::test]
fn only_a_task_that_may_be_a_run_of_the_open_automation_reads_the_runs_again(
    cx: &mut TestAppContext,
) {
    let (app, _runtime) = app(cx);
    open(&app, cx);
    app.update(cx, |app, cx| {
        app.runs_loaded(automation_id(), vec![run()], cx);
    });
    // A read is already on its way, so a decision to read again shows as
    // a mark that another is due.
    let read_again = |task: TaskId, new: bool, cx: &mut TestAppContext| {
        app.update(cx, |app, cx| {
            app.loading_runs = Some(Task::ready(()));
            app.runs_stale = false;
            app.refresh_runs_for(task, new, cx);
        });
        app.read_with(cx, |app, _| app.runs_stale)
    };

    assert!(!read_again(task(9), false, cx), "another Task changed");
    assert!(read_again(task(1), false, cx), "a Run changed");
    assert!(read_again(task(9), true, cx), "a new Task may be a Run");
}

#[gpui::test]
fn deleting_a_task_that_is_a_run_reads_the_open_history_again(cx: &mut TestAppContext) {
    let (app, _runtime) = app(cx);
    open(&app, cx);
    app.update(cx, |app, cx| {
        app.runs_loaded(automation_id(), vec![run()], cx);
    });
    let read_again = |deleted: TaskId, cx: &mut TestAppContext| {
        app.update(cx, |app, cx| {
            app.loading_runs = Some(Task::ready(()));
            app.runs_stale = false;
            app.receive(ListFeed::Event(TaskListEvent::Deleted(deleted)), cx);
        });
        app.read_with(cx, |app, _| app.runs_stale)
    };

    assert!(!read_again(task(9), cx), "another Task was deleted");
    assert!(read_again(task(1), cx), "a Run's Task was deleted");
}

#[gpui::test]
fn deleting_a_runs_task_gets_a_note_naming_its_automation(cx: &mut TestAppContext) {
    let (app, _fake, _runtime) = connected(
        vec![receipts()],
        |request| match request["type"].as_str() {
            Some("run_of_task") if request["task"] == json!(task(1).to_string()) => {
                json!({"ok": {"type": "run_of_task", "run": run()}})
            }
            Some("run_of_task") => json!({"ok": {"type": "run_of_task", "run": null}}),
            _ => refused("unsupported", "not in this test"),
        },
        cx,
    );

    let run_note = app.update(cx, |app, cx| app.run_deletion_note(task(1), cx));
    let plain_note = app.update(cx, |app, cx| app.run_deletion_note(task(2), cx));
    let notes = std::rc::Rc::new(std::cell::RefCell::new((None, None)));
    let seen = notes.clone();
    cx.spawn(async move |_| {
        *seen.borrow_mut() = (run_note.await, plain_note.await);
    })
    .detach();
    wait_until(cx, |_| notes.borrow().0.is_some());

    assert_eq!(
        notes.borrow().0.as_deref(),
        Some(
            "This Task is a Run of Receipts. Run history keeps the Run, without its \
             conversation."
        )
    );
    assert_eq!(notes.borrow().1, None);
}

#[gpui::test]
fn a_task_whose_run_cant_be_looked_up_gets_no_note(cx: &mut TestAppContext) {
    let (app, _fake, _runtime) = connected(
        vec![receipts()],
        |_| refused("internal", "Something broke."),
        cx,
    );

    let note = app.update(cx, |app, cx| app.run_deletion_note(task(1), cx));
    let seen = std::rc::Rc::new(std::cell::RefCell::new(Some(String::new())));
    let sink = seen.clone();
    cx.spawn(async move |_| {
        *sink.borrow_mut() = note.await;
    })
    .detach();
    wait_until(cx, |_| seen.borrow().is_none());
}

#[gpui::test]
fn the_runs_are_read_again_when_the_daemon_comes_back(cx: &mut TestAppContext) {
    let (app, _runtime) = app(cx);
    open(&app, cx);
    app.update(cx, |app, _| {
        app.loading_runs = Some(Task::ready(()));
        app.runs_stale = false;
    });

    app.update(cx, |app, cx| {
        app.receive(ListFeed::Event(TaskListEvent::Resubscribed(Vec::new())), cx);
    });

    app.read_with(cx, |app, _| assert!(app.runs_stale));
}

fn numbered(n: u8, name: &str) -> AutomationInfo {
    let mut info = receipts();
    info.id = format!("0190f0e2-6c1e-7b1a-9f00-0000000002{n:02}")
        .parse()
        .unwrap();
    info.spec.name = name.to_owned();
    info.slug = concierge_core::Slug::of(name).to_string();
    info
}

/// An app connected to a fake daemon that lists `listed` and answers
/// what `respond` does with everything else. Waits for the first list.
fn connected(
    listed: Vec<AutomationInfo>,
    respond: impl Fn(&Value) -> Value + Send + Sync + 'static,
    cx: &mut TestAppContext,
) -> (Entity<AppState>, FakeDaemon, Runtime) {
    let count = listed.len();
    let fake = FakeDaemon::start(move |request| match request["type"].as_str() {
        Some("list_automations") => {
            json!({"ok": {"type": "automations", "automations": listed}})
        }
        _ => respond(request),
    });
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
    wait_until(cx, |cx| {
        app.read_with(cx, |app, _| app.automations().iter().count() == count)
    });
    (app, fake, runtime)
}

#[gpui::test]
fn a_drop_places_the_automation_then_reads_the_list_again(cx: &mut TestAppContext) {
    let [a, b, c] = [numbered(1, "A"), numbered(2, "B"), numbered(3, "C")];
    let (app, fake, _runtime) = connected(
        vec![a.clone(), b.clone(), c.clone()],
        |request| match request["type"].as_str() {
            Some("place_automation") => done(),
            _ => refused("unsupported", "not in this test"),
        },
        cx,
    );
    let lists = fake.requests("list_automations").len();

    app.update(cx, |app, cx| {
        // On itself: nothing to ask.
        app.drop_automation(a.id, a.id, cx);
        // Down the list: below the target.
        app.drop_automation(a.id, b.id, cx);
        // Up the list: above it.
        app.drop_automation(c.id, a.id, cx);
        // Down onto the last one: last.
        app.drop_automation(b.id, c.id, cx);
    });
    wait_until(cx, |_| {
        fake.requests("place_automation").len() == 3
            && fake.requests("list_automations").len() == lists + 3
    });
    // Long enough for a request that shouldn't have gone out to arrive.
    std::thread::sleep(std::time::Duration::from_millis(200));
    cx.run_until_parked();

    let [a, b, c] = [a.id, b.id, c.id].map(|id| id.to_string());
    let places = fake.requests("place_automation");
    assert_eq!(places.len(), 3);
    for place in [
        json!({"type": "place_automation", "automation": a, "before": c}),
        json!({"type": "place_automation", "automation": c, "before": a}),
        json!({"type": "place_automation", "automation": b, "before": null}),
    ] {
        assert!(places.contains(&place), "{place} wasn't asked for");
    }
}

#[gpui::test]
fn a_move_made_before_a_rename_is_answered_keeps_the_new_name(cx: &mut TestAppContext) {
    let project: ProjectId = "0190f0e2-6c1e-7b1a-9f00-0000000000bb".parse().unwrap();
    let answer = receipts();
    let (app, fake, _runtime) = connected(
        vec![receipts()],
        move |request| match request["type"].as_str() {
            Some("update_automation") => {
                json!({"ok": {"type": "automation", "automation": answer}})
            }
            _ => refused("unsupported", "not in this test"),
        },
        cx,
    );

    app.update(cx, |app, cx| {
        // What it already has: nothing to ask.
        app.rename_automation(automation_id(), "Receipts".to_owned(), cx);
        app.move_automation(automation_id(), None, cx);
        app.rename_automation(automation_id(), "Receipts 2026".to_owned(), cx);
        app.move_automation(automation_id(), Some(project), cx);
    });
    wait_until(cx, |_| fake.requests("update_automation").len() == 2);
    std::thread::sleep(std::time::Duration::from_millis(200));
    cx.run_until_parked();

    let mut renamed = receipts().spec;
    renamed.name = "Receipts 2026".to_owned();
    let mut moved = renamed.clone();
    moved.project = Some(project);
    let id = automation_id().to_string();
    let updates = fake.requests("update_automation");
    assert_eq!(updates.len(), 2);
    for update in [
        json!({"type": "update_automation", "automation": id, "spec": renamed}),
        json!({"type": "update_automation", "automation": id, "spec": moved}),
    ] {
        assert!(updates.contains(&update), "{update} wasn't asked for");
    }
}

#[gpui::test]
fn switching_from_the_sidebar_shows_a_refusal_in_the_notice(cx: &mut TestAppContext) {
    let (app, fake, _runtime) = connected(
        vec![receipts()],
        |request| match request["type"].as_str() {
            Some("set_automation_enabled") => refused("invalid_request", "Not today."),
            _ => refused("unsupported", "not in this test"),
        },
        cx,
    );

    app.update(cx, |app, cx| {
        app.switch_automation(automation_id(), false, cx);
    });
    wait_until(cx, |cx| {
        app.read_with(cx, |app, _| app.error() == Some("Not today."))
    });

    assert_eq!(
        fake.requests("set_automation_enabled"),
        [json!({
            "type": "set_automation_enabled",
            "automation": automation_id().to_string(),
            "enabled": false,
        })]
    );
    app.read_with(cx, |app, _| {
        assert!(app.automations().get(automation_id()).unwrap().enabled);
    });
}

mod held_back;

#[gpui::test]
fn synced_automation_changes_refresh_the_open_runs(cx: &mut TestAppContext) {
    let (app, _runtime) = app(cx);
    open(&app, cx);
    app.update(cx, |app, _| {
        app.loading_runs = Some(Task::ready(()));
        app.runs_stale = false;
    });
    app.update(cx, |app, cx| {
        app.receive(ListFeed::Event(TaskListEvent::AutomationsChanged), cx);
    });
    app.read_with(cx, |app, _| assert!(app.runs_stale));
}
