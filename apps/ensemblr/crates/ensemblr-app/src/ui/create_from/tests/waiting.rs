//! What holds while a New Workspace is being made (ADR 0263): a dismissal
//! cancels it, a lost destination gets nothing, a finished one closes only
//! its own dialog, and the list stays put meanwhile.

use std::time::Duration;

use ensemblr_client::{Client, WorkspacesEvent};
use gpui::{
    Entity, InteractiveElement as _, ParentElement as _, TestAppContext, VisualTestContext,
};
use gpui_component::WindowExt;
use serde_json::Value;

use super::super::filters::IssueFilter;
use super::cloning::{create_on, on_branches};
use super::elsewhere::{dialog_over, env, here, there, two_machines};
use crate::model::create_from::{IssueOrganization, Tab};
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
    let issue = crate::ui::create_from::testing::linear_issue(
        7,
        ("org-other", "Other"),
        None,
        (project_id(1), 7),
    );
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
