//! Create from… over a destination on another Machine: the Issues tab lists
//! the Backlog of the Environment that holds the clone, whichever Machine
//! the app is on, and creates through that Environment's daemon with its
//! own account.

use ensemblr_client::integrations::{SourceFreshness, SourceProblem, TrackerSource, TrackersEvent};
use ensemblr_client::{Client, WorkspacesEvent};
use ensemblr_core::{EnvironmentId, ProjectId};
use gpui::{AppContext as _, Entity, TestAppContext, VisualTestContext, px, size};

use super::super::filters::IssueFilter;
use super::super::testing::{linear_issue, long_backlog, mixed_backlog};
use super::super::{CreateFrom, RowKey};
use crate::model::create_from::{IssueOrganization, IssueProject, Tab};
use crate::model::trackers::Standing;
use crate::model::workspaces::testing::{project_id, workspace};
use crate::state::app::{AppState, Feed};
use crate::state::environments::Slot;
use crate::state::fake_daemon::{FakeDaemon, done, overview, wait_until};
use crate::strings::create_from as words;

/// Environment `n`, as `AppState::two_environments` numbers them: this
/// Machine is 1, Studio is 2.
pub(super) fn env(n: u128) -> EnvironmentId {
    EnvironmentId::from_uuid(uuid::Uuid::from_u128(n))
}

/// This Machine's clone of the repository both Machines hold.
pub(super) fn here() -> ProjectId {
    project_id(1)
}

/// Studio's clone of it.
pub(super) fn there() -> ProjectId {
    project_id(101)
}

/// The two Machines, each with its own Backlog for its own clone.
pub(super) fn two_machines() -> AppState {
    AppState::two_environments()
        .with_backlog_in(env(1), long_backlog())
        .with_backlog_in(env(2), mixed_backlog(there(), (7, 8)))
}

/// Create from… on the Issues tab for `destination` over `state`, in a
/// window of `cx`. Returns the painted window, the app and the dialog.
pub(super) fn dialog_over(
    cx: &mut TestAppContext,
    state: AppState,
    destination: ProjectId,
) -> (&mut VisualTestContext, Entity<AppState>, Entity<CreateFrom>) {
    cx.update(|cx| {
        gpui_component::init(cx);
        ensemblr_ui::theme::init(cx);
        cx.set_reduce_motion(true);
    });
    let (_, window) = cx.add_window_view(|window, cx| {
        let body = cx.new(|_| gpui::Empty);
        gpui::base::Root::new(body, window, cx)
    });
    window.simulate_resize(size(px(960.), px(600.)));
    let (app, dialog) = window.update(|window, cx| {
        let app = cx.new(|_| state);
        let dialog = crate::ui::create_from::open(&app, destination, window, cx);
        dialog.update(cx, |dialog, cx| {
            dialog.receive(Tab::Issues, (Vec::new(), Vec::new()), 0, window, cx);
        });
        (app, dialog)
    });
    window.run_until_parked();
    (window, app, dialog)
}

/// The dialog's rows as their identifiers, in order.
fn identifiers(dialog: &Entity<CreateFrom>, cx: &VisualTestContext) -> Vec<String> {
    dialog.read_with(cx, |dialog, _| {
        dialog
            .rows
            .iter()
            .filter_map(|row| row.lead.as_ref().map(ToString::to_string))
            .collect()
    })
}

#[gpui::test]
fn a_dialog_on_another_machines_clone_lists_that_machines_backlog(cx: &mut TestAppContext) {
    let (window, _, dialog) = dialog_over(cx, two_machines(), there());
    assert_eq!(
        identifiers(&dialog, window).len(),
        8,
        "Studio's eight issues, not this Machine's fourteen"
    );
    dialog.read_with(window, |dialog, cx| {
        assert_eq!(dialog.project_choices(cx).len(), 6);
        assert_eq!(dialog.organization_choices(cx).len(), 4);
        assert!(dialog.made_at.2, "four organizations are a choice");
    });
}

