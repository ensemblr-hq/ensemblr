//! The Issues view's account filter and the controls an account's
//! capabilities hide, drawn in a test window.

use ensemblr_client::integrations::TrackerAccountState;
use ensemblr_core::integrations::{IssueAccountId, IssueCapabilities};
use gpui::{AppContext as _, Entity, TestAppContext, VisualTestContext};

use super::IssuesView;
use crate::model::View;
use crate::model::issues::IssuesModel;
use crate::state::app::AppState;
use crate::state::layout::Layout;
use crate::ui::snapshots::issues_view::fixture;

/// The first account's segment of the account filter.
const FIRST_SEGMENT: &str = "segment-issues-account-filter-1";

/// The second account's segment of the account filter.
const SECOND_SEGMENT: &str = "segment-issues-account-filter-2";

/// The scene's two accounts, both connected, the list closed so it shows
/// at any window size, and `editing` as asked.
///
/// `edit` changes the capabilities of the account at its index: 0 is the
/// first, whose issue the detail holds, 1 the second.
fn model(
    detail: bool,
    editing: bool,
    edit: impl Fn(usize, &mut IssueCapabilities),
) -> (IssuesModel, IssueAccountId, IssueAccountId) {
    let mut model = fixture(editing);
    if let Some(info) = model.info.as_mut() {
        for (index, account) in info.linear.iter_mut().enumerate() {
            account.state = TrackerAccountState::Connected;
            edit(index, &mut account.capabilities);
        }
    }
    model.narrowed.clear();
    if !detail {
        model.detail = None;
        model.open = None;
    }
    let ids = model
        .info
        .as_ref()
        .map(|info| (info.linear[0].id, info.linear[1].id))
        .expect("the fixture holds two accounts");
    (model, ids.0.into(), ids.1.into())
}

/// Opens an Issues view over `model` in a test window.
///
/// Returns the app, the layout it keeps its filters in, and the window.
fn open(
    cx: &mut TestAppContext,
    model: IssuesModel,
    layout: Option<Entity<Layout>>,
) -> (Entity<AppState>, Entity<Layout>, &mut VisualTestContext) {
    cx.update(ensemblr_ui::theme::init);
    let app = cx.new(|_| AppState::offline());
    app.update(cx, |app, cx| {
        app.set_issues_fixture(model, cx);
        app.show(View::Issues, cx);
    });
    let layout = layout.unwrap_or_else(|| cx.new(|_| Layout::in_memory()));
    let held = layout.clone();
    let held_app = app.clone();
    let (_view, cx) = cx.add_window_view(|_, cx| IssuesView::new(held_app, held, cx));
    cx.run_until_parked();
    (app, layout, cx)
}

/// Draws a frame, then says whether `selector` is on screen.
fn shows(cx: &mut VisualTestContext, selector: &'static str) -> bool {
    cx.update(|window, cx| {
        let _drawn = window.draw(cx);
    });
    cx.debug_bounds(selector).is_some()
}

/// Clicks the element `selector` names, after a frame has drawn it.
fn click(cx: &mut VisualTestContext, selector: &'static str) {
    assert!(shows(cx, selector), "{selector} is not on screen");
    let at = cx
        .debug_bounds(selector)
        .map(|bounds| bounds.center())
        .expect("the element is on screen");
    cx.simulate_click(at, gpui::Modifiers::none());
    cx.run_until_parked();
}

/// The identifiers of the rows the list shows.
fn listed(app: &Entity<AppState>, cx: &mut VisualTestContext) -> Vec<String> {
    app.read_with(cx, |app, _| {
        app.issues()
            .shown()
            .iter()
            .map(|row| row.identifier.clone())
            .collect()
    })
}

#[gpui::test]
fn the_account_filter_is_hidden_with_one_account(cx: &mut TestAppContext) {
    let (mut one, _, _) = model(false, false, |_, _| {});
    if let Some(info) = one.info.as_mut() {
        info.linear.truncate(1);
    }
    let (_app, _layout, cx) = open(cx, one, None);
    assert!(!shows(cx, FIRST_SEGMENT));
    assert!(!shows(cx, SECOND_SEGMENT));
    assert!(!shows(cx, "issues-filter-0"), "its slot draws nothing");
}

#[gpui::test]
fn the_account_filter_shows_with_two_accounts(cx: &mut TestAppContext) {
    let (two, _, _) = model(false, false, |_, _| {});
    let (_app, _layout, cx) = open(cx, two, None);
    assert!(shows(cx, "issues-filter-0"));
    assert!(shows(cx, FIRST_SEGMENT));
    assert!(shows(cx, SECOND_SEGMENT));
}

#[gpui::test]
fn picking_an_account_narrows_the_list_to_its_rows(cx: &mut TestAppContext) {
    let (two, first, second) = model(false, false, |_, _| {});
    let (app, _layout, cx) = open(cx, two, None);
    let every = listed(&app, cx);
    assert!(every.len() > 8, "every account's issues by default");

    click(cx, SECOND_SEGMENT);
    let narrowed = listed(&app, cx);
    assert!(!narrowed.is_empty() && narrowed.len() < every.len());
    app.read_with(cx, |app, _| {
        assert_eq!(app.issues().filter.account, Some(second));
        assert!(
            app.issues()
                .shown()
                .iter()
                .all(|row| row.account == Some(second))
        );
    });

    click(cx, "segment-issues-account-filter-0");
    assert_eq!(listed(&app, cx), every, "All brings every account back");
    app.read_with(cx, |app, _| {
        assert_ne!(app.issues().filter.account, Some(first));
    });
}

