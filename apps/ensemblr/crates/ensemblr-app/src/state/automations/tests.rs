//! The entity asks the daemon for what the section shows and keeps what the
//! daemon pushes: the command goes as shown, a changed command is read
//! again, a push replaces the open list, and a refusal says its reason.

use ensemblr_client::{
    AutomationList, AutomationView, PickupNotice, PickupRepository, WorkspacesEvent,
};
use ensemblr_core::AutomationName;
use ensemblr_core::automation::declaration::Shown;
use ensemblr_core::automation::pickup::PickupScope;
use ensemblr_core::automation::state::AutomationState;
use ensemblr_core::paths::Places;
use gpui::{AppContext as _, Entity, TestAppContext};
use serde_json::{Value, json};

use super::Automations;
use crate::model::automations::testing::{list, view};
use crate::model::workspaces::testing::{project, project_id, workspace};
use crate::runtime::{self, Io};
use crate::state::app::{AppState, Feed};
use crate::state::fake_daemon::{FakeDaemon, subscribed, wait_until};

/// Serialises `value`.
///
/// # Arguments
///
/// * `value` - What to turn into JSON.
///
/// # Returns
///
/// Its JSON form.
///
/// # Panics
///
/// When `value` can't be serialised.
fn to_json<T: serde::Serialize>(value: T) -> Value {
    serde_json::to_value(value).expect("it serialises")
}

/// A valid automation name.
///
/// # Arguments
///
/// * `text` - The name.
///
/// # Returns
///
/// The name, parsed.
///
/// # Panics
///
/// When `text` isn't a valid name.
fn name(text: &str) -> AutomationName {
    AutomationName::new(text).expect("a valid name")
}

/// The daemon's answer to a list or refresh.
fn listed(list: &AutomationList) -> Value {
    let mut answer = to_json(list);
    answer["type"] = json!("automation");
    answer["answer"] = json!("listed");
    json!({"ok": answer})
}

/// The daemon's answer to turning `view` on.
fn enabled(view: &AutomationView) -> Value {
    json!({"ok": {"type": "automation", "answer": "enabled", "automation": to_json(view)}})
}

/// The daemon's refusal `problem` of an automation request, with its fields.
fn refusal(problem: &str, fields: &Value) -> Value {
    let mut failure = json!({"code": "automation", "problem": problem});
    if let (Some(into), Some(from)) = (failure.as_object_mut(), fields.as_object()) {
        into.extend(from.clone());
    }
    json!({"err": failure})
}

/// An app on a daemon that answers automation requests through `answer`,
/// with the Project listed, and an entity for it.
///
/// # Arguments
///
/// * `answer` - What the fake daemon answers each request with: the JSON of
///   the request in, the JSON of the outcome out.
/// * `cx` - The test's app context, which the app and the entity are made in.
///
/// # Returns
///
/// The runtime the client runs on, the fake daemon, the app's state and the
/// automations entity of the Project. The runtime and the fake daemon must be
/// kept alive for as long as the test uses the entities.
///
/// # Panics
///
/// When the runtime or the fake daemon can't start.
fn connected(
    answer: impl Fn(&Value) -> Value + Send + Sync + 'static,
    cx: &mut TestAppContext,
) -> (
    tokio::runtime::Runtime,
    FakeDaemon,
    Entity<AppState>,
    Entity<Automations>,
) {
    FakeDaemon::allow(cx);
    let fake = FakeDaemon::start(move |request| match request["type"].as_str() {
        Some("subscribe_workspaces") => subscribed(
            &json!([to_json(project(1, "concierge"))]),
            &json!([to_json(workspace(1, 1, "scripts"))]),
        ),
        Some("automation") => answer(request),
        _ => crate::state::fake_daemon::done(),
    });
    let dir = std::env::temp_dir().join("ensemblr-app-test-automations");
    let places = Places {
        root: dir.join("root"),
        config_dir: dir.join("config"),
        data_dir: dir.join("data"),
        socket: fake.socket().to_path_buf(),
    };
    let runtime = runtime::start().expect("the runtime starts");
    let io = Io::new(runtime.handle().clone());
    let app = cx.new(|cx| AppState::connect(&io, places, cx));
    wait_until(cx, |cx| {
        app.read_with(cx, |app, _| app.store().project(project_id(1)).is_some())
    });
    let automations = cx.new(|cx| Automations::new(app.clone(), Some(project_id(1)), cx));
    (runtime, fake, app, automations)
}