#[gpui::test]
fn the_dialog_on_this_machines_clone_still_lists_this_machines_backlog(cx: &mut TestAppContext) {
    let (window, _, dialog) = dialog_over(cx, two_machines(), here());
    assert_eq!(identifiers(&dialog, window).len(), 14);
}

#[gpui::test]
fn a_late_reply_of_the_other_environment_never_replaces_the_rows_shown(cx: &mut TestAppContext) {
    let (window, app, dialog) = dialog_over(cx, two_machines(), there());
    window.update(|_, cx| {
        dialog.update(cx, |dialog, cx| {
            dialog.project = here();
            dialog.load(cx);
        });
    });
    let own = identifiers(&dialog, window);
    assert_eq!(own.len(), 14);

    let late = vec![linear_issue(40, ("org-late", "Late"), None, (there(), 7))];
    window.update(|_, cx| {
        app.update(cx, |app, cx| {
            app.trackers.fold_elsewhere(
                env(2),
                crate::state::trackers::Fed::Event(TrackersEvent::Resubscribed {
                    issues: late,
                    freshness: Vec::new(),
                }),
            );
            cx.notify();
        });
    });
    window.run_until_parked();

    assert_eq!(identifiers(&dialog, window), own);
    app.read_with(window, |app, _| {
        assert_eq!(app.backlog_issues_for(there()).len(), 1);
        assert_eq!(app.backlog_issues_for(here()).len(), 14);
    });
}

#[gpui::test]
fn reconnecting_drops_the_environments_backlog(cx: &mut TestAppContext) {
    let (window, app, _) = dialog_over(cx, two_machines(), there());
    window.update(|_, cx| {
        app.update(cx, |app, cx| {
            assert!(crate::state::trackers::settle(app, Some(env(2))));
            cx.notify();
        });
    });
    app.read_with(window, |app, _| assert!(app.backlog_for(there()).is_none()));
}

#[gpui::test]
fn a_destination_that_disconnects_says_it_is_unavailable_not_empty(cx: &mut TestAppContext) {
    let (window, app, dialog) = dialog_over(cx, two_machines(), there());
    window.update(|_, cx| {
        app.update(cx, |app, cx| {
            app.receive_from(
                Slot::Other(0),
                Feed::Event(WorkspacesEvent::Disconnected),
                cx,
            );
        });
    });
    window.run_until_parked();
    dialog.read_with(window, |dialog, cx| {
        assert!(dialog.rows.is_empty());
        assert_eq!(dialog.status(cx).text, words::issues_offline("Studio"));
    });
}

#[gpui::test]
fn a_destination_still_loading_says_loading_not_empty(cx: &mut TestAppContext) {
    let state = AppState::two_environments().with_backlog_in(env(1), long_backlog());
    let (window, _, dialog) = dialog_over(cx, state, there());
    dialog.read_with(window, |dialog, cx| {
        assert!(dialog.rows.is_empty());
        assert_eq!(dialog.status(cx).text, words::issues_loading("Studio"));
    });
}

#[gpui::test]
fn mixed_linear_and_kaneo_give_marked_organizations_and_kaneo_projects(cx: &mut TestAppContext) {
    use crate::model::create_from::Service::{Kaneo, Linear};

    let (window, _, dialog) = dialog_over(cx, two_machines(), there());
    let beta = IssueOrganization {
        service: Kaneo,
        id: "kan-beta".to_owned(),
    };
    dialog.read_with(window, |dialog, cx| {
        let labels: Vec<_> = dialog
            .organization_choices(cx)
            .into_iter()
            .map(|(organization, label)| (organization.service, label))
            .collect();
        assert_eq!(
            labels,
            [
                (Linear, "Acme".to_owned()),
                (Kaneo, "Beta".to_owned()),
                (Kaneo, "Gamma".to_owned()),
                (Linear, "Orbit".to_owned()),
            ]
        );
    });
    window.update(|_, cx| {
        dialog.update(cx, |dialog, cx| {
            dialog.filter(IssueFilter::Organization(Some(beta.clone())), cx);
        });
    });
    dialog.read_with(window, |dialog, cx| {
        assert_eq!(dialog.rows.len(), 2, "Beta's two Kaneo tasks");
        let names: Vec<_> = dialog
            .project_choices(cx)
            .into_iter()
            .map(|(_, label)| label)
            .collect();
        assert_eq!(names, ["Board", "Docs"]);
    });
    window.update(|_, cx| {
        dialog.update(cx, |dialog, cx| {
            dialog.filter(
                IssueFilter::Project(Some(IssueProject {
                    organization: beta.clone(),
                    id: "p-docs".to_owned(),
                })),
                cx,
            );
        });
    });
    assert_eq!(identifiers(&dialog, window), ["KAN-5"]);
    window.update(|_, cx| {
        dialog.update(cx, |dialog, cx| {
            dialog.filter(IssueFilter::Project(None), cx);
            dialog.filter(IssueFilter::Organization(None), cx);
        });
    });
    assert_eq!(
        identifiers(&dialog, window).len(),
        8,
        "All brings back the forge's issue and the one outside any project"
    );
}

