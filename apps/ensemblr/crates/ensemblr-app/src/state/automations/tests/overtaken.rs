//! A push of the daemon's adopted while a request is on its way is newer
//! than that request's answer.

use std::sync::mpsc::Sender;

use ensemblr_client::{AutomationList, PickupStatus, SocketDial, WorkspacesEvent};
use ensemblr_core::EnvironmentId;
use ensemblr_core::automation::pickup::{PickupLimit, PickupScope};
use ensemblr_core::automation::state::AutomationState;
use gpui::{Entity, TestAppContext};
use serde_json::{Value, json};

use super::{
    asked, command, connected, enabled, listed, name, nightly_running, push, refusal, view,
};
use crate::model::workspaces::testing::{project, workspace};
use crate::state::app::{AppState, Feed};
use crate::state::automations::Automations;
use crate::state::fake_daemon::{FakeDaemon, gate, subscribed, wait_until};

/// A page whose daemon holds its answer to one kind of request.
struct Held {
    _runtime: tokio::runtime::Runtime,
    fake: FakeDaemon,
    app: Entity<AppState>,
    automations: Entity<Automations>,
    release: Sender<()>,
}

/// A page on a daemon that holds its answer to `op`, answering it with
/// `answer` and every other request with the list running `just nightly`.
///
/// # Arguments
///
/// * `op` - The request whose answer is held.
/// * `answer` - What it is answered with, once released.
/// * `cx` - The test's app context.
///
/// # Returns
///
/// The page and the test's end of the hold.
fn holding(op: &'static str, answer: Value, cx: &mut TestAppContext) -> Held {
    let (release, hold) = gate();
    let list = listed(&nightly_running("just nightly"));
    let (runtime, fake, app, automations) = connected(
        move |request| {
            if request["op"] == op {
                hold();
                answer.clone()
            } else {
                list.clone()
            }
        },
        cx,
    );
    Held {
        _runtime: runtime,
        fake,
        app,
        automations,
        release,
    }
}

/// Once `held`'s request has reached the daemon, pushes a list running
/// `just later`, lets the answer go and waits for every answer.
///
/// # Arguments
///
/// * `held` - The page with its request on the way.
/// * `op` - The held request.
/// * `cx` - The test's app context.
///
/// # Returns
///
/// The settled page and the pushed list.
fn overtake(held: Held, op: &str, cx: &mut TestAppContext) -> (Held, AutomationList) {
    wait_until(cx, |_| !asked(&held.fake, op).is_empty());
    let later = nightly_running("just later");
    push(&held.app, later.clone(), cx);
    held.release.send(()).expect("the daemon is holding");
    wait_until(cx, |cx| {
        held.automations.read_with(cx, |this, _| this.settled())
    });
    (held, later)
}

/// Turns `nightly` on as its row showed it before any push.
///
/// # Arguments
///
/// * `held` - The page, which may not have its list yet.
/// * `cx` - The test's app context.
fn turn_on(held: &Held, cx: &mut TestAppContext) {
    wait_until(cx, |cx| {
        held.automations
            .read_with(cx, |this, _| this.list().is_some())
    });
    held.automations.update(cx, |this, cx| {
        this.enable(name("nightly"), command("just nightly"), cx);
    });
}

#[gpui::test]
fn a_push_outranks_the_opening_answer_asked_before_it(cx: &mut TestAppContext) {
    let held = holding("refresh", listed(&nightly_running("just nightly")), cx);

    let (held, later) = overtake(held, "refresh", cx);

    held.automations
        .read_with(cx, |this, _| assert_eq!(this.list(), Some(&later)));
}

#[gpui::test]
fn a_push_outranks_the_switch_answer_asked_before_it(cx: &mut TestAppContext) {
    let on = enabled(&view("nightly", "just nightly", AutomationState::On));
    let held = holding("enable", on, cx);
    turn_on(&held, cx);

    let (held, later) = overtake(held, "enable", cx);

    held.automations
        .read_with(cx, |this, _| assert_eq!(this.list(), Some(&later)));
}

#[gpui::test]
fn a_push_outranks_the_list_read_after_a_changed_command(cx: &mut TestAppContext) {
    let changed = refusal("command_changed", &json!({"automation": "nightly"}));
    let held = holding("enable", changed, cx);
    turn_on(&held, cx);

    let (held, later) = overtake(held, "enable", cx);

    held.automations.read_with(cx, |this, _| {
        assert_eq!(this.list(), Some(&later));
        assert_eq!(this.failure(), None);
    });
}

#[gpui::test]
fn a_refusal_overtaken_by_a_push_is_still_said(cx: &mut TestAppContext) {
    let busy = refusal("busy", &json!({"running": "weekly"}));
    let held = holding("run_now", busy, cx);
    wait_until(cx, |cx| {
        held.automations
            .read_with(cx, |this, _| this.list().is_some())
    });
    held.automations
        .update(cx, |this, cx| this.run_now(name("nightly"), cx));

    let (held, _later) = overtake(held, "run_now", cx);

    held.automations.read_with(cx, |this, _| {
        let reason = this.failure().expect("the refusal is kept");
        assert!(reason.contains("weekly"), "{reason}");
    });
}