/// The requests of `op` the daemon has seen.
fn asked(fake: &FakeDaemon, op: &str) -> Vec<Value> {
    fake.requests("automation")
        .into_iter()
        .filter(|request| request["op"] == op)
        .collect()
}

#[gpui::test]
fn opening_refreshes_the_automation_checkout_and_shows_its_list(cx: &mut TestAppContext) {
    let shown = list(
        vec![view("nightly", "just nightly", AutomationState::Off)],
        false,
    );
    let answer = listed(&shown);
    let (_runtime, fake, _app, automations) = connected(move |_| answer.clone(), cx);

    wait_until(cx, |cx| {
        automations.read_with(cx, |this, _| this.list().is_some())
    });

    assert_eq!(asked(&fake, "refresh").len(), 1);
    automations.read_with(cx, |this, _| assert_eq!(this.list(), Some(&shown)));
}

/// What the row of a command automation running `command` shows.
fn command(command: &str) -> Shown {
    Shown::Command {
        command: command.to_owned(),
    }
}

#[gpui::test]
fn enabling_sends_the_command_as_shown(cx: &mut TestAppContext) {
    let off = view("nightly", "just nightly", AutomationState::Off);
    let on = view("nightly", "just nightly", AutomationState::On);
    let shown = list(vec![off], false);
    let (listing, turned_on) = (listed(&shown), enabled(&on));
    let (_runtime, fake, _app, automations) = connected(
        move |request| match request["op"].as_str() {
            Some("enable") => turned_on.clone(),
            _ => listing.clone(),
        },
        cx,
    );
    wait_until(cx, |cx| {
        automations.read_with(cx, |this, _| this.list().is_some())
    });

    automations.update(cx, |this, cx| {
        this.enable(name("nightly"), command("just nightly"), cx);
    });
    wait_until(cx, |_| !asked(&fake, "enable").is_empty());

    let request = &asked(&fake, "enable")[0];
    assert_eq!(request["project"], to_json(project_id(1)));
    assert_eq!(request["automation"], json!("nightly"));
    assert_eq!(
        request["shown"],
        json!({"kind": "command", "command": "just nightly"})
    );
    wait_until(cx, |cx| {
        automations.read_with(cx, |this, _| {
            this.list()
                .is_some_and(|list| list.automations[0].state == AutomationState::On)
        })
    });
}

#[gpui::test]
fn a_changed_command_refresh_shows_the_new_command(cx: &mut TestAppContext) {
    let shown = list(
        vec![view("nightly", "just nightly", AutomationState::Off)],
        false,
    );
    let moved = list(
        vec![view("nightly", "just nightly --fast", AutomationState::Off)],
        false,
    );
    let (first, second) = (listed(&shown), listed(&moved));
    let refused = refusal("command_changed", &json!({"automation": "nightly"}));
    let (_runtime, fake, _app, automations) = connected(
        move |request| match request["op"].as_str() {
            Some("enable") => refused.clone(),
            Some("list") => second.clone(),
            _ => first.clone(),
        },
        cx,
    );
    wait_until(cx, |cx| {
        automations.read_with(cx, |this, _| this.list().is_some())
    });

    automations.update(cx, |this, cx| {
        this.enable(name("nightly"), command("just nightly"), cx);
    });
    wait_until(cx, |cx| {
        automations.read_with(cx, |this, _| this.changed().next().is_some())
    });

    assert_eq!(asked(&fake, "list").len(), 1, "the list is read again");
    automations.read_with(cx, |this, _| {
        assert_eq!(this.changed().collect::<Vec<_>>(), [name("nightly")]);
        assert_eq!(this.failure(), None, "a notice, not a refusal");
        assert_eq!(
            this.list()
                .map(|list| list.shown_of(&list.automations[0].action)),
            Some(command("just nightly --fast"))
        );
    });
}