#[gpui::test]
fn equal_project_names_of_two_organizations_stay_two_choices(cx: &mut TestAppContext) {
    let (window, _, dialog) = dialog_over(cx, two_machines(), there());
    dialog.read_with(window, |dialog, cx| {
        let boards: Vec<_> = dialog
            .project_choices(cx)
            .into_iter()
            .filter(|(_, label)| label.ends_with("Board"))
            .collect();
        assert_eq!(boards.len(), 2);
        assert_ne!(boards[0].1, boards[1].1, "each leads with its organization");
    });
}

#[gpui::test]
fn a_choice_that_vanishes_after_a_reload_falls_back_to_all(cx: &mut TestAppContext) {
    let (window, app, dialog) = dialog_over(cx, two_machines(), there());
    let orbit = IssueOrganization::linear("org-orbit");
    window.update(|_, cx| {
        dialog.update(cx, |dialog, cx| {
            dialog.filter(IssueFilter::Organization(Some(orbit)), cx);
        });
        app.update(cx, |app, cx| {
            let own = mixed_backlog(there(), (7, 8))
                .into_iter()
                .filter(|issue| !format!("{:?}", issue.key).contains("org-orbit"))
                .collect();
            app.trackers.fold_elsewhere(
                env(2),
                crate::state::trackers::Fed::Event(TrackersEvent::Resubscribed {
                    issues: own,
                    freshness: Vec::new(),
                }),
            );
            cx.notify();
        });
    });
    window.run_until_parked();
    dialog.read_with(window, |dialog, _| {
        assert_eq!(dialog.made_at.3, None, "Orbit has no issue left");
        assert_eq!(dialog.rows.len(), 7);
    });
}

/// A Studio daemon that makes each Workspace under the id asked for and
/// seeds it, recording what it was asked.
fn studio() -> FakeDaemon {
    use serde_json::json;
    FakeDaemon::start(|request| match request["type"].as_str() {
        Some("create_workspace") => {
            let mut summary = serde_json::to_value(workspace(7, 101, "made")).unwrap();
            summary["id"] = request["id"].clone();
            json!({"ok": {"type": "workspace", "summary": summary, "notices": []}})
        }
        Some("integrations") if request["integrations"] == "issue_seed" => {
            json!({"ok": {"type": "integrations", "integrations": "seed", "prompt": "Do it", "attachments": []}})
        }
        Some("integrations") if request["integrations"] == "overview" => {
            overview(&[(7, "org-acme")], &[])
        }
        _ => done(),
    })
}

