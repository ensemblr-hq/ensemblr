//! What holds while a New Workspace is being made (ADR 0263): a dismissal
//! cancels it, a lost destination gets nothing, a finished one closes only
//! its own dialog, and the list stays put meanwhile.

use std::time::Duration;

use ensemblr_client::{Client, WorkspacesEvent};
use ensemblr_core::ProjectId;
use ensemblr_core::integrations::TrackerIssue;
use gpui::{
    Entity, InteractiveElement as _, ParentElement as _, TestAppContext, VisualTestContext,
};
use gpui_component::WindowExt;
use serde_json::Value;

use super::super::filters::IssueFilter;
use super::super::testing::{linear_issue, reconnect_studio, relist};
use super::super::{CreateFrom, RowKey};
use super::cloning::{create_on, on_branches};
use super::elsewhere::{dialog_over, env, here, there, two_machines};
use crate::model::create_from::{IssueOrganization, IssueProject, Tab};
use crate::model::workspaces::testing::project_id;
use crate::state::app::{AppState, Feed};
use crate::state::environments::Slot;
use crate::state::fake_daemon::cloning::{Clones, big_tasty, held_clone, with_big_tasty};
use crate::state::fake_daemon::{FakeDaemon, done, wait_until};

/// Turns motion on in `window`, so a closing dialog stays for its exit fade.
fn with_motion(window: &mut VisualTestContext) {
    window.update(|window, cx| {
        cx.set_reduce_motion(false);
        window.draw(cx).clear(cx);
    });
}

/// Lets an answer that is on its way arrive, then runs what follows it.
fn settle(window: &mut VisualTestContext) {
    std::thread::sleep(Duration::from_millis(100));
    window.run_until_parked();
    window.update(|window, cx| window.draw(cx).clear(cx));
}

/// Waits until `app` holds the clone `BigTasty` was asked for.
fn wait_for_clone(app: &Entity<AppState>, window: &mut VisualTestContext) {
    wait_until(window, |cx| {
        app.read_with(cx, |app, _| {
            app.clone_on(here(), env(3)) == Some(project_id(301))
        })
    });
}

#[gpui::test]
fn escape_during_the_clone_never_creates_while_the_dialog_fades(cx: &mut TestAppContext) {
    let (release, clones) = held_clone();
    let fake = big_tasty(clones);
    let (state, _runtime) = with_big_tasty(two_machines(), &fake, cx);
    let (window, app, dialog) = dialog_over(cx, state, here());
    on_branches(&dialog, window);
    create_on(&dialog, 3, window);
    wait_until(window, |_| !fake.requests("clone_project").is_empty());
    with_motion(window);

    window.simulate_keystrokes("escape");
    drop(dialog);
    release.send(()).expect("the clone waits");
    wait_for_clone(&app, window);
    settle(window);

    assert_eq!(fake.requests("create_workspace"), Vec::<Value>::new());
}

#[gpui::test]
fn a_destination_removed_during_the_clone_gets_no_create(cx: &mut TestAppContext) {
    let (release, clones) = held_clone();
    let fake = big_tasty(clones);
    let own = FakeDaemon::start(|_| done());
    let (state, runtime) = with_big_tasty(two_machines(), &fake, cx);
    let client = runtime
        .block_on(Client::connect(own.socket(), "own"))
        .expect("the fake answers");
    let state = state.with_environment_client(env(1), client);
    let (window, app, dialog) = dialog_over(cx, state, here());
    on_branches(&dialog, window);
    create_on(&dialog, 3, window);
    wait_until(window, |_| !fake.requests("clone_project").is_empty());

    window.update(|_, cx| app.update(cx, |app, cx| app.remove_environment(1, cx)));
    release.send(()).expect("the clone waits");
    wait_until(window, |cx| {
        cx.run_until_parked();
        dialog.read_with(cx, |dialog, _| dialog.failed.is_some())
    });
    settle(window);

    assert_eq!(fake.requests("create_workspace"), Vec::<Value>::new());
    assert_eq!(own.requests("create_workspace"), Vec::<Value>::new());
}