#[gpui::test]
fn an_automations_changed_update_refreshes_the_open_list(cx: &mut TestAppContext) {
    let shown = list(
        vec![view("nightly", "just nightly", AutomationState::On)],
        false,
    );
    let answer = listed(&shown);
    let (_runtime, _fake, app, automations) = connected(move |_| answer.clone(), cx);
    wait_until(cx, |cx| {
        automations.read_with(cx, |this, _| this.list().is_some())
    });

    let busy = list(
        vec![view("nightly", "just nightly", AutomationState::On)],
        true,
    );
    app.update(cx, |app, cx| {
        app.receive(
            Feed::Event(WorkspacesEvent::AutomationsChanged(busy.clone())),
            cx,
        );
    });

    automations.read_with(cx, |this, _| assert_eq!(this.list(), Some(&busy)));
}

#[gpui::test]
fn a_refused_run_now_shows_the_daemons_reason_and_reads_the_list_again(cx: &mut TestAppContext) {
    let shown = list(
        vec![view("nightly", "just nightly", AutomationState::On)],
        true,
    );
    let (listing, busy) = (
        listed(&shown),
        refusal("busy", &json!({"running": "weekly"})),
    );
    let (_runtime, fake, _app, automations) = connected(
        move |request| match request["op"].as_str() {
            Some("run_now") => busy.clone(),
            _ => listing.clone(),
        },
        cx,
    );
    wait_until(cx, |cx| {
        automations.read_with(cx, |this, _| this.list().is_some())
    });

    automations.update(cx, |this, cx| this.run_now(name("nightly"), cx));
    wait_until(cx, |cx| {
        automations.read_with(cx, |this, _| this.failure().is_some())
    });
    wait_until(cx, |_| !asked(&fake, "list").is_empty());

    automations.read_with(cx, |this, _| {
        let reason = this.failure().expect("the refusal is kept");
        assert!(reason.contains("weekly"), "{reason}");
        assert_ne!(
            reason,
            crate::strings::failures::of(&ensemblr_client::ClientError::Disconnected)
        );
    });
}

#[gpui::test]
fn the_latest_runs_log_is_read_and_its_truncation_kept(cx: &mut TestAppContext) {
    let shown = list(
        vec![view("nightly", "just nightly", AutomationState::On)],
        false,
    );
    let listing = listed(&shown);
    let log = json!({"ok": {
        "type": "automation", "answer": "log", "run": run_json(1), "text": "done\n", "truncated": true,
    }});
    let (_runtime, _fake, _app, automations) = connected(
        move |request| match request["op"].as_str() {
            Some("logs") => log.clone(),
            _ => listing.clone(),
        },
        cx,
    );
    wait_until(cx, |cx| {
        automations.read_with(cx, |this, _| this.list().is_some())
    });

    automations.update(cx, |this, cx| this.show_log(name("nightly"), cx));
    wait_until(cx, |cx| {
        automations.read_with(cx, |this, _| {
            this.log().is_some_and(|open| {
                open.state
                    == crate::model::automations::LogState::Shown {
                        text: "done\n".to_owned(),
                        truncated: true,
                    }
            })
        })
    });
}

#[gpui::test]
fn a_section_with_no_client_to_ask_says_its_computer_is_not_connected(cx: &mut TestAppContext) {
    let app = cx.new(|_| AppState::offline());

    let automations = cx.new(|cx| Automations::new(app, Some(project_id(1)), cx));

    automations.read_with(cx, |this, _| {
        assert!(!this.pending());
        assert!(
            this.failure().is_some(),
            "a request that never left isn't dropped silently"
        );
    });
}

/// A succeeded run of `nightly` with the id `id`, as the daemon sends it.
///
/// # Arguments
///
/// * `id` - A number the run's id is made from.
///
/// # Returns
///
/// The run's JSON.
fn run_json(id: u128) -> Value {
    json!({
        "id": to_json(ensemblr_core::AutomationRunId::from_uuid(uuid::Uuid::from_u128(id))),
        "automation": "nightly", "cause": "interval", "outcome": "succeeded",
        "queued_at": 1, "started_at": 2, "ended_at": 3, "exit_code": 0, "reason": null,
    })
}