#[gpui::test]
fn creating_from_another_machines_issue_goes_to_its_daemon_with_its_own_account(
    cx: &mut TestAppContext,
) {
    FakeDaemon::allow(cx);
    let fake = studio();
    let runtime = crate::runtime::start().expect("the runtime starts");
    let io = crate::runtime::Io::new(runtime.handle().clone());
    let client = runtime
        .block_on(Client::connect(fake.socket(), "create from tests"))
        .expect("the fake answers");
    let state = two_machines()
        .with_io(&io)
        .with_environment_client(env(2), client);
    let (window, _, dialog) = dialog_over(cx, state, here());
    window.update(|_, cx| {
        dialog.update(cx, |dialog, cx| dialog.retarget(there(), cx));
    });
    window.run_until_parked();
    let key = RowKey::Issue(dialog.read_with(window, |dialog, _| {
        dialog
            .rows
            .iter()
            .find(|row| row.lead.as_deref() == Some("AC-1"))
            .map(|row| match &row.act {
                super::super::Act::Issue(issue) => issue.key.clone(),
                super::super::Act::Source(_) => unreachable!("an issue row"),
            })
            .expect("Acme's first issue is listed")
    }));
    window.update(|window, cx| {
        dialog.update(cx, |dialog, cx| dialog.act(&key, false, window, cx));
    });
    wait_until(cx, |_| !fake.requests("create_workspace").is_empty());
    let asked = fake.requests("create_workspace");
    let text = asked[0].to_string();
    assert!(
        text.contains(&there().to_string()),
        "the Workspace is made of Studio's clone: {text}"
    );
    assert!(
        text.contains("00000000-0000-0000-0000-000000000007"),
        "with Studio's account for the sign-in: {text}"
    );
}

#[gpui::test]
fn the_remote_backlog_is_followed_through_its_client_once_and_dropped_when_it_leaves(
    cx: &mut TestAppContext,
) {
    use serde_json::json;
    FakeDaemon::allow(cx);
    let issues = serde_json::to_value(mixed_backlog(there(), (7, 8))).unwrap();
    let fake = FakeDaemon::start(move |request| match request["type"].as_str() {
        Some("integrations") if request["integrations"] == "subscribe_trackers" => {
            json!({"ok": {"type": "integrations", "integrations": "trackers", "issues": issues, "freshness": []}})
        }
        _ => done(),
    });
    let runtime = crate::runtime::start().expect("the runtime starts");
    let io = crate::runtime::Io::new(runtime.handle().clone());
    let client = runtime
        .block_on(Client::connect(fake.socket(), "follow tests"))
        .expect("the fake answers");
    let app = cx.new(|_| {
        AppState::two_environments()
            .with_io(&io)
            .with_environment_client(env(2), client)
    });
    assert!(app.read_with(cx, |app, _| app.backlog_unfollowed(env(2))));
    app.update(cx, |app, cx| {
        crate::state::trackers::follow_environment(app, env(2), cx);
        crate::state::trackers::follow_environment(app, env(2), cx);
    });
    wait_until(cx, |cx| {
        app.read_with(cx, |app, _| app.backlog_issues_for(there()).len() == 8)
    });
    assert_eq!(
        fake.requests("integrations")
            .iter()
            .filter(|request| request["integrations"] == "subscribe_trackers")
            .count(),
        1,
        "asking twice follows once"
    );
    app.update(cx, |app, cx| {
        app.receive_from(
            Slot::Other(0),
            Feed::Event(WorkspacesEvent::Disconnected),
            cx,
        );
    });
    app.read_with(cx, |app, _| {
        assert!(
            app.backlog_for(there()).is_none(),
            "dropped with the connection"
        );
    });
}

/// A Studio daemon that refuses the first `subscribe_trackers` and answers
/// every later one with `issues`.
fn refusing_once(issues: serde_json::Value) -> FakeDaemon {
    use serde_json::json;
    use std::sync::atomic::{AtomicBool, Ordering};
    let refused = AtomicBool::new(false);
    FakeDaemon::start(move |request| match request["integrations"].as_str() {
        Some("subscribe_trackers") if !refused.swap(true, Ordering::Relaxed) => {
            json!({"err": {"code": "unsupported"}})
        }
        Some("subscribe_trackers") => {
            json!({"ok": {"type": "integrations", "integrations": "trackers", "issues": issues, "freshness": []}})
        }
        Some("refresh_trackers") => {
            json!({"ok": {"type": "integrations", "integrations": "freshness", "freshness": []}})
        }
        _ => done(),
    })
}