#[gpui::test]
fn a_finished_create_closes_its_own_dialog_and_not_one_above_it(cx: &mut TestAppContext) {
    let (release, clones) = held_clone();
    let fake = big_tasty(clones);
    let (state, _runtime) = with_big_tasty(two_machines(), &fake, cx);
    let (window, _, dialog) = dialog_over(cx, state, here());
    on_branches(&dialog, window);
    create_on(&dialog, 3, window);
    wait_until(window, |_| !fake.requests("clone_project").is_empty());
    window.update(|window, cx| {
        ensemblr_ui::dialog::open(
            ensemblr_ui::dialog::Kind::Confirm,
            ensemblr_ui::dialog::Size::Small,
            window,
            cx,
            |dialog, _, _| {
                let body = gpui::div()
                    .debug_selector(|| "above".to_owned())
                    .child("Above");
                ("Above".into(), dialog.child(body))
            },
        );
    });
    settle(window);

    release.send(()).expect("the clone waits");
    wait_until(window, |cx| {
        cx.run_until_parked();
        !fake.requests("create_workspace").is_empty()
    });
    settle(window);
    assert!(
        window.debug_bounds("above").is_some(),
        "the one above stays"
    );
    window.update(|window, cx| {
        dialog.update(cx, |dialog, cx| {
            if let Some(key) = dialog.selected_key().cloned() {
                dialog.act(&key, false, window, cx);
            }
        });
    });
    settle(window);
    assert_eq!(fake.requests("create_workspace").len(), 1, "made once");

    window.update(WindowExt::close_dialog);
    settle(window);
    assert!(
        !window.update(WindowExt::has_active_dialog),
        "its own dialog closes once it is on top again"
    );
}

#[gpui::test]
fn the_list_holds_still_while_a_workspace_is_being_made(cx: &mut TestAppContext) {
    let (release, clones) = held_clone();
    let fake = big_tasty(clones);
    let (state, _runtime) = with_big_tasty(two_machines(), &fake, cx);
    let (window, app, dialog) = dialog_over(cx, state, here());
    on_branches(&dialog, window);
    create_on(&dialog, 3, window);
    wait_until(window, |_| !fake.requests("clone_project").is_empty());
    let shown = |window: &VisualTestContext| {
        dialog.read_with(window, |dialog, _| {
            let titles: Vec<String> = dialog.rows.iter().map(|r| r.title.to_string()).collect();
            (dialog.tab, titles, format!("{:?}", dialog.selected_key()))
        })
    };
    let before = shown(window);

    window.simulate_input("zzz");
    window.simulate_keystrokes("down");
    window.update(|window, cx| {
        dialog.update(cx, |dialog, cx| {
            dialog.show_tab(Tab::PullRequests, window, cx);
            let acme = IssueOrganization::linear("org-acme");
            dialog.filter(IssueFilter::Organization(Some(acme)), cx);
        });
    });
    window.run_until_parked();

    assert_eq!(shown(window), before);
    app.read_with(window, |app, _| {
        assert!(app.create_from.organization.is_none());
    });
    drop(release);
}

#[gpui::test]
fn a_listing_machine_that_drops_out_lists_a_connected_copy(cx: &mut TestAppContext) {
    let fake = big_tasty(Clones::default());
    let (state, _runtime) = with_big_tasty(two_machines(), &fake, cx);
    let (window, app, dialog) = dialog_over(cx, state, there());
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

    window.update(|_, cx| {
        dialog.update(cx, |dialog, cx| dialog.choose_machine(env(3), cx));
    });

    dialog.read_with(window, |dialog, _| {
        assert_eq!(dialog.project, here(), "this Mac's clone lists");
        assert_eq!(dialog.machine, Some(env(3)), "the destination stays");
    });
}