/// `nightly` on, whose latest run is the one numbered `id`.
///
/// # Arguments
///
/// * `id` - A number the run's id is made from.
///
/// # Returns
///
/// The automation.
///
/// # Panics
///
/// When the run's JSON isn't a run.
fn with_latest(id: u128) -> AutomationView {
    let mut shown = view("nightly", "just nightly", AutomationState::On);
    shown.latest = Some(serde_json::from_value(run_json(id)).expect("a run"));
    shown
}

#[gpui::test]
fn a_persistent_store_failure_is_read_once_and_then_shown_not_retried(cx: &mut TestAppContext) {
    let shown = list(
        vec![view("nightly", "just nightly", AutomationState::On)],
        false,
    );
    let (listing, broken) = (listed(&shown), refusal("store_failed", &json!({})));
    let (_runtime, fake, _app, automations) = connected(
        move |request| match request["op"].as_str() {
            Some("refresh") => listing.clone(),
            _ => broken.clone(),
        },
        cx,
    );
    wait_until(cx, |cx| {
        automations.read_with(cx, |this, _| this.list().is_some())
    });

    automations.update(cx, |this, cx| this.run_now(name("nightly"), cx));
    wait_until(cx, |_| !asked(&fake, "list").is_empty());
    std::thread::sleep(std::time::Duration::from_millis(300));
    cx.run_until_parked();

    assert_eq!(
        asked(&fake, "list").len(),
        1,
        "one recovery read, no retry loop"
    );
    automations.read_with(cx, |this, _| assert!(this.failure().is_some()));
}

#[gpui::test]
fn a_resubscription_reads_the_open_projects_automations_again(cx: &mut TestAppContext) {
    let shown = list(
        vec![view("nightly", "just nightly", AutomationState::On)],
        false,
    );
    let answer = listed(&shown);
    let (_runtime, fake, app, automations) = connected(move |_| answer.clone(), cx);
    wait_until(cx, |cx| {
        automations.read_with(cx, |this, _| this.list().is_some())
    });
    assert_eq!(asked(&fake, "list").len(), 0);

    app.update(cx, |app, cx| {
        app.receive(
            Feed::Event(WorkspacesEvent::Resubscribed {
                projects: vec![project(1, "concierge")],
                workspaces: vec![workspace(1, 1, "scripts")],
                sessions: Vec::new(),
                harnesses: Vec::new(),
            }),
            cx,
        );
    });

    wait_until(cx, |_| !asked(&fake, "list").is_empty());
}

#[gpui::test]
fn an_open_log_reloads_when_the_latest_run_changes(cx: &mut TestAppContext) {
    let first = list(vec![with_latest(1)], false);
    let (_runtime, fake, app, automations) = connected(serving(&first), cx);
    wait_until(cx, |cx| {
        automations.read_with(cx, |this, _| this.list().is_some())
    });
    automations.update(cx, |this, cx| this.show_log(name("nightly"), cx));
    wait_until(cx, |cx| {
        automations.read_with(cx, |this, _| {
            matches!(
                this.log().map(|open| &open.state),
                Some(crate::model::automations::LogState::Shown { .. })
            )
        })
    });

    let next = list(vec![with_latest(2)], false);
    app.update(cx, |app, cx| {
        app.receive(Feed::Event(WorkspacesEvent::AutomationsChanged(next)), cx);
    });

    wait_until(cx, |_| asked(&fake, "logs").len() == 2);
    wait_until(cx, |cx| {
        automations.read_with(cx, |this, _| {
            this.log_run.map(|(id, _)| id)
                == Some(ensemblr_core::AutomationRunId::from_uuid(
                    uuid::Uuid::from_u128(2),
                ))
        })
    });
}