#[gpui::test]
fn the_chosen_account_is_kept_when_the_view_is_left_and_made_again(cx: &mut TestAppContext) {
    let (two, _, second) = model(false, false, |_, _| {});
    let (app, layout, window) = open(cx, two.clone(), None);
    click(window, SECOND_SEGMENT);
    let narrowed = listed(&app, window);
    layout.read_with(window, |layout, _| {
        assert_eq!(layout.saved().issues.filter.account, Some(second));
    });

    app.update(window, |app, cx| app.show(View::Board, cx));
    app.update(window, |app, cx| app.show(View::Issues, cx));
    assert_eq!(listed(&app, window), narrowed, "leaving the view keeps it");

    let (again, _, window) = open(cx, two, Some(layout));
    again.read_with(window, |app, _| {
        assert_eq!(app.issues().filter.account, Some(second));
    });
    assert_eq!(listed(&again, window), narrowed, "a new view restores it");
}

/// One account lacks `off`; the toolbar control `selector` names is hidden for it
/// and shown for the other, and for every account while one offers it.
fn toolbar_control_follows(
    cx: &mut TestAppContext,
    off: fn(&mut IssueCapabilities),
    selector: &'static str,
) {
    let build = || {
        model(false, false, |index, capabilities| {
            if index == 1 {
                off(capabilities);
            }
        })
    };
    let (narrowed, _, second) = build();
    let (app, _layout, window) = open(cx, narrowed, None);
    app.update(window, |app, cx| app.set_issues_account(Some(second), cx));
    assert!(
        !shows(window, selector),
        "hidden for the account without it"
    );

    let (every, _, _) = build();
    let (_app, _layout, window) = open(cx, every, None);
    assert!(shows(window, selector), "shown while any account offers it");

    let (first_only, first, _) = build();
    let (app, _layout, window) = open(cx, first_only, None);
    app.update(window, |app, cx| app.set_issues_account(Some(first), cx));
    assert!(shows(window, selector), "shown for the account with it");
}

#[gpui::test]
fn the_team_filter_follows_container_filter(cx: &mut TestAppContext) {
    toolbar_control_follows(cx, |c| c.container_filter = false, "issues-filter-1");
}

#[gpui::test]
fn the_assignee_filter_follows_assignee_filter(cx: &mut TestAppContext) {
    toolbar_control_follows(cx, |c| c.assignee_filter = false, "issues-filter-4");
}

#[gpui::test]
fn the_search_box_follows_search(cx: &mut TestAppContext) {
    toolbar_control_follows(cx, |c| c.search = false, "issues-search");
}

/// The first account lacks `off`, and its issue is open in the editor:
/// the control `selector` names is hidden, the others stay.
fn editor_control_follows(
    cx: &mut TestAppContext,
    off: fn(&mut IssueCapabilities),
    selector: &'static str,
) {
    let (lacking, _, _) = model(true, true, |index, capabilities| {
        if index == 0 {
            off(capabilities);
        }
    });
    let (_app, _layout, window) = open(cx, lacking, None);
    assert!(
        !shows(window, selector),
        "hidden for the account without it"
    );
    let others = [
        "issues-edit-state",
        "issues-edit-assignee",
        "issues-edit-priority",
    ];
    assert!(
        others
            .into_iter()
            .filter(|other| *other != selector)
            .all(|other| shows(window, other)),
        "the controls it still has stay"
    );

    let (complete, _, _) = model(true, true, |_, _| {});
    let (_app, _layout, window) = open(cx, complete, None);
    assert!(shows(window, selector), "shown for an account with it");
}

#[gpui::test]
fn the_state_picker_follows_update_state(cx: &mut TestAppContext) {
    editor_control_follows(cx, |c| c.update_state = false, "issues-edit-state");
}

#[gpui::test]
fn the_assignee_picker_follows_update_assignee(cx: &mut TestAppContext) {
    editor_control_follows(cx, |c| c.update_assignee = false, "issues-edit-assignee");
}

#[gpui::test]
fn the_priority_picker_follows_update_priority(cx: &mut TestAppContext) {
    editor_control_follows(cx, |c| c.update_priority = false, "issues-edit-priority");
}

#[gpui::test]
fn the_comments_follow_comments(cx: &mut TestAppContext) {
    let (lacking, _, _) = model(true, false, |index, capabilities| {
        if index == 0 {
            capabilities.comments = false;
        }
    });
    let (_app, _layout, window) = open(cx, lacking, None);
    assert!(!shows(window, "issues-comments"));
    let (complete, _, _) = model(true, false, |_, _| {});
    let (_app, _layout, window) = open(cx, complete, None);
    assert!(shows(window, "issues-comments"));
}

#[gpui::test]
fn the_properties_row_goes_when_no_picker_is_left(cx: &mut TestAppContext) {
    let (lacking, _, _) = model(true, true, |index, capabilities| {
        if index == 0 {
            capabilities.update_state = false;
            capabilities.update_assignee = false;
            capabilities.update_priority = false;
        }
    });
    let (_app, _layout, window) = open(cx, lacking, None);
    assert!(!shows(window, "linear-properties"));
}

/// Narrowing to Kaneo retains its issue and hides unsupported controls.
#[gpui::test]
fn kaneo_account_narrows_the_issue_list(cx: &mut TestAppContext) {
    let model = crate::ui::snapshots::issues_view::kaneo_fixture(false);
    let (app, _layout, cx) = open(cx, model, None);
    click(cx, SECOND_SEGMENT);
    assert_eq!(listed(&app, cx), vec!["APP-30"]);
    assert!(!app.read_with(cx, |app, _| {
        app.issues().offers_in_view(|caps| caps.label_filter)
    }));
}