#[gpui::test]
fn an_issue_the_destination_is_not_signed_in_for_clones_nothing(cx: &mut TestAppContext) {
    let fake = big_tasty(Clones::default());
    let issue = linear_issue(7, ("org-other", "Other"), None, (project_id(1), 7));
    let state = AppState::two_environments().with_backlog_in(env(1), vec![issue]);
    let (state, _runtime) = with_big_tasty(state, &fake, cx);
    let (window, _, dialog) = dialog_over(cx, state, here());

    create_on(&dialog, 3, window);
    wait_until(window, |cx| {
        cx.run_until_parked();
        dialog.read_with(cx, |dialog, _| dialog.failed.is_some())
    });

    assert_eq!(fake.requests("clone_project"), Vec::<Value>::new());
    assert_eq!(fake.requests("create_workspace"), Vec::<Value>::new());
    assert!(window.update(WindowExt::has_active_dialog));
}

/// Takes Studio off the network in `app`, through `window`.
fn disconnect_studio(app: &Entity<AppState>, window: &mut VisualTestContext) {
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
}

#[gpui::test]
fn a_listing_machine_that_drops_after_the_pick_lists_a_connected_copy(cx: &mut TestAppContext) {
    let fake = big_tasty(Clones::default());
    let (state, _runtime) = with_big_tasty(two_machines(), &fake, cx);
    let (window, app, dialog) = dialog_over(cx, state, there());
    window.update(|_, cx| {
        dialog.update(cx, |dialog, cx| dialog.choose_machine(env(3), cx));
    });

    disconnect_studio(&app, window);

    dialog.read_with(window, |dialog, _| {
        assert_eq!(dialog.project, here(), "this Mac's clone lists");
        assert_eq!(dialog.machine, Some(env(3)), "the destination stays");
    });
}

#[gpui::test]
fn a_failure_stays_when_the_listing_machine_drops(cx: &mut TestAppContext) {
    let fake = big_tasty(Clones {
        refused: 1,
        ..Clones::default()
    });
    let (state, _runtime) = with_big_tasty(two_machines(), &fake, cx);
    let (window, app, dialog) = dialog_over(cx, state, there());
    on_branches(&dialog, window);
    create_on(&dialog, 3, window);
    wait_until(window, |cx| {
        cx.run_until_parked();
        dialog.read_with(cx, |dialog, _| dialog.failed.is_some())
    });

    disconnect_studio(&app, window);

    dialog.read_with(window, |dialog, _| {
        assert_eq!(dialog.project, here());
        assert_eq!(dialog.machine, Some(env(3)));
        assert!(dialog.failed.is_some(), "why it wasn't made stays");
    });
}

#[gpui::test]
fn a_failure_whose_issue_left_the_list_is_said_in_a_toast(cx: &mut TestAppContext) {
    let (release, clones) = held_clone();
    let fake = big_tasty(Clones {
        refused: 1,
        ..clones
    });
    let issues =
        [40, 41].map(|number| linear_issue(number, ("org-acme", "Acme"), None, (project_id(1), 7)));
    let state = AppState::two_environments().with_backlog_in(env(1), issues.to_vec());
    let (state, _runtime) = with_big_tasty(state, &fake, cx);
    let (window, app, dialog) = dialog_over(cx, state, here());
    create_on(&dialog, 3, window);
    wait_until(window, |_| !fake.requests("clone_project").is_empty());

    relist(&app, vec![issues[0].clone()], window);
    release.send(()).expect("the clone waits");
    wait_until(window, |cx| {
        cx.run_until_parked();
        dialog.read_with(cx, |dialog, _| dialog.creating.is_none())
    });
    settle(window);

    dialog.read_with(window, |dialog, _| {
        assert_eq!(dialog.failed, None, "no row is left to say it beside");
    });
    assert_eq!(
        window.update(|window, cx| window.notifications(cx).len()),
        1
    );
}