/// A daemon that answers a list with `shown` and every log read with the log
/// of run 1.
///
/// # Arguments
///
/// * `shown` - What a list or refresh answers.
///
/// # Returns
///
/// The daemon's answer function.
fn serving(shown: &AutomationList) -> impl Fn(&Value) -> Value + Send + Sync + 'static {
    let listing = listed(shown);
    move |request| match request["op"].as_str() {
        Some("logs") => json!({"ok": {
            "type": "automation", "answer": "log", "run": run_json(1),
            "text": "output\n", "truncated": false,
        }}),
        _ => listing.clone(),
    }
}

#[gpui::test]
fn the_log_panel_asks_for_the_displayed_run_by_its_id(cx: &mut TestAppContext) {
    let (_runtime, fake, _app, automations) =
        connected(serving(&list(vec![with_latest(7)], false)), cx);
    wait_until(cx, |cx| {
        automations.read_with(cx, |this, _| this.list().is_some())
    });
    automations.update(cx, |this, cx| this.show_log(name("nightly"), cx));
    wait_until(cx, |_| !asked(&fake, "logs").is_empty());
    let id = to_json(ensemblr_core::AutomationRunId::from_uuid(
        uuid::Uuid::from_u128(7),
    ));
    assert_eq!(asked(&fake, "logs")[0]["run"], id);
}

#[gpui::test]
fn an_open_log_closes_when_its_automation_is_no_longer_declared(cx: &mut TestAppContext) {
    let (_runtime, _fake, app, automations) =
        connected(serving(&list(vec![with_latest(1)], false)), cx);
    wait_until(cx, |cx| {
        automations.read_with(cx, |this, _| this.list().is_some())
    });
    automations.update(cx, |this, cx| this.show_log(name("nightly"), cx));
    automations.read_with(cx, |this, _| assert!(this.log().is_some()));
    app.update(cx, |app, cx| {
        app.receive(
            Feed::Event(WorkspacesEvent::AutomationsChanged(list(Vec::new(), false))),
            cx,
        );
    });
    automations.read_with(cx, |this, _| assert!(this.log().is_none()));
}

#[gpui::test]
fn an_open_log_is_read_again_once_when_its_run_finishes(cx: &mut TestAppContext) {
    let mut running = with_latest(1);
    if let Some(run) = running.latest.as_mut() {
        run.outcome = ensemblr_client::RunOutcome::Running;
    }
    let (_runtime, fake, app, automations) = connected(serving(&list(vec![running], false)), cx);
    wait_until(cx, |cx| {
        automations.read_with(cx, |this, _| this.list().is_some())
    });
    automations.update(cx, |this, cx| this.show_log(name("nightly"), cx));
    wait_until(cx, |_| asked(&fake, "logs").len() == 1);
    app.update(cx, |app, cx| {
        app.receive(
            Feed::Event(WorkspacesEvent::AutomationsChanged(list(
                vec![with_latest(1)],
                false,
            ))),
            cx,
        );
    });
    wait_until(cx, |_| asked(&fake, "logs").len() == 2);
    std::thread::sleep(std::time::Duration::from_millis(300));
    cx.run_until_parked();
    assert_eq!(asked(&fake, "logs").len(), 2, "one reload, no loop");
}

#[gpui::test]
fn a_push_equal_to_one_seen_before_a_resubscription_is_not_discarded(cx: &mut TestAppContext) {
    let off = list(
        vec![view("nightly", "just nightly", AutomationState::Off)],
        false,
    );
    let on = list(
        vec![view("nightly", "just nightly", AutomationState::On)],
        false,
    );
    let (_runtime, fake, app, automations) = connected(serving(&on), cx);
    wait_until(cx, |cx| {
        automations.read_with(cx, |this, _| this.list().is_some())
    });
    app.update(cx, |app, cx| {
        app.receive(
            Feed::Event(WorkspacesEvent::AutomationsChanged(off.clone())),
            cx,
        );
    });
    app.update(cx, |app, cx| {
        app.receive(
            Feed::Event(WorkspacesEvent::Resubscribed {
                projects: vec![project(1, "concierge")],
                workspaces: vec![workspace(1, 1, "scripts")],
                sessions: Vec::new(),
                harnesses: Vec::new(),
            }),
            cx,
        );
    });
    wait_until(cx, |_| !asked(&fake, "list").is_empty());
    wait_until(cx, |cx| {
        automations.read_with(cx, |this, _| this.list() == Some(&on))
    });
    app.update(cx, |app, cx| {
        app.receive(
            Feed::Event(WorkspacesEvent::AutomationsChanged(off.clone())),
            cx,
        );
    });
    automations.read_with(cx, |this, _| assert_eq!(this.list(), Some(&off)));
}