#[gpui::test]
fn a_failed_read_after_a_changed_command_overtaken_by_a_push_is_still_said(
    cx: &mut TestAppContext,
) {
    let (release, wait) = gate();
    let listing = listed(&nightly_running("just nightly"));
    let changed = refusal("command_changed", &json!({"automation": "nightly"}));
    let broken = refusal("store_failed", &json!({}));
    let (runtime, fake, app, automations) = connected(
        move |request| match request["op"].as_str() {
            Some("refresh") => listing.clone(),
            Some("enable") => {
                wait();
                changed.clone()
            }
            _ => broken.clone(),
        },
        cx,
    );
    let held = Held {
        _runtime: runtime,
        fake,
        app,
        automations,
        release,
    };
    turn_on(&held, cx);

    let (held, later) = overtake(held, "enable", cx);

    held.automations.read_with(cx, |this, _| {
        assert_eq!(this.list(), Some(&later));
        assert!(this.failure().is_some());
    });
}

#[gpui::test]
fn a_push_after_the_switch_answer_still_wins(cx: &mut TestAppContext) {
    let on = enabled(&view("nightly", "just nightly", AutomationState::On));
    let held = holding("enable", on, cx);
    turn_on(&held, cx);
    held.release.send(()).expect("the daemon is holding");
    wait_until(cx, |cx| {
        held.automations.read_with(cx, |this, _| this.settled())
    });
    let later = nightly_running("just later");

    push(&held.app, later.clone(), cx);

    held.automations
        .read_with(cx, |this, _| assert_eq!(this.list(), Some(&later)));
}

/// The list running `just nightly` whose pickup row reports the Linear team
/// `team` as its scope.
fn scoped(team: &str) -> AutomationList {
    let mut list = nightly_running("just nightly");
    list.automations[0].pickup = Some(PickupStatus {
        scope: PickupScope {
            linear_teams: vec![team.to_owned()],
            ..PickupScope::default()
        },
        limit: PickupLimit::new(1).expect("in range"),
        notices: Vec::new(),
    });
    list
}

#[gpui::test]
fn a_newer_scope_dropped_as_overtaken_arrives_with_its_push(cx: &mut TestAppContext) {
    let held = holding("refresh", listed(&scoped("NEW")), cx);
    wait_until(cx, |_| !asked(&held.fake, "refresh").is_empty());
    push(&held.app, scoped("OLD"), cx);
    held.release.send(()).expect("the daemon is holding");
    wait_until(cx, |cx| {
        held.automations.read_with(cx, |this, _| this.settled())
    });
    held.automations
        .read_with(cx, |this, _| assert_eq!(this.list(), Some(&scoped("OLD"))));

    push(&held.app, scoped("NEW"), cx);

    held.automations
        .read_with(cx, |this, _| assert_eq!(this.list(), Some(&scoped("NEW"))));
}

#[gpui::test]
fn another_environment_resubscribing_keeps_the_answer_of_a_read_under_way(cx: &mut TestAppContext) {
    let (release, hold) = gate();
    let opening = listed(&nightly_running("just nightly"));
    let reread = listed(&nightly_running("just newer"));
    let (_runtime, fake, app, automations) = connected(
        move |request| {
            if request["op"] == "list" {
                hold();
                reread.clone()
            } else {
                opening.clone()
            }
        },
        cx,
    );
    wait_until(cx, |cx| {
        automations.read_with(cx, |this, _| this.list().is_some())
    });
    push(&app, nightly_running("just pushed"), cx);
    app.update(cx, |app, cx| {
        let event = WorkspacesEvent::Resubscribed {
            projects: vec![project(1, "concierge")],
            workspaces: vec![workspace(1, 1, "scripts")],
            sessions: Vec::new(),
            harnesses: Vec::new(),
        };
        app.receive(Feed::Event(event), cx);
    });
    wait_until(cx, |_| !asked(&fake, "list").is_empty());
    let other = FakeDaemon::start(|request| match request["type"].as_str() {
        Some("subscribe_workspaces") => subscribed(&json!([]), &json!([])),
        _ => json!({"status": "ok", "ok": {"type": "done"}}),
    });
    let env = EnvironmentId::from_uuid(uuid::Uuid::from_u128(77));
    let route = std::sync::Arc::new(SocketDial {
        socket: other.socket().to_path_buf(),
    });
    app.update(cx, |app, cx| app.add_dialed(env, "the server", route, cx));
    wait_until(cx, |cx| {
        app.read_with(cx, |app, _| app.store_for(env).is_some())
    });
    app.update(cx, |app, cx| {
        let slot = app.environments.slot_of(env).expect("it was added");
        let event = WorkspacesEvent::Resubscribed {
            projects: Vec::new(),
            workspaces: Vec::new(),
            sessions: Vec::new(),
            harnesses: Vec::new(),
        };
        app.receive_from(slot, Feed::Event(event), cx);
    });
    cx.run_until_parked();
    drop(release);
    wait_until(cx, |cx| automations.read_with(cx, |this, _| this.settled()));

    automations.read_with(cx, |this, _| {
        assert_eq!(this.list(), Some(&nightly_running("just newer")));
    });
    assert_eq!(
        asked(&fake, "list").len(),
        1,
        "only the Project's own Environment starting over reads again"
    );
}