#[gpui::test]
fn the_filters_keep_their_choice_while_a_workspace_is_being_made(cx: &mut TestAppContext) {
    let (release, clones) = held_clone();
    let fake = big_tasty(clones);
    let acme = linear_issue(40, ("org-acme", "Acme"), Some("Helix"), (project_id(1), 7));
    let other = linear_issue(41, ("org-other", "Other"), None, (project_id(1), 7));
    let state = AppState::two_environments().with_backlog_in(env(1), vec![acme, other.clone()]);
    let (state, _runtime) = with_big_tasty(state, &fake, cx);
    let (window, app, dialog) = dialog_over(cx, state, here());
    let organization = IssueOrganization::linear("org-acme");
    window.update(|_, cx| {
        dialog.update(cx, |dialog, cx| {
            dialog.filter(IssueFilter::Organization(Some(organization.clone())), cx);
            let project = IssueProject::linear("org-acme", "Helix");
            dialog.filter(IssueFilter::Project(Some(project)), cx);
        });
    });
    create_on(&dialog, 3, window);
    wait_until(window, |_| !fake.requests("clone_project").is_empty());

    relist(&app, vec![other], window);

    dialog.read_with(window, |dialog, cx| {
        assert!(
            dialog
                .organization_choices(cx)
                .iter()
                .any(|(listed, _)| *listed == organization)
        );
        assert!(dialog.issue_project(cx).is_some());
    });
    drop(release);
}

#[gpui::test]
fn a_picked_machine_that_is_removed_keeps_the_picker(cx: &mut TestAppContext) {
    let fake = big_tasty(Clones::default());
    let (state, _runtime) = with_big_tasty(two_machines(), &fake, cx);
    let (window, app, dialog) = dialog_over(cx, state, here());
    window.update(|_, cx| app.update(cx, |app, cx| app.remove_environment(0, cx)));
    window.update(|_, cx| {
        dialog.update(cx, |dialog, cx| dialog.choose_machine(env(3), cx));
    });

    window.update(|_, cx| app.update(cx, |app, cx| app.remove_environment(0, cx)));
    window.run_until_parked();
    window.update(|window, cx| window.draw(cx).clear(cx));

    assert!(window.debug_bounds("create-from-machine").is_some());
}

#[gpui::test]
fn a_failure_too_long_for_its_row_is_said_under_the_list(cx: &mut TestAppContext) {
    let (window, _, dialog) = dialog_over(cx, two_machines(), here());
    on_branches(&dialog, window);
    let show = |why: &str, window: &mut VisualTestContext| {
        window.update(|_, cx| {
            dialog.update(cx, |dialog, cx| dialog.show_made(Some(why), cx));
        });
        for _ in 0..3 {
            window.run_until_parked();
            window.update(|window, cx| window.draw(cx).clear(cx));
        }
    };

    show("Refused.", window);
    assert!(window.debug_bounds("create-from-failed-0").is_some());
    assert!(window.debug_bounds("create-from-failed-below").is_none());

    show(
        &"Couldn't clone to a Machine with a long name. ".repeat(8),
        window,
    );
    assert!(window.debug_bounds("create-from-failed-below").is_some());
    assert!(window.debug_bounds("create-from-failed-0").is_none());
}

#[gpui::test]
fn cancel_during_the_clone_never_creates(cx: &mut TestAppContext) {
    let (release, clones) = held_clone();
    let fake = big_tasty(clones);
    let (state, _runtime) = with_big_tasty(two_machines(), &fake, cx);
    let (window, app, dialog) = dialog_over(cx, state, here());
    on_branches(&dialog, window);
    create_on(&dialog, 3, window);
    wait_until(window, |_| !fake.requests("clone_project").is_empty());
    with_motion(window);
    let cancel = window.debug_bounds("create-from-cancel").expect("Cancel");

    window.simulate_click(cancel.center(), gpui::Modifiers::none());
    drop(dialog);
    release.send(()).expect("the clone waits");
    wait_for_clone(&app, window);
    settle(window);

    assert_eq!(fake.requests("create_workspace"), Vec::<Value>::new());
    assert!(!window.update(WindowExt::has_active_dialog));
}