#[gpui::test]
fn a_failed_read_after_a_changed_command_is_shown_and_not_read_again(cx: &mut TestAppContext) {
    let shown = list(
        vec![view("nightly", "just nightly", AutomationState::Off)],
        false,
    );
    let (listing, changed) = (
        listed(&shown),
        refusal("command_changed", &json!({"automation": "nightly"})),
    );
    let broken = refusal("store_failed", &json!({}));
    let (_runtime, fake, _app, automations) = connected(
        move |request| match request["op"].as_str() {
            Some("refresh") => listing.clone(),
            Some("enable") => changed.clone(),
            _ => broken.clone(),
        },
        cx,
    );
    wait_until(cx, |cx| {
        automations.read_with(cx, |this, _| this.list().is_some())
    });
    automations.update(cx, |this, cx| {
        this.enable(name("nightly"), command("just nightly"), cx);
    });
    wait_until(cx, |_| !asked(&fake, "list").is_empty());
    std::thread::sleep(std::time::Duration::from_millis(300));
    cx.run_until_parked();
    assert_eq!(
        asked(&fake, "list").len(),
        1,
        "one recovery read, no second"
    );
    automations.read_with(cx, |this, _| assert!(this.failure().is_some()));
}

/// The list holding the automation `nightly`, off, running `command`.
fn nightly_running(command: &str) -> AutomationList {
    list(vec![view("nightly", command, AutomationState::Off)], false)
}

/// Pushes `next` to `app` as the daemon's subscription would.
fn push(app: &Entity<AppState>, next: AutomationList, cx: &mut TestAppContext) {
    app.update(cx, |app, cx| {
        app.receive(Feed::Event(WorkspacesEvent::AutomationsChanged(next)), cx);
    });
}

#[gpui::test]
fn a_pushed_change_of_the_shown_text_is_said_until_that_one_is_turned_on(cx: &mut TestAppContext) {
    let answer = listed(&nightly_running("just nightly"));
    let on = enabled(&view("nightly", "just later", AutomationState::On));
    let (_runtime, _fake, app, automations) = connected(
        move |request| match request["op"].as_str() {
            Some("enable") => on.clone(),
            _ => answer.clone(),
        },
        cx,
    );
    wait_until(cx, |cx| {
        automations.read_with(cx, |this, _| this.list().is_some())
    });
    let mut slower = nightly_running("just nightly");
    slower.automations[0].every =
        ensemblr_core::automation::interval::Span::parse_every("1h").expect("a valid span");

    push(&app, slower, cx);
    automations.read_with(cx, |this, _| {
        assert_eq!(this.changed().count(), 0, "the interval isn't approved");
    });
    push(&app, nightly_running("just later"), cx);
    automations.read_with(cx, |this, _| {
        assert_eq!(this.changed().collect::<Vec<_>>(), [name("nightly")]);
    });

    automations.update(cx, |this, cx| {
        this.enable(name("nightly"), command("just later"), cx);
    });
    automations.read_with(cx, |this, _| assert_eq!(this.changed().count(), 0));
}

/// Pushes `nightly` running `just later` in `state`, every `every`, and says
/// whether the page says its text changed.
///
/// # Arguments
///
/// * `rig` - The app pushed to and the page read.
/// * `state` - The pushed state.
/// * `every` - The pushed interval, which makes two pushes differ.
/// * `cx` - The test's app context.
///
/// # Returns
///
/// Whether the notice shows.
fn said_after(
    rig: (&Entity<AppState>, &Entity<Automations>),
    state: AutomationState,
    every: &str,
    cx: &mut TestAppContext,
) -> bool {
    let (app, automations) = rig;
    let mut next = list(vec![view("nightly", "just later", state)], false);
    next.automations[0].every =
        ensemblr_core::automation::interval::Span::parse_every(every).expect("a valid span");
    push(app, next, cx);
    automations.read_with(cx, |this, _| this.changed().next().is_some())
}