#[gpui::test]
fn a_refused_first_subscribe_is_unavailable_until_try_again_brings_the_rows(
    cx: &mut TestAppContext,
) {
    FakeDaemon::allow(cx);
    let fake = refusing_once(serde_json::to_value(mixed_backlog(there(), (7, 8))).unwrap());
    let runtime = crate::runtime::start().expect("the runtime starts");
    let io = crate::runtime::Io::new(runtime.handle().clone());
    let client = runtime
        .block_on(Client::connect(fake.socket(), "retry tests"))
        .expect("the fake answers");
    let state = AppState::two_environments()
        .with_io(&io)
        .with_environment_client(env(2), client);
    let (window, app, dialog) = dialog_over(cx, state, there());
    crate::ui::chat::view::tests::settle(window, |cx| {
        cx.update(|_, cx| app.read(cx).backlog_standing(there()) == Standing::Failed)
    });
    window.update(|window, cx| window.draw(cx).clear(cx));
    let again = window
        .debug_bounds("issues-try-again")
        .expect("the state offers Try again");
    window.simulate_click(again.center(), gpui::Modifiers::none());
    crate::ui::chat::view::tests::settle(window, |cx| {
        cx.update(|_, cx| dialog.read(cx).rows.len() == 8)
    });
}

#[test]
fn a_loaded_backlog_whose_feed_failed_is_unavailable_over_an_empty_list() {
    let mut state = AppState::two_environments().with_backlog_in(env(2), Vec::new());
    assert_eq!(state.backlog_standing(there()), Standing::Ready);
    state
        .trackers
        .fold_elsewhere(env(2), crate::state::trackers::Fed::Failed);
    assert_eq!(state.backlog_standing(there()), Standing::Failed);
}

#[test]
fn a_failed_backlog_being_refreshed_says_loading() {
    let mut state = AppState::two_environments();
    state.trackers.backlog.feed_failed();
    state.trackers.backlog.refreshing = true;
    assert_eq!(state.backlog_standing(here()), Standing::Loading);
}

/// A source of `issues` that answered at `fetched_at` and failed with
/// `failure`, when given.
fn source(
    source: TrackerSource,
    fetched_at: Option<i64>,
    failure: Option<SourceProblem>,
) -> SourceFreshness {
    SourceFreshness {
        source,
        fetched_at,
        refreshing: false,
        failure,
        failure_since: None,
    }
}

#[test]
fn an_empty_list_is_loading_or_unavailable_until_a_source_of_the_repository_answered() {
    let github = |project| TrackerSource::Github {
        project,
        repo: None,
    };
    let linear = TrackerSource::Linear {
        account: ensemblr_core::integrations::LinearAccountId::from_uuid(uuid::Uuid::from_u128(7)),
    };
    let standing = |freshness: Vec<SourceFreshness>| {
        let mut state = AppState::two_environments().with_backlog_in(env(2), Vec::new());
        state.trackers.fold_elsewhere(
            env(2),
            crate::state::trackers::Fed::Event(TrackersEvent::Resubscribed {
                issues: Vec::new(),
                freshness,
            }),
        );
        state.backlog_standing(there())
    };
    let failed = || Some(SourceProblem::GhFailed);
    assert_eq!(
        standing(vec![
            source(linear.clone(), None, None),
            source(github(there()), None, failed()),
        ]),
        Standing::Loading
    );
    assert_eq!(
        standing(vec![
            source(linear.clone(), Some(1), failed()),
            source(github(there()), None, failed()),
        ]),
        Standing::Failed
    );
    assert_eq!(
        standing(vec![
            source(linear, Some(1), None),
            source(github(there()), None, failed()),
        ]),
        Standing::Ready
    );
    assert_eq!(
        standing(vec![source(github(here()), None, failed())]),
        Standing::Ready,
        "another repository's source doesn't count"
    );
}

