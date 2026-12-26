//! The tests of the Automations' state on the app.

use concierge_client::TaskListEvent;
use concierge_client::{
    AutomationInfo, AutomationSpec, RunCause, RunInfo, RunState, TaskStatus, TriggerSpec,
};
use concierge_core::{AccessLevel, ApprovalMode, AutomationId, ProjectId, TaskId};
use gpui::{AppContext as _, Entity, TestAppContext};
use serde_json::{Value, json};
use tokio::runtime::Runtime;

use crate::runtime::{self, Io};
use crate::state::app::{AppState, ListChanged, ListFeed, RunsChanged};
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
        app.reload_runs(cx);
    });

    app.read_with(cx, |app, _| {
        assert!(!app.automations().runs_failed(automation_id()));
        assert_eq!(app.automations().runs(automation_id()).len(), 1);
    });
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

/// A daemon that lists `receipts`, and answers each read of its Runs only
/// once the returned channel is sent the Runs to answer with.
fn holding_runs(
    cx: &mut TestAppContext,
) -> (
    Entity<AppState>,
    FakeDaemon,
    Runtime,
    std::sync::mpsc::Sender<RunInfo>,
) {
    let (release, held) = std::sync::mpsc::channel::<RunInfo>();
    let held = std::sync::Mutex::new(held);
    let (app, fake, runtime) = connected(
        vec![receipts()],
        move |request| match request["type"].as_str() {
            Some("automation_runs") => {
                let run = held
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .recv_timeout(std::time::Duration::from_secs(10));
                match run {
                    Ok(run) => json!({"ok": {"type": "runs", "runs": [run]}}),
                    Err(_) => refused("internal", "never released"),
                }
            }
            _ => refused("unsupported", "not in this test"),
        },
        cx,
    );
    (app, fake, runtime, release)
}

/// Whether the history read is over and no other is owed.
fn settled(app: &Entity<AppState>, cx: &mut TestAppContext) -> bool {
    app.read_with(cx, |app, _| {
        app.automations.history.is_none() && !app.automations.again
    })
}

/// The state of the only cached Run of `receipts`, if there is one.
fn shown_state(app: &Entity<AppState>, cx: &mut TestAppContext) -> Option<RunState> {
    app.read_with(cx, |app, _| {
        app.automations()
            .runs(automation_id())
            .first()
            .map(|run| run.state)
    })
}

#[gpui::test]
fn a_burst_during_a_history_read_makes_one_more_read(cx: &mut TestAppContext) {
    let (app, fake, _runtime, release) = holding_runs(cx);
    app.update(cx, |app, cx| app.select_automation(automation_id(), cx));
    release.send(run()).unwrap();
    wait_until(cx, |cx| settled(&app, cx));

    app.update(cx, |app, cx| app.run_task_changed(task(9), false, cx));
    assert!(settled(&app, cx), "another Task isn't a Run");

    app.update(cx, |app, cx| {
        // A Run's Task was deleted: the read this starts is held.
        app.receive(ListFeed::Event(TaskListEvent::Deleted(task(1))), cx);
        app.run_task_changed(task(9), true, cx);
        app.receive(ListFeed::Event(TaskListEvent::AutomationsChanged), cx);
    });
    release.send(run()).unwrap();
    release
        .send(RunInfo {
            state: RunState::Completed,
            ..run()
        })
        .unwrap();
    wait_until(cx, |cx| {
        settled(&app, cx) && shown_state(&app, cx) == Some(RunState::Completed)
    });

    assert_eq!(fake.requests("automation_runs").len(), 3);
}

#[gpui::test]
fn a_sync_alone_updates_a_runs_outcome(cx: &mut TestAppContext) {
    let (app, _fake, _runtime, release) = holding_runs(cx);
    app.update(cx, |app, cx| app.select_automation(automation_id(), cx));
    release.send(run()).unwrap();
    wait_until(cx, |cx| shown_state(&app, cx) == Some(RunState::Running));

    release
        .send(RunInfo {
            state: RunState::Failed,
            ..run()
        })
        .unwrap();
    app.update(cx, |app, cx| {
        app.receive(ListFeed::Event(TaskListEvent::AutomationsChanged), cx);
    });

    wait_until(cx, |cx| shown_state(&app, cx) == Some(RunState::Failed));
}

#[gpui::test]
fn leaving_an_automation_drops_its_history_read(cx: &mut TestAppContext) {
    let (app, _fake, _runtime, release) = holding_runs(cx);
    app.update(cx, |app, cx| {
        app.select_automation(automation_id(), cx);
        app.receive(ListFeed::Event(TaskListEvent::AutomationsChanged), cx);
        app.select(None, cx);
    });

    assert!(settled(&app, cx));
    release.send(run()).unwrap();
}

#[gpui::test]
fn only_what_changed_wakes_who_shows_it(cx: &mut TestAppContext) {
    let (app, _runtime) = app(cx);
    open(&app, cx);
    let woken = std::rc::Rc::new(std::cell::Cell::new((0, 0, 0)));
    let _watching = cx.update(|cx| {
        let (all, list, runs) = (woken.clone(), woken.clone(), woken.clone());
        [
            cx.observe(&app, move |_, _| {
                let (a, l, r) = all.get();
                all.set((a + 1, l, r));
            }),
            cx.subscribe(&app, move |_, _: &ListChanged, _| {
                let (a, l, r) = list.get();
                list.set((a, l + 1, r));
            }),
            cx.subscribe(&app, move |_, _: &RunsChanged, _| {
                let (a, l, r) = runs.get();
                runs.set((a, l, r + 1));
            }),
        ]
    });
    let renamed = numbered(1, "Receipts 2026");

    app.update(cx, |app, cx| {
        app.automations_loaded(vec![receipts()], cx);
    });
    assert_eq!(woken.get(), (0, 0, 0), "the same list");
    app.update(cx, |app, cx| {
        app.runs_loaded(automation_id(), vec![run()], cx);
    });
    app.update(cx, |app, cx| {
        app.runs_loaded(automation_id(), vec![run()], cx);
    });
    assert_eq!(woken.get(), (0, 0, 1), "one change of the history");
    app.update(cx, |app, cx| {
        app.automations_loaded(vec![receipts(), renamed], cx);
    });
    assert_eq!(woken.get(), (0, 1, 1), "one change of the list");
}