#[gpui::test]
fn the_changed_notice_goes_when_the_shown_text_is_turned_on_elsewhere(cx: &mut TestAppContext) {
    let answer = listed(&nightly_running("just nightly"));
    let (_runtime, _fake, app, automations) = connected(move |_| answer.clone(), cx);
    wait_until(cx, |cx| {
        automations.read_with(cx, |this, _| this.list().is_some())
    });
    let rig = (&app, &automations);

    for enabled in [AutomationState::On, AutomationState::Failing] {
        push(&app, nightly_running("just nightly"), cx);

        assert!(said_after(rig, AutomationState::Off, "1h", cx), "edited");
        assert!(said_after(rig, AutomationState::Off, "2h", cx), "still off");
        assert!(
            !said_after(rig, enabled, "2h", cx),
            "turned on: {enabled:?}"
        );
    }
}

#[gpui::test]
fn a_text_that_changes_as_it_is_turned_on_is_still_said(cx: &mut TestAppContext) {
    let answer = listed(&nightly_running("just nightly"));
    let (_runtime, _fake, app, automations) = connected(move |_| answer.clone(), cx);
    wait_until(cx, |cx| {
        automations.read_with(cx, |this, _| this.list().is_some())
    });

    assert!(said_after(
        (&app, &automations),
        AutomationState::On,
        "1h",
        cx
    ));
}

#[gpui::test]
fn issue_links_that_change_under_a_pickup_that_is_off_are_said(cx: &mut TestAppContext) {
    use crate::model::pickup::testing::{pickup, view as pickup_view};
    let block = pickup("Ready", "/go", "15m");
    let with = |state, links: u8| AutomationList {
        links_shown: [links; 32],
        repository: None,
        ..list(
            vec![pickup_view("build", &block, state, PickupScope::default())],
            false,
        )
    };
    let answer = listed(&with(AutomationState::Off, 1));
    let (_runtime, _fake, app, automations) = connected(move |_| answer.clone(), cx);
    wait_until(cx, |cx| {
        automations.read_with(cx, |this, _| this.list().is_some())
    });
    let said = |links, state, cx: &mut TestAppContext| {
        push(&app, with(state, links), cx);
        automations.read_with(cx, |this, _| this.changed().next().is_some())
    };

    assert!(!said(1, AutomationState::Off, cx));
    assert!(said(2, AutomationState::Off, cx), "other links");
    assert!(!said(2, AutomationState::On, cx), "turned on");
    assert!(!said(3, AutomationState::On, cx), "the file's, merged");
}

#[gpui::test]
fn a_repository_is_said_only_when_one_read_follows_another(cx: &mut TestAppContext) {
    use crate::model::pickup::testing::{pickup, view as pickup_view};
    let block = pickup("Ready", "/go", "15m");
    let with = move |repository| AutomationList {
        repository,
        ..list(
            vec![pickup_view(
                "build",
                &block,
                AutomationState::Off,
                PickupScope::default(),
            )],
            false,
        )
    };
    let read = |name: Option<&str>| {
        Some(PickupRepository::Read {
            name: name.map(str::to_owned),
        })
    };
    let unknown = Some(PickupRepository::Unknown {
        why: PickupNotice::ForgeUnknown,
    });
    let answer = listed(&with(None));
    let (_runtime, _fake, app, automations) = connected(move |_| answer.clone(), cx);
    wait_until(cx, |cx| {
        automations.read_with(cx, |this, _| this.list().is_some())
    });
    let mut said = |repository| {
        push(&app, with(repository), cx);
        automations.read_with(cx, |this, _| this.changed().next().is_some())
    };

    assert!(!said(read(Some("github.com/o/r"))), "it became known");
    assert!(!said(unknown.clone()), "it can't be told");
    assert!(!said(None), "the daemon started over");
    assert!(!said(read(None)), "there is none");
    assert!(said(read(Some("github.com/o/r"))), "there is one by now");
}

mod overtaken;