/// The dialog on Studio's clone listing issues 40 and 41, on Issues, with the
/// second row picked, and its app and window. The create it starts on
/// `BigTasty`, which `fake` answers, is refused or held as `fake` says.
fn creating_the_second_studio_issue<'a>(
    fake: &FakeDaemon,
    cx: &'a mut TestAppContext,
) -> (
    &'a mut VisualTestContext,
    Entity<AppState>,
    Entity<CreateFrom>,
    RowKey,
    tokio::runtime::Runtime,
) {
    let state = AppState::two_environments().with_backlog_in(env(2), issues_taken_by(there()));
    let (state, runtime) = with_big_tasty(state, fake, cx);
    let (window, app, dialog) = dialog_over(cx, state, there());
    window.update(|_, cx| dialog.update(cx, |dialog, cx| dialog.step(1, cx)));
    let key = dialog.read_with(window, |dialog, _| dialog.rows[1].key.clone());
    create_on(&dialog, 3, window);
    (window, app, dialog, key, runtime)
}

/// Linear issues 40 and 41, taken by the clone `taker`.
fn issues_taken_by(taker: ProjectId) -> Vec<TrackerIssue> {
    [40, 41]
        .map(|number| linear_issue(number, ("org-acme", "Acme"), None, (taker, 7)))
        .to_vec()
}

/// Waits until the refused create of `dialog` is over.
fn wait_for_refusal(dialog: &Entity<CreateFrom>, window: &mut VisualTestContext) {
    wait_until(window, |cx| {
        cx.run_until_parked();
        dialog.read_with(cx, |dialog, _| dialog.creating.is_none())
    });
    settle(window);
}

/// The picked row, the titles of the rows and the failure shown.
fn picked(
    dialog: &Entity<CreateFrom>,
    window: &VisualTestContext,
) -> (Option<RowKey>, usize, bool) {
    dialog.read_with(window, |dialog, _| {
        (
            dialog.selected_key().cloned(),
            dialog.rows.len(),
            dialog.failed.is_some(),
        )
    })
}

#[gpui::test]
fn the_picked_row_outlives_a_drop_after_a_failed_create(cx: &mut TestAppContext) {
    let fake = big_tasty(Clones {
        refused: 1,
        ..Clones::default()
    });
    let (window, app, dialog, key, _runtime) = creating_the_second_studio_issue(&fake, cx);
    wait_for_refusal(&dialog, window);

    disconnect_studio(&app, window);

    assert_eq!(picked(&dialog, window), (Some(key.clone()), 0, true));
    relist(&app, issues_taken_by(here()), window);
    assert_eq!(picked(&dialog, window), (Some(key), 2, true));
}

#[gpui::test]
fn the_picked_row_outlives_a_drop_during_the_create(cx: &mut TestAppContext) {
    let (release, clones) = held_clone();
    let fake = big_tasty(Clones {
        refused: 1,
        ..clones
    });
    let (window, app, dialog, key, _runtime) = creating_the_second_studio_issue(&fake, cx);
    wait_until(window, |_| !fake.requests("clone_project").is_empty());

    disconnect_studio(&app, window);
    release.send(()).expect("the clone waits");
    wait_for_refusal(&dialog, window);

    assert_eq!(
        window.update(|window, cx| window.notifications(cx).len()),
        0
    );
    relist(&app, issues_taken_by(here()), window);
    assert_eq!(picked(&dialog, window), (Some(key), 2, true));
}

