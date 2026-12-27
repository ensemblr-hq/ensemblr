//! Which issue the picker holds: only the user moves it (ADR 0263).

use ensemblr_core::integrations::TrackerIssue;
use gpui::{Entity, TestAppContext, VisualTestContext};

use super::super::IssuePicker;
use crate::model::workspaces::testing::project_id;
use crate::state::fake_daemon::FakeDaemon;

/// Linear issues 40 and 41, taken by the clone `taker`.
fn issues_taken_by(taker: ensemblr_core::ProjectId) -> Vec<TrackerIssue> {
    [40, 41]
        .map(|number| {
            crate::ui::create_from::testing::linear_issue(
                number,
                ("org-acme", "Acme"),
                None,
                (taker, 7),
            )
        })
        .to_vec()
}

/// The picker over `state`, `BigTasty` answered by `fake`, showing the clone
/// `listed` with its second issue picked. Returns the window, the app, the
/// picker, the key picked and the client's runtime.
fn second_issue_picked<'a>(
    fake: &FakeDaemon,
    state: crate::state::app::AppState,
    listed: ensemblr_core::ProjectId,
    cx: &'a mut TestAppContext,
) -> (
    &'a mut VisualTestContext,
    Entity<crate::state::app::AppState>,
    Entity<IssuePicker>,
    ensemblr_core::integrations::TrackerKey,
    tokio::runtime::Runtime,
) {
    use crate::state::fake_daemon::cloning::with_big_tasty;
    use gpui::AppContext as _;

    cx.update(|cx| {
        gpui_component::init(cx);
        ensemblr_ui::theme::init(cx);
        cx.set_reduce_motion(true);
    });
    let (state, runtime) = with_big_tasty(state, fake, cx);
    let (_, window) = cx.add_window_view(|window, cx| {
        let body = cx.new(|_| gpui::Empty);
        gpui::base::Root::new(body, window, cx)
    });
    let (app, picker, key) = window.update(|window, cx| {
        let app = cx.new(|_| state);
        let picker = super::super::show(&app, None, window, cx);
        let key = picker.update(cx, |picker, cx| {
            picker.retarget(listed, cx);
            picker.keep_selection(cx);
            picker.selected = picker.rows(cx).get(1).map(|issue| issue.key.clone());
            picker.selected.clone().expect("a second row")
        });
        (app, picker, key)
    });
    window.run_until_parked();
    (window, app, picker, key, runtime)
}

/// A state whose Studio lists issues 40 and 41 for its clone.
fn listed_on_studio() -> crate::state::app::AppState {
    let studio = ensemblr_core::EnvironmentId::from_uuid(uuid::Uuid::from_u128(2));
    crate::state::app::AppState::two_environments()
        .with_backlog_in(studio, issues_taken_by(project_id(101)))
}

/// Takes Studio off the network in `app`, through `window`.
pub(super) fn drop_studio(
    app: &Entity<crate::state::app::AppState>,
    window: &mut VisualTestContext,
) {
    use crate::state::app::Feed;
    use crate::state::environments::Slot;
    use ensemblr_client::WorkspacesEvent;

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

/// Presses Create on `BigTasty` for the picker's issue, through `window`.
fn create_on_big_tasty(picker: &Entity<IssuePicker>, window: &mut VisualTestContext) {
    let big_tasty = crate::state::fake_daemon::cloning::big_tasty_env();
    window.update(|window, cx| {
        picker.update(cx, |picker, cx| picker.choose_machine(big_tasty, cx));
        ensemblr_ui::dialog::submit(window, cx);
    });
}

/// Waits until the refused create of `picker` is over.
pub(super) fn wait_for_refusal(picker: &Entity<IssuePicker>, window: &mut VisualTestContext) {
    crate::state::fake_daemon::wait_until(window, |cx| {
        cx.run_until_parked();
        picker.read_with(cx, |picker, _| picker.making.is_none())
    });
}

/// The picker on Studio's clone, its second row picked and refused on
/// `BigTasty`, which `fake` answers, after Studio has dropped off the network.
/// Returns the window, the picker, the key picked and the client's runtime.
fn refused_on_a_listing_that_then_drops<'a>(
    fake: &FakeDaemon,
    cx: &'a mut TestAppContext,
) -> (
    &'a mut VisualTestContext,
    Entity<IssuePicker>,
    ensemblr_core::integrations::TrackerKey,
    tokio::runtime::Runtime,
) {
    let (window, app, picker, key, runtime) =
        second_issue_picked(fake, listed_on_studio(), project_id(101), cx);
    create_on_big_tasty(&picker, window);
    wait_for_refusal(&picker, window);
    drop_studio(&app, window);
    (window, picker, key, runtime)
}

#[gpui::test]
fn the_picked_issue_outlives_a_drop_after_a_failed_create(cx: &mut TestAppContext) {
    use crate::state::fake_daemon::cloning::{Clones, big_tasty};
    use crate::ui::create_from::testing::relist;

    let fake = big_tasty(Clones {
        refused: 1,
        ..Clones::default()
    });
    let (window, picker, key, _runtime) = refused_on_a_listing_that_then_drops(&fake, cx);
    let app = picker.read_with(window, |picker, _| picker.app.clone());

    relist(&app, issues_taken_by(project_id(1)), window);

    picker.read_with(window, |picker, _| {
        assert_eq!(picker.selected.as_ref(), Some(&key));
        assert!(picker.failed.is_some(), "why it wasn't made stays");
    });
}