#[gpui::test]
fn an_explicit_retry_follows_this_machines_failed_feed_again(cx: &mut TestAppContext) {
    FakeDaemon::allow(cx);
    let fake = refusing_once(serde_json::to_value(mixed_backlog(here(), (7, 8))).unwrap());
    let runtime = crate::runtime::start().expect("the runtime starts");
    let io = crate::runtime::Io::new(runtime.handle().clone());
    let client = runtime
        .block_on(Client::connect(fake.socket(), "own retry tests"))
        .expect("the fake answers");
    let app = cx.new(|_| {
        AppState::two_environments()
            .with_io(&io)
            .with_environment_client(env(1), client)
    });
    app.update(cx, crate::state::trackers::follow);
    wait_until(cx, |cx| {
        app.read_with(cx, |app, _| {
            app.trackers.backlog.failed && !app.trackers.following()
        })
    });
    cx.update(|cx| crate::state::trackers::retry_backlog_of(&app, here(), cx));
    app.read_with(cx, |app, _| {
        assert_eq!(app.backlog_standing(here()), Standing::Loading);
    });
    wait_until(cx, |cx| {
        app.read_with(cx, |app, _| app.trackers.backlog.issues().len() == 8)
    });
}

#[test]
fn a_list_is_unavailable_only_while_its_machine_cant_be_reached() {
    use crate::model::Connection;

    let mut state = AppState::two_environments();
    assert_eq!(state.backlog_standing(there()), Standing::Loading);
    state.fold_into(Slot::Other(0), Feed::Event(WorkspacesEvent::Disconnected));
    assert_eq!(state.backlog_standing(there()), Standing::Offline);
    for connection in [Connection::Unreachable, Connection::Incompatible] {
        let mut state = AppState::two_environments().with_backlog_in(env(1), Vec::new());
        assert_eq!(state.backlog_standing(here()), Standing::Ready);
        state.set_own_connection(connection);
        assert_eq!(state.backlog_standing(here()), Standing::Offline);
    }
}

#[test]
fn a_failed_source_being_retried_is_loading_until_it_answers() {
    let linear = TrackerSource::Linear {
        account: ensemblr_core::integrations::LinearAccountId::from_uuid(uuid::Uuid::from_u128(7)),
    };
    let mut state = AppState::two_environments().with_backlog_in(env(2), Vec::new());
    let mut said = |freshness: SourceFreshness| {
        state.trackers.fold_elsewhere(
            env(2),
            crate::state::trackers::Fed::Event(TrackersEvent::Resubscribed {
                issues: Vec::new(),
                freshness: vec![freshness],
            }),
        );
        state.backlog_standing(there())
    };
    let failed = || source(linear.clone(), Some(1), Some(SourceProblem::GhFailed));
    let retrying = || SourceFreshness {
        refreshing: true,
        ..failed()
    };
    assert_eq!(said(failed()), Standing::Failed);
    assert_eq!(said(retrying()), Standing::Loading);
    assert_eq!(said(source(linear.clone(), Some(2), None)), Standing::Ready);
    assert_eq!(said(retrying()), Standing::Loading);
    assert_eq!(said(failed()), Standing::Failed);
}

#[gpui::test]
fn refresh_is_off_while_the_destination_is_disconnected(cx: &mut TestAppContext) {
    FakeDaemon::allow(cx);
    let fake = studio();
    let runtime = crate::runtime::start().expect("the runtime starts");
    let io = crate::runtime::Io::new(runtime.handle().clone());
    let client = runtime
        .block_on(Client::connect(fake.socket(), "offline refresh tests"))
        .expect("the fake answers");
    let state = two_machines()
        .with_io(&io)
        .with_environment_client(env(2), client);
    let (window, app, dialog) = dialog_over(cx, state, there());
    let asked = || {
        fake.requests("integrations")
            .iter()
            .filter(|request| request["integrations"] == "refresh_trackers")
            .count()
    };
    wait_until(window, |_| asked() > 0);
    let opening = asked();
    dialog.read_with(window, |dialog, cx| assert!(!dialog.refresh_off(cx)));
    window.update(|_, cx| {
        app.update(cx, |app, cx| {
            app.receive_from(
                Slot::Other(0),
                Feed::Event(WorkspacesEvent::Disconnected),
                cx,
            );
        });
    });
    window.run_until_parked();
    window.update(|window, cx| window.draw(cx).clear(cx));
    let refresh = window
        .debug_bounds("create-from-refresh")
        .expect("Refresh stays in its row");
    window.simulate_click(refresh.center(), gpui::Modifiers::none());
    window.update(|window, cx| {
        crate::state::trackers::refresh_in(&app, env(2), Some(window.window_handle()), cx);
    });
    window.run_until_parked();
    std::thread::sleep(std::time::Duration::from_millis(200));
    dialog.read_with(window, |dialog, cx| assert!(dialog.refresh_off(cx)));
    assert_eq!(
        asked(),
        opening,
        "nothing was asked of a Machine that can't be reached"
    );
}

