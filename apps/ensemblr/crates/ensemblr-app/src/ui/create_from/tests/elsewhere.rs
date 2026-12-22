//! Create from… over a destination on another Machine: the Issues tab lists
//! the Backlog of the Environment that holds the clone, whichever Machine
//! the app is on, and creates through that Environment's daemon with its
//! own account.

use ensemblr_client::integrations::TrackersEvent;
use ensemblr_client::{Client, WorkspacesEvent};
use ensemblr_core::{EnvironmentId, ProjectId};
use gpui::{AppContext as _, Entity, TestAppContext, VisualTestContext, px, size};

use super::super::filters::IssueFilter;
use super::super::testing::{linear_issue, long_backlog, mixed_backlog};
use super::super::{CreateFrom, RowKey};
use crate::model::create_from::{IssueOrganization, IssueProject, Tab};
use crate::model::trackers::Backlog;
use crate::model::workspaces::testing::{project_id, workspace};
use crate::state::app::{AppState, Feed};
use crate::state::environments::Slot;
use crate::state::fake_daemon::{FakeDaemon, done, wait_until};
use crate::strings::create_from as words;

/// Environment `n`, as `AppState::two_environments` numbers them: this
/// Machine is 1, Studio is 2.
fn env(n: u128) -> EnvironmentId {
    EnvironmentId::from_uuid(uuid::Uuid::from_u128(n))
}

/// This Machine's clone of the repository both Machines hold.
fn here() -> ProjectId {
    project_id(1)
}

/// Studio's clone of it.
fn there() -> ProjectId {
    project_id(101)
}

/// The two Machines, each with its own Backlog for its own clone.
fn two_machines() -> AppState {
    AppState::two_environments()
        .with_backlog_in(env(1), long_backlog())
        .with_backlog_in(env(2), mixed_backlog(there(), (7, 8)))
}

/// Create from… on the Issues tab for `destination` over `state`, in a
/// window of `cx`. Returns the painted window, the app and the dialog.
fn dialog_over(
    cx: &mut TestAppContext,
    state: AppState,
    destination: ProjectId,
) -> (
    &mut VisualTestContext,
    Entity<AppState>,
    Entity<CreateFrom>,
) {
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

    let late = vec![linear_issue(
        40,
        ("org-late", "Late"),
        None,
        (there(), 7),
    )];
    window.update(|_, cx| {
        app.update(cx, |app, cx| {
            let held = app.trackers.fold_elsewhere(
                env(2),
                0,
                crate::state::trackers::Fed::Event(TrackersEvent::Resubscribed {
                    issues: late,
                    freshness: Vec::new(),
                }),
            );
            assert!(held, "Studio's follower is still its own");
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
fn a_reply_of_an_earlier_connection_is_dropped_after_the_environment_reconnects(
    cx: &mut TestAppContext,
) {
    let (window, app, _) = dialog_over(cx, two_machines(), there());
    window.update(|_, cx| {
        app.update(cx, |app, cx| {
            let reconnected = Some(env(2));
            assert!(crate::state::trackers::settle(app, reconnected));
            let stale = app.trackers.fold_elsewhere(
                env(2),
                0,
                crate::state::trackers::Fed::Event(TrackersEvent::Disconnected),
            );
            assert!(!stale, "no follower is left to take the reply");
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
            app.receive_from(Slot::Other(0), Feed::Event(WorkspacesEvent::Disconnected), cx);
        });
    });
    window.run_until_parked();
    dialog.read_with(window, |dialog, cx| {
        assert!(dialog.rows.is_empty());
        assert_eq!(dialog.status(cx), words::ISSUES_UNAVAILABLE.to_string());
    });
}

#[gpui::test]
fn a_destination_still_loading_says_loading_not_empty(cx: &mut TestAppContext) {
    let state = AppState::two_environments().with_backlog_in(env(1), long_backlog());
    let (window, _, dialog) = dialog_over(cx, state, there());
    dialog.read_with(window, |dialog, cx| {
        assert!(dialog.rows.is_empty());
        assert_eq!(dialog.status(cx), words::LOADING.to_string());
    });
}

#[test]
fn a_destination_not_following_its_daemon_is_unavailable_until_it_does() {
    use crate::model::trackers::Standing;
    let mut state = AppState::two_environments();
    assert_eq!(state.backlog_standing(there()), Standing::Loading);
    state.fold_into(Slot::Other(0), Feed::Event(WorkspacesEvent::Disconnected));
    assert_eq!(state.backlog_standing(there()), Standing::Unavailable);
}

#[gpui::test]
fn mixed_linear_and_kaneo_give_marked_organizations_and_kaneo_projects(cx: &mut TestAppContext) {
    let (window, _, dialog) = dialog_over(cx, two_machines(), there());
    let beta = IssueOrganization {
        service: crate::model::create_from::Service::Kaneo,
        id: "kan-beta".to_owned(),
    };
    dialog.read_with(window, |dialog, cx| {
        let labels: Vec<_> = dialog
            .organization_choices(cx)
            .into_iter()
            .map(|(organization, label)| (organization.service, label))
            .collect();
        use crate::model::create_from::Service::{Kaneo, Linear};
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
                0,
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
    let (window, _, dialog) = dialog_over(cx, state, there());
    let key = RowKey::Issue(
        dialog.read_with(window, |dialog, _| {
            dialog
                .rows
                .iter()
                .find(|row| row.lead.as_deref() == Some("AC-1"))
                .map(|row| match &row.act {
                    super::super::Act::Issue(issue) => issue.key.clone(),
                    super::super::Act::Source(_) => unreachable!("an issue row"),
                })
                .expect("Acme's first issue is listed")
        }),
    );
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
        app.receive_from(Slot::Other(0), Feed::Event(WorkspacesEvent::Disconnected), cx);
    });
    app.read_with(cx, |app, _| {
        assert!(app.backlog_for(there()).is_none(), "dropped with the connection");
    });
}

#[test]
fn a_backlog_that_failed_to_follow_says_so_until_it_answers() {
    let mut backlog = Backlog::default();
    backlog.feed_failed();
    assert!(backlog.failed && !backlog.loaded);
    backlog.reset(Vec::new(), Vec::new());
    assert!(!backlog.failed && backlog.loaded);
}