#[gpui::test]
fn a_failed_row_gone_after_a_drop_is_said_once_and_enter_does_nothing(cx: &mut TestAppContext) {
    let fake = big_tasty(Clones {
        refused: 1,
        ..Clones::default()
    });
    let (window, app, dialog, key, _runtime) = creating_the_second_studio_issue(&fake, cx);
    wait_for_refusal(&dialog, window);
    disconnect_studio(&app, window);
    let mut kept = issues_taken_by(here());
    kept.retain(|issue| key != RowKey::Issue(issue.key.clone()));

    relist(&app, kept.clone(), window);
    relist(&app, kept, window);
    window.update(|_, cx| dialog.update(cx, |dialog, cx| dialog.choose_machine(env(3), cx)));
    window.simulate_keystrokes("enter");
    settle(window);

    assert_eq!(
        window.update(|window, cx| window.notifications(cx).len()),
        1
    );
    assert_eq!(picked(&dialog, window), (Some(key), 1, false));
    assert_eq!(fake.requests("clone_project").len(), 1);
}

#[gpui::test]
fn the_picked_row_outlives_a_drop_of_the_only_listing(cx: &mut TestAppContext) {
    let fake = big_tasty(Clones::default());
    let state = AppState::two_environments().with_backlog_in(env(2), issues_taken_by(there()));
    let (state, _runtime) = with_big_tasty(state, &fake, cx);
    let (window, app, dialog) = dialog_over(cx, state, there());
    window.update(|_, cx| dialog.update(cx, |dialog, cx| dialog.step(1, cx)));
    let key = dialog.read_with(window, |dialog, _| dialog.rows[1].key.clone());

    disconnect_studio(&app, window);
    assert_eq!(picked(&dialog, window), (Some(key.clone()), 0, false));

    reconnect_studio(&app, issues_taken_by(there()), window);
    assert_eq!(picked(&dialog, window), (Some(key), 2, false));
}

#[gpui::test]
fn a_failed_row_that_leaves_the_search_is_said_once_and_enter_does_nothing(
    cx: &mut TestAppContext,
) {
    let (release, clones) = held_clone();
    let fake = big_tasty(Clones {
        refused: 1,
        ..clones
    });
    let mut issues = issues_taken_by(here());
    let state = AppState::two_environments().with_backlog_in(env(1), issues.clone());
    let (state, _runtime) = with_big_tasty(state, &fake, cx);
    let (window, app, dialog) = dialog_over(cx, state, here());
    window.simulate_input("issue");
    window.update(|_, cx| dialog.update(cx, |dialog, cx| dialog.step(1, cx)));
    let key = dialog.read_with(window, |dialog, _| dialog.rows[1].key.clone());
    create_on(&dialog, 3, window);
    wait_until(window, |_| !fake.requests("clone_project").is_empty());

    for issue in &mut issues {
        if key == RowKey::Issue(issue.key.clone()) {
            "Acme renamed".clone_into(&mut issue.title);
        }
    }
    relist(&app, issues, window);
    release.send(()).expect("the clone waits");
    wait_for_refusal(&dialog, window);
    assert_eq!(
        window.update(|window, cx| window.notifications(cx).len()),
        1
    );
    window.simulate_keystrokes("enter");
    settle(window);

    assert_eq!(picked(&dialog, window), (Some(key), 1, false));
    assert_eq!(fake.requests("clone_project").len(), 1);
}

#[gpui::test]
fn a_new_first_issue_leaves_the_picked_row(cx: &mut TestAppContext) {
    let fake = big_tasty(Clones::default());
    let state = AppState::two_environments().with_backlog_in(env(1), issues_taken_by(here()));
    let (state, _runtime) = with_big_tasty(state, &fake, cx);
    let (window, app, dialog) = dialog_over(cx, state, here());
    window.update(|_, cx| dialog.update(cx, |dialog, cx| dialog.step(1, cx)));
    let key = dialog.read_with(window, |dialog, _| dialog.rows[1].key.clone());

    let mut first = linear_issue(39, ("org-acme", "Acme"), None, (here(), 7));
    first.priority = 1;
    relist(
        &app,
        [vec![first], issues_taken_by(here())].concat(),
        window,
    );

    assert_eq!(picked(&dialog, window), (Some(key), 3, false));
}