#[gpui::test]
fn a_picked_issue_gone_after_a_drop_is_said_once_and_enter_does_nothing(cx: &mut TestAppContext) {
    use crate::state::fake_daemon::cloning::{Clones, big_tasty};
    use crate::ui::create_from::testing::relist;
    use gpui_component::WindowExt as _;

    let fake = big_tasty(Clones {
        refused: 1,
        ..Clones::default()
    });
    let (window, picker, key, _runtime) = refused_on_a_listing_that_then_drops(&fake, cx);
    let app = picker.read_with(window, |picker, _| picker.app.clone());
    let mut kept = issues_taken_by(project_id(1));
    kept.retain(|issue| issue.key != key);

    relist(&app, kept.clone(), window);
    relist(&app, kept, window);
    let big_tasty_env = crate::state::fake_daemon::cloning::big_tasty_env();
    window.update(|_, cx| {
        picker.update(cx, |picker, cx| picker.choose_machine(big_tasty_env, cx));
    });
    window.update(|_, cx| app.update(cx, |_, cx| cx.notify()));
    window.run_until_parked();
    window.simulate_keystrokes("enter");
    window.run_until_parked();

    picker.read_with(window, |picker, _| {
        assert_eq!(picker.selected.as_ref(), Some(&key));
        assert_eq!(picker.failed, None);
        assert!(picker.making.is_none());
    });
    assert_eq!(
        window.update(|window, cx| window.notifications(cx).len()),
        1
    );
    assert_eq!(fake.requests("clone_project").len(), 1);
}

#[gpui::test]
fn the_picked_issue_outlives_a_drop_of_the_only_listing(cx: &mut TestAppContext) {
    use crate::state::fake_daemon::cloning::{Clones, big_tasty};
    use crate::ui::create_from::testing::reconnect_studio;

    let fake = big_tasty(Clones::default());
    let (window, app, picker, key, _runtime) =
        second_issue_picked(&fake, listed_on_studio(), project_id(101), cx);

    drop_studio(&app, window);
    reconnect_studio(&app, issues_taken_by(project_id(101)), window);

    picker.read_with(window, |picker, cx| {
        assert_eq!(picker.selected.as_ref(), Some(&key));
        assert_eq!(picker.rows(cx).len(), 2);
    });
}

#[gpui::test]
fn an_issue_reassigned_away_from_me_is_said_once_and_enter_does_nothing(cx: &mut TestAppContext) {
    use crate::model::trackers::AssigneeFilter;
    use crate::state::fake_daemon::cloning::{Clones, big_tasty, held_clone};
    use crate::ui::create_from::testing::relist;
    use ensemblr_core::integrations::Person;
    use gpui_component::WindowExt as _;

    let (release, clones) = held_clone();
    let fake = big_tasty(Clones {
        refused: 1,
        ..clones
    });
    let mine = |id: &str| {
        Some(Person {
            id: id.to_owned(),
            name: id.to_owned(),
        })
    };
    let mut issues = issues_taken_by(project_id(1));
    for issue in &mut issues {
        issue.assignee = mine("me");
        issue.viewer = Some("me".to_owned());
    }
    let state = crate::state::app::AppState::two_environments().with_backlog_in(
        ensemblr_core::EnvironmentId::from_uuid(uuid::Uuid::from_u128(1)),
        issues.clone(),
    );
    let (window, app, picker, _, _runtime) = second_issue_picked(&fake, state, project_id(1), cx);
    let key = window.update(|_, cx| {
        picker.update(cx, |picker, cx| {
            picker.assignee = AssigneeFilter::Me;
            picker.keep_selection(cx);
            picker.selected.clone()
        })
    });
    create_on_big_tasty(&picker, window);
    crate::state::fake_daemon::wait_until(window, |_| !fake.requests("clone_project").is_empty());

    for issue in &mut issues {
        if Some(&issue.key) == key.as_ref() {
            issue.assignee = mine("someone else");
        }
    }
    relist(&app, issues, window);
    release.send(()).expect("the clone waits");
    wait_for_refusal(&picker, window);
    window.simulate_keystrokes("enter");
    window.run_until_parked();

    picker.read_with(window, |picker, _| {
        assert_eq!(picker.selected, key);
        assert_eq!(picker.failed, None);
        assert!(picker.making.is_none());
    });
    assert_eq!(
        window.update(|window, cx| window.notifications(cx).len()),
        1
    );
    assert_eq!(fake.requests("clone_project").len(), 1);
}

#[gpui::test]
fn a_new_first_issue_leaves_the_picked_issue(cx: &mut TestAppContext) {
    use crate::state::fake_daemon::cloning::{Clones, big_tasty};
    use crate::ui::create_from::testing::{linear_issue, relist};

    let fake = big_tasty(Clones::default());
    let state = crate::state::app::AppState::two_environments().with_backlog_in(
        ensemblr_core::EnvironmentId::from_uuid(uuid::Uuid::from_u128(1)),
        issues_taken_by(project_id(1)),
    );
    let (window, app, picker, key, _runtime) = second_issue_picked(&fake, state, project_id(1), cx);

    let mut first = linear_issue(39, ("org-acme", "Acme"), None, (project_id(1), 7));
    first.priority = 1;
    relist(
        &app,
        [vec![first], issues_taken_by(project_id(1))].concat(),
        window,
    );

    picker.read_with(window, |picker, cx| {
        assert_eq!(picker.selected.as_ref(), Some(&key));
        assert_eq!(picker.rows(cx).len(), 3);
    });
}