/// Studio dropping out of an open dialog keeps the Machine picker, so the
/// Machine that went away is named and the other can be picked.
#[gpui::test]
fn the_machine_picker_stays_while_the_shown_machine_is_away(cx: &mut TestAppContext) {
    let (window, app, _) = dialog_over(cx, two_machines(), there());
    window.update(|_, cx| {
        app.update(cx, |app, cx| {
            app.receive_from(
                Slot::Other(0),
                Feed::Event(WorkspacesEvent::Disconnected),
                cx,
            );
        });
    });
    window.run_until_parked();
    window.update(|window, cx| window.draw(cx).clear(cx));
    assert!(window.debug_bounds("create-from-machine").is_some());
}

#[gpui::test]
fn the_repository_menu_lists_each_once_and_one_holder_keeps_the_machine_picker(
    cx: &mut TestAppContext,
) {
    let (window, app, dialog) = dialog_over(cx, two_machines(), here());
    app.read_with(window, |app, _| {
        let listed: Vec<_> = super::super::repository_choices(app)
            .into_iter()
            .map(|(id, _)| id)
            .collect();
        assert_eq!(listed, [here(), project_id(102)]);
    });
    window.update(|window, cx| window.draw(cx).clear(cx));
    assert!(window.debug_bounds("create-from-machine").is_some());

    window.update(|_, cx| {
        dialog.update(cx, |dialog, cx| dialog.choose_project(project_id(102), cx));
    });
    window.run_until_parked();
    window.update(|window, cx| window.draw(cx).clear(cx));
    assert!(
        window.debug_bounds("create-from-machine").is_some(),
        "a repository one Machine holds can still be made on another"
    );
}

#[gpui::test]
fn choosing_a_machine_lists_its_backlog_until_another_repository_is_chosen(
    cx: &mut TestAppContext,
) {
    let (window, _, dialog) = dialog_over(cx, two_machines(), here());
    let own = identifiers(&dialog, window);
    window.update(|_, cx| {
        dialog.update(cx, |dialog, cx| dialog.retarget(there(), cx));
    });
    window.run_until_parked();
    assert_ne!(identifiers(&dialog, window), own);
    window.update(|_, cx| {
        dialog.update(cx, |dialog, cx| dialog.choose_project(here(), cx));
    });
    dialog.read_with(window, |dialog, _| {
        assert_eq!(
            dialog.project,
            there(),
            "the shown repository keeps its Machine"
        );
    });
    window.update(|_, cx| {
        dialog.update(cx, |dialog, cx| {
            dialog.choose_project(project_id(102), cx);
            dialog.choose_project(here(), cx);
        });
    });
    window.run_until_parked();
    assert_eq!(identifiers(&dialog, window), own);
}

#[gpui::test]
fn open_issues_leaves_the_empty_dialog_for_the_issues_view(cx: &mut TestAppContext) {
    use gpui_component::WindowExt as _;

    let state = AppState::two_environments().with_backlog_in(env(2), Vec::new());
    let (window, app, _) = dialog_over(cx, state, there());
    window.update(|_, cx| {
        app.update(cx, |app, cx| {
            app.set_issues_fixture(super::super::testing::two_organizations(), cx);
        });
    });
    window.run_until_parked();
    window.update(|window, cx| window.draw(cx).clear(cx));
    let open = window
        .debug_bounds("issues-open")
        .expect("the empty state offers Open Issues");
    window.simulate_click(open.center(), gpui::Modifiers::none());
    window.run_until_parked();
    app.read_with(window, |app, _| {
        assert_eq!(app.view(), crate::model::View::Issues);
    });
    window.update(|window, cx| assert!(!window.has_active_dialog(cx)));
}
