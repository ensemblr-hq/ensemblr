//! The Issues view's New Workspace picker: what it lists, on which Machine,
//! and what creating from it asks for.

use ensemblr_client::integrations::TrackersEvent;
use ensemblr_core::integrations::{LinearAccountId, TrackerIssue};
use gpui::{Entity, Focusable as _, TestAppContext, VisualTestContext};
use serde_json::json;

use super::IssuePicker;
use crate::model::workspaces::testing::{project, project_id};
use crate::state::fake_daemon::{FakeDaemon, done, subscribed};

/// A daemon with Project 1 that refuses every Workspace it is asked for.
fn refusing_daemon() -> FakeDaemon {
    FakeDaemon::start(|request| match request["type"].as_str() {
        Some("subscribe_workspaces") => subscribed(&json!([project(1, "concierge")]), &json!([])),
        Some("create_workspace") => json!({"err": {"code": "unsupported"}}),
        _ if request["integrations"] == "overview" => {
            crate::state::fake_daemon::overview(&[(42, "org-acme")], &[])
        }
        _ => done(),
    })
}

/// Opens the picker on the long Backlog, each issue read through
/// `account`, with nothing preselected. Returns the picker, the window
/// after two frames, and the client's runtime.
fn opened<'a>(
    fake: &FakeDaemon,
    account: LinearAccountId,
    cx: &'a mut TestAppContext,
) -> (
    Entity<IssuePicker>,
    &'a mut VisualTestContext,
    tokio::runtime::Runtime,
) {
    let (app, runtime, window) = super::super::connected(fake, cx);
    let picker = window.update(|window, cx| {
        let issues = crate::ui::create_from::testing::long_backlog()
            .into_iter()
            .map(|issue| TrackerIssue {
                account: Some(account.into()),
                ..issue
            })
            .collect();
        app.update(cx, |app, cx| {
            crate::state::trackers::receive(
                &mut app.trackers.backlog,
                TrackersEvent::Resubscribed {
                    issues,
                    freshness: Vec::new(),
                },
            );
            cx.notify();
        });
        super::show(&app, None, window, cx)
    });
    window.run_until_parked();
    window.update(|window, cx| window.draw(cx).clear(cx));
    window.update(|window, cx| window.draw(cx).clear(cx));
    (picker, window, runtime)
}

/// Checks that the picker opens with the search field focused and the
/// first visible row selected.
#[gpui::test]
fn the_picker_opens_with_the_search_focused_and_the_first_row_selected(cx: &mut TestAppContext) {
    let account = LinearAccountId::from_uuid(uuid::Uuid::from_u128(42));
    let fake = refusing_daemon();
    let (picker, window, _runtime) = opened(&fake, account, cx);
    window.update(|window, cx| {
        let picker = picker.read(cx);
        assert!(picker.search.read(cx).focus_handle(cx).is_focused(window));
        let rows = picker.rows(cx);
        assert!(rows.len() > 1);
        assert_eq!(picker.selected.as_ref(), rows.first().map(|row| &row.key));
    });
}

/// Checks that typing an issue's ID moves the selection to its row, and
/// Enter in the search creates from it.
#[gpui::test]
fn typing_an_id_selects_its_row_and_enter_creates_from_it(cx: &mut TestAppContext) {
    let account = LinearAccountId::from_uuid(uuid::Uuid::from_u128(42));
    let fake = refusing_daemon();
    let (picker, window, _runtime) = opened(&fake, account, cx);
    window.simulate_input("AA-205");
    window.run_until_parked();
    window.update(|_, cx| {
        let picker = picker.read(cx);
        let rows = picker.rows(cx);
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].identifier, "AA-205");
        assert_eq!(picker.selected.as_ref(), Some(&rows[0].key));
    });

    window.simulate_keystrokes("enter");
    crate::ui::chat::view::tests::settle(window, |_| !fake.requests("create_workspace").is_empty());
    let asked = fake.requests("create_workspace");
    assert_eq!(asked.len(), 1);
    assert_eq!(asked[0]["project"], json!(project_id(1)));
    assert_eq!(
        asked[0]["source"],
        json!({"kind": "linear_issue", "account": account, "issue": "issue-205"})
    );
}

/// Checks that a row's tag names the organization only while several
/// are in play.
#[test]
fn a_rows_tag_names_the_organization_only_with_several_connected() {
    let issue = crate::ui::create_from::testing::long_backlog().remove(1);
    let tag = |multiple| crate::ui::create_from::issue_tag(&issue, multiple);
    assert_eq!(tag(true).as_deref(), Some("Acme · Helix"));
    assert_eq!(tag(false).as_deref(), Some("Helix"));
}

/// Picking the other Machine lists the Backlog of its clone, and picking
/// the shown repository again keeps that Machine.
#[gpui::test]
fn a_picker_lists_the_backlog_of_the_machine_picked(cx: &mut TestAppContext) {
    use gpui::AppContext as _;

    use crate::state::app::AppState;
    use crate::ui::create_from::testing::long_backlog;

    cx.update(|cx| {
        gpui_component::init(cx);
        ensemblr_ui::theme::init(cx);
    });
    let studio = ensemblr_core::EnvironmentId::from_uuid(uuid::Uuid::from_u128(2));
    let app = cx.new(|_| {
        let app = AppState::two_environments();
        let own = ensemblr_core::EnvironmentId::from_uuid(uuid::Uuid::from_u128(1));
        app.with_backlog_in(own, long_backlog())
            .with_backlog_in(studio, Vec::new())
    });
    let (picker, cx) =
        cx.add_window_view(|window, cx| IssuePicker::new(app.clone(), None, window, cx));
    cx.update(|window, cx| window.draw(cx).clear(cx));
    assert!(cx.debug_bounds("issue-machine").is_some());
    cx.update(|_, cx| {
        picker.update(cx, |picker, cx| {
            assert_ne!(picker.rows(cx), Vec::new());
            picker.retarget(project_id(101), cx);
            picker.choose_repository(project_id(1), cx);
            assert_eq!(picker.project, Some(project_id(101)));
            assert_eq!(picker.rows(cx), Vec::new());
            picker.choose_repository(project_id(102), cx);
        });
    });
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
    assert!(
        cx.debug_bounds("issue-machine").is_some(),
        "a repository one Machine holds can still be made on another"
    );
}

/// "Me" in another Machine's Backlog is that Machine's viewer, whether or
/// not this Machine holds the account.
#[gpui::test]
fn me_on_another_machine_is_that_machines_viewer(cx: &mut TestAppContext) {
    use gpui::AppContext as _;

    use crate::model::trackers::AssigneeFilter;
    use crate::state::app::AppState;
    use crate::ui::create_from::testing::long_backlog;

    cx.update(|cx| {
        gpui_component::init(cx);
        ensemblr_ui::theme::init(cx);
    });
    let studio = ensemblr_core::EnvironmentId::from_uuid(uuid::Uuid::from_u128(2));
    let theirs: Vec<TrackerIssue> = long_backlog()
        .into_iter()
        .take(2)
        .enumerate()
        .map(|(n, issue)| TrackerIssue {
            assignee: (n == 0).then(|| ensemblr_core::integrations::Person {
                id: "user-studio".to_owned(),
                name: "Ada".to_owned(),
            }),
            viewer: Some("user-studio".to_owned()),
            takers: vec![project_id(101)],
            ..issue
        })
        .collect();
    let app = cx.new(|_| AppState::two_environments().with_backlog_in(studio, theirs));
    let (picker, cx) =
        cx.add_window_view(|window, cx| IssuePicker::new(app.clone(), None, window, cx));
    cx.update(|_, cx| {
        picker.update(cx, |picker, cx| {
            picker.retarget(project_id(101), cx);
            picker.assignee = AssigneeFilter::Me;
            assert_eq!(picker.rows(cx).len(), 1);
        });
    });
}

/// A picker opened on 101 while Project 1's computer is away keeps its
/// name and its check once that computer connects.
#[gpui::test]
fn a_picker_keeps_its_repository_when_an_earlier_clone_connects(cx: &mut TestAppContext) {
    use ensemblr_client::WorkspacesEvent;
    use gpui::AppContext as _;

    use crate::state::app::{AppState, Feed};

    cx.update(|cx| {
        gpui_component::init(cx);
        ensemblr_ui::theme::init(cx);
    });
    let app = cx.new(|_| AppState::two_environments());
    app.update(cx, |app, _| {
        app.fold(Feed::Event(WorkspacesEvent::Disconnected));
    });
    let (picker, cx) =
        cx.add_window_view(|window, cx| IssuePicker::new(app.clone(), None, window, cx));
    assert_eq!(
        picker.read_with(cx, |picker, _| picker.project),
        Some(project_id(101))
    );

    let mut mine = project(1, "r");
    mine.origin = Some("github.com/o/r".to_owned());
    app.update(cx, |app, _| {
        app.fold(Feed::Event(WorkspacesEvent::Resubscribed {
            projects: vec![mine],
            workspaces: Vec::new(),
            sessions: Vec::new(),
            harnesses: Vec::new(),
        }));
    });

    picker.read_with(cx, |picker, cx| {
        let app = picker.app.read(cx);
        let rows = super::super::repositories(app, None);
        let chosen = picker.chosen(&rows, app).map(|(id, _)| *id);
        assert_eq!(
            chosen,
            Some(project_id(1)),
            "the row of the shown repository"
        );
    });
}

/// Studio dropping out keeps its repository's name and the Machine
/// picker on the button row.
#[gpui::test]
fn a_picker_whose_machine_drops_out_keeps_its_repository_name(cx: &mut TestAppContext) {
    use ensemblr_client::WorkspacesEvent;
    use gpui::AppContext as _;

    use crate::state::app::{AppState, Feed};
    use crate::state::environments::Slot;

    cx.update(|cx| {
        gpui_component::init(cx);
        ensemblr_ui::theme::init(cx);
    });
    let app = cx.new(|_| AppState::two_environments());
    let (picker, cx) =
        cx.add_window_view(|window, cx| IssuePicker::new(app.clone(), None, window, cx));
    cx.update(|_, cx| picker.update(cx, |picker, cx| picker.retarget(project_id(101), cx)));
    cx.update(|_, cx| {
        app.update(cx, |app, cx| {
            app.receive_from(
                Slot::Other(0),
                Feed::Event(WorkspacesEvent::Disconnected),
                cx,
            );
        });
    });
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
    picker.read_with(cx, |picker, cx| {
        let app = picker.app.read(cx);
        let rows = super::super::repositories(app, None);
        let chosen = picker.chosen(&rows, app);
        assert_eq!(chosen, None);
        assert_eq!(picker.project_label(chosen, app), "r");
    });
    assert!(cx.debug_bounds("issue-machine").is_some());
}

/// A list with no rows shows no count, which would claim zero issues
/// before the Backlog is read.
#[gpui::test]
fn the_picker_counts_only_rows_it_lists(cx: &mut TestAppContext) {
    use gpui::AppContext as _;

    use crate::state::app::AppState;
    use crate::ui::create_from::testing::long_backlog;

    cx.update(|cx| {
        gpui_component::init(cx);
        ensemblr_ui::theme::init(cx);
    });
    let own = ensemblr_core::EnvironmentId::from_uuid(uuid::Uuid::from_u128(1));
    for (issues, counted) in [(Vec::new(), false), (long_backlog(), true)] {
        let app = cx.new(|_| AppState::two_environments().with_backlog_in(own, issues));
        let (_, window) =
            cx.add_window_view(|window, cx| IssuePicker::new(app.clone(), None, window, cx));
        window.update(|window, cx| window.draw(cx).clear(cx));
        assert_eq!(window.debug_bounds("issue-count").is_some(), counted);
    }
}

/// A picker on Studio's clone lists Studio's Backlog, not this
/// Machine's, which names this Machine's clones alone.
#[gpui::test]
fn a_picker_on_another_machines_clone_lists_that_machines_issues(cx: &mut TestAppContext) {
    use ensemblr_client::WorkspacesEvent;
    use gpui::AppContext as _;

    use crate::state::app::{AppState, Feed};
    use crate::ui::create_from::testing::{long_backlog, mixed_backlog};

    cx.update(|cx| {
        gpui_component::init(cx);
        ensemblr_ui::theme::init(cx);
    });
    let studio = ensemblr_core::EnvironmentId::from_uuid(uuid::Uuid::from_u128(2));
    let mine = ensemblr_core::EnvironmentId::from_uuid(uuid::Uuid::from_u128(1));
    let app = cx.new(|_| {
        AppState::two_environments()
            .with_backlog_in(mine, long_backlog())
            .with_backlog_in(studio, mixed_backlog(project_id(101), (7, 8)))
    });
    app.update(cx, |app, _| {
        app.fold(Feed::Event(WorkspacesEvent::Disconnected));
    });
    let (picker, cx) =
        cx.add_window_view(|window, cx| IssuePicker::new(app.clone(), None, window, cx));
    picker.read_with(cx, |picker, cx| {
        assert_eq!(picker.project, Some(project_id(101)));
        assert_eq!(picker.rows(cx).len(), 8);
    });
}

/// A picker whose first subscribe was refused asks again when it is
/// opened again.
#[gpui::test]
fn a_picker_opened_again_retries_a_backlog_that_failed(cx: &mut TestAppContext) {
    use std::sync::atomic::{AtomicBool, Ordering};

    use ensemblr_client::{Client, WorkspacesEvent};
    use gpui::AppContext as _;

    use crate::state::app::{AppState, Feed};
    use crate::ui::create_from::testing::mixed_backlog;

    FakeDaemon::allow(cx);
    cx.update(|cx| {
        gpui_component::init(cx);
        ensemblr_ui::theme::init(cx);
    });
    let issues = serde_json::to_value(mixed_backlog(project_id(101), (7, 8))).unwrap();
    let refused = AtomicBool::new(false);
    let fake = FakeDaemon::start(move |request| match request["integrations"].as_str() {
        Some("subscribe_trackers") if !refused.swap(true, Ordering::Relaxed) => {
            json!({"err": {"code": "unsupported"}})
        }
        Some("subscribe_trackers") => {
            json!({"ok": {"type": "integrations", "integrations": "trackers", "issues": issues, "freshness": []}})
        }
        _ => done(),
    });
    let runtime = crate::runtime::start().expect("the runtime starts");
    let io = crate::runtime::Io::new(runtime.handle().clone());
    let client = runtime
        .block_on(Client::connect(fake.socket(), "picker tests"))
        .expect("the fake answers");
    let studio = ensemblr_core::EnvironmentId::from_uuid(uuid::Uuid::from_u128(2));
    let app = cx.new(|_| {
        AppState::two_environments()
            .with_io(&io)
            .with_environment_client(studio, client)
    });
    app.update(cx, |app, _| {
        app.fold(Feed::Event(WorkspacesEvent::Disconnected));
    });
    let open = |cx: &mut TestAppContext| {
        cx.add_window(|window, cx| IssuePicker::new(app.clone(), None, window, cx))
    };
    let _first = open(cx);
    crate::state::fake_daemon::wait_until(cx, |cx| {
        app.read_with(cx, |app, _| {
            app.backlog_for(project_id(101))
                .is_some_and(|backlog| backlog.failed)
        })
    });
    let _second = open(cx);
    crate::state::fake_daemon::wait_until(cx, |cx| {
        app.read_with(cx, |app, _| {
            app.backlog_issues_for(project_id(101)).len() == 8
        })
    });
}

/// A Person of the repository picked before doesn't keep filtering the
/// rows of a Machine whose Backlog doesn't hold them.
#[gpui::test]
fn a_person_missing_from_the_destinations_backlog_falls_back_to_anyone(cx: &mut TestAppContext) {
    use gpui::AppContext as _;

    use crate::model::trackers::AssigneeFilter;
    use crate::state::app::AppState;
    use crate::ui::create_from::testing::{long_backlog, mixed_backlog};

    cx.update(|cx| {
        gpui_component::init(cx);
        ensemblr_ui::theme::init(cx);
    });
    let studio = ensemblr_core::EnvironmentId::from_uuid(uuid::Uuid::from_u128(2));
    let mine = ensemblr_core::EnvironmentId::from_uuid(uuid::Uuid::from_u128(1));
    let app = cx.new(|_| {
        AppState::two_environments()
            .with_backlog_in(mine, long_backlog())
            .with_backlog_in(studio, mixed_backlog(project_id(101), (7, 8)))
    });
    let (picker, cx) =
        cx.add_window_view(|window, cx| IssuePicker::new(app.clone(), None, window, cx));
    picker.update(cx, |picker, cx| {
        picker.assignee = AssigneeFilter::Person("nobody-on-studio".to_owned());
        picker.project = Some(project_id(101));
        picker.keep_selection(cx);
        assert_eq!(picker.assignee, AssigneeFilter::Anyone);
        assert_eq!(picker.rows(cx).len(), 8);
    });
}

/// The picker stays open while the repository is cloned to the Machine
/// picked, and makes the Workspace there from the clone's own Project.
#[gpui::test]
fn the_issue_picker_stays_open_while_it_clones(cx: &mut TestAppContext) {
    use crate::model::environment::ProjectAt;
    use crate::state::app::Ask;
    use crate::state::fake_daemon::cloning::{
        big_tasty, big_tasty_env, held_clone, with_big_tasty,
    };
    use crate::state::fake_daemon::wait_until;
    use crate::ui::create_from::testing::linear_issue;
    use gpui_component::WindowExt;

    cx.update(|cx| {
        gpui_component::init(cx);
        ensemblr_ui::theme::init(cx);
        cx.set_reduce_motion(true);
    });
    let (release, clones) = held_clone();
    let fake = big_tasty(clones);
    let own = ensemblr_core::EnvironmentId::from_uuid(uuid::Uuid::from_u128(1));
    let issue = linear_issue(40, ("org-acme", "Acme"), None, (project_id(1), 7));
    let state = crate::state::app::AppState::two_environments().with_backlog_in(own, vec![issue]);
    let (state, _runtime) = with_big_tasty(state, &fake, cx);
    let (_, window) = cx.add_window_view(|window, cx| {
        let body = gpui::AppContext::new(cx, |_| gpui::Empty);
        gpui::base::Root::new(body, window, cx)
    });
    let remembered = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let heard = std::rc::Rc::clone(&remembered);
    let picker = window.update(|window, cx| {
        let app = gpui::AppContext::new(cx, |_| state);
        cx.subscribe(&app, move |_, ask: &Ask, _| {
            if let Ask::LastEnvironment(at) = ask {
                heard.borrow_mut().push(*at);
            }
        })
        .detach();
        let picker = super::show(&app, None, window, cx);
        picker.update(cx, |picker, cx| {
            picker.choose_machine(big_tasty_env(), cx);
            picker.create(window, cx);
        });
        picker
    });
    wait_until(window, |_| !fake.requests("clone_project").is_empty());
    window.update(|window, cx| window.draw(cx).clear(cx));
    assert!(window.update(WindowExt::has_active_dialog));
    assert!(window.debug_bounds("issue-cloning").is_some());
    picker.read_with(window, |picker, _| assert!(picker.making.is_some()));

    release.send(()).expect("the clone waits");
    wait_until(window, |cx| {
        cx.run_until_parked();
        !remembered.borrow().is_empty()
    });
    let asked = fake.requests("create_workspace");
    assert_eq!(asked.len(), 1);
    assert_eq!(asked[0]["project"], json!(project_id(301)));
    assert_eq!(
        asked[0]["source"],
        json!({"kind": "linear_issue",
            "account": "00000000-0000-0000-0000-000000000009",
            "issue": "org-acme-issue-40"})
    );
    assert_eq!(
        *remembered.borrow(),
        [ProjectAt::new(big_tasty_env(), project_id(301))]
    );
    crate::state::fake_daemon::wait_closed(window);
}

/// The picker over two issues of this Machine, asked to make one on
/// `BigTasty` through `fake`, whose clone answers as it says.
fn creating_on_big_tasty<'a>(
    fake: &FakeDaemon,
    cx: &'a mut TestAppContext,
) -> (
    &'a mut VisualTestContext,
    Entity<IssuePicker>,
    tokio::runtime::Runtime,
) {
    use crate::state::app::AppState;
    use crate::state::fake_daemon::cloning::{big_tasty_env, with_big_tasty};
    use crate::ui::create_from::testing::linear_issue;

    cx.update(|cx| {
        gpui_component::init(cx);
        ensemblr_ui::theme::init(cx);
        cx.set_reduce_motion(true);
    });
    let own = ensemblr_core::EnvironmentId::from_uuid(uuid::Uuid::from_u128(1));
    let issues = [40, 41]
        .map(|number| linear_issue(number, ("org-acme", "Acme"), None, (project_id(1), 7)))
        .to_vec();
    let state = AppState::two_environments().with_backlog_in(own, issues);
    let (state, runtime) = with_big_tasty(state, fake, cx);
    let (_, window) = cx.add_window_view(|window, cx| {
        let body = gpui::AppContext::new(cx, |_| gpui::Empty);
        gpui::base::Root::new(body, window, cx)
    });
    let picker = window.update(|window, cx| {
        let app = gpui::AppContext::new(cx, |_| state);
        let picker = super::show(&app, None, window, cx);
        picker.update(cx, |picker, cx| {
            picker.choose_machine(big_tasty_env(), cx);
        });
        picker
    });
    window.run_until_parked();
    window.update(|window, cx| {
        picker.update(cx, |picker, cx| picker.create(window, cx));
    });
    (window, picker, runtime)
}

/// Draws the window's next frame.
fn draw(window: &mut VisualTestContext) {
    window.run_until_parked();
    window.update(|window, cx| window.draw(cx).clear(cx));
}

/// Cancel during the clone never creates, while the dialog is still fading.
#[gpui::test]
fn cancelling_the_issue_picker_during_the_clone_never_creates(cx: &mut TestAppContext) {
    use crate::state::fake_daemon::cloning::{big_tasty, held_clone};
    use crate::state::fake_daemon::wait_until;

    let (release, clones) = held_clone();
    let fake = big_tasty(clones);
    let (window, picker, _runtime) = creating_on_big_tasty(&fake, cx);
    wait_until(window, |_| !fake.requests("clone_project").is_empty());
    window.update(|_, cx| cx.set_reduce_motion(false));
    draw(window);
    let cancel = window.debug_bounds("issue-cancel").expect("Cancel");

    window.simulate_click(cancel.center(), gpui::Modifiers::none());
    drop(picker);
    release.send(()).expect("the clone waits");
    std::thread::sleep(std::time::Duration::from_millis(200));
    draw(window);

    assert_eq!(
        fake.requests("create_workspace"),
        Vec::<serde_json::Value>::new()
    );
}

/// While the Workspace is being made, the search and the selection hold.
#[gpui::test]
fn the_issue_picker_holds_still_while_it_creates(cx: &mut TestAppContext) {
    use crate::state::fake_daemon::cloning::{big_tasty, held_clone};

    let (release, clones) = held_clone();
    let fake = big_tasty(clones);
    let (window, picker, _runtime) = creating_on_big_tasty(&fake, cx);
    let shown = |window: &VisualTestContext| {
        picker.read_with(window, |picker, cx| {
            let rows: Vec<String> = picker.rows(cx).into_iter().map(|i| i.identifier).collect();
            (rows, format!("{:?}", picker.selected))
        })
    };
    let before = shown(window);

    window.simulate_input("AC-41");
    window.run_until_parked();

    assert_eq!(shown(window), before);
    drop(release);
}

/// A failure shows only beside the issue it belongs to.
#[gpui::test]
fn a_failed_create_shows_only_beside_its_own_issue(cx: &mut TestAppContext) {
    use crate::state::fake_daemon::cloning::{Clones, big_tasty};
    use crate::state::fake_daemon::wait_until;

    let fake = big_tasty(Clones {
        refused: 1,
        ..Clones::default()
    });
    let (window, picker, _runtime) = creating_on_big_tasty(&fake, cx);
    wait_until(window, |cx| {
        cx.run_until_parked();
        picker.read_with(cx, |picker, _| picker.making.is_none())
    });
    draw(window);
    assert!(window.debug_bounds("issue-failed").is_some());
    let mine = picker.read_with(window, |picker, _| picker.selected.clone());

    window.simulate_input("AC-40");
    draw(window);
    assert!(
        window.debug_bounds("issue-failed").is_none(),
        "another issue"
    );

    window.update(|_, cx| {
        picker.update(cx, |picker, cx| {
            picker.text.clear();
            picker.selected = mine;
            cx.notify();
        });
    });
    draw(window);
    assert!(window.debug_bounds("issue-failed").is_some());
}

/// A listing Machine that drops after another was picked leaves the list on a
/// connected copy, the destination as picked.
#[gpui::test]
fn a_picker_whose_listing_machine_drops_after_the_pick_lists_a_copy(cx: &mut TestAppContext) {
    use crate::state::app::{AppState, Feed};
    use crate::state::environments::Slot;
    use crate::state::fake_daemon::cloning::{Clones, big_tasty, big_tasty_env, with_big_tasty};
    use ensemblr_client::WorkspacesEvent;
    use gpui::AppContext as _;

    cx.update(|cx| {
        gpui_component::init(cx);
        ensemblr_ui::theme::init(cx);
    });
    let fake = big_tasty(Clones::default());
    let (state, _runtime) = with_big_tasty(AppState::two_environments(), &fake, cx);
    let app = cx.new(|_| state);
    let (picker, cx) =
        cx.add_window_view(|window, cx| IssuePicker::new(app.clone(), None, window, cx));
    cx.update(|_, cx| {
        picker.update(cx, |picker, cx| {
            picker.retarget(project_id(101), cx);
            picker.choose_machine(big_tasty_env(), cx);
        });
    });

    cx.update(|_, cx| {
        app.update(cx, |app, cx| {
            app.receive_from(
                Slot::Other(0),
                Feed::Event(WorkspacesEvent::Disconnected),
                cx,
            );
        });
    });
    cx.run_until_parked();

    picker.read_with(cx, |picker, _| {
        assert_eq!(picker.project, Some(project_id(1)));
        assert_eq!(picker.machine, Some(big_tasty_env()));
    });
}

/// A refused create whose issue left the list meanwhile says so once, in a
/// toast.
#[gpui::test]
fn a_failure_whose_issue_left_the_picker_is_said_in_a_toast(cx: &mut TestAppContext) {
    use crate::state::fake_daemon::cloning::{Clones, big_tasty, held_clone};
    use crate::state::fake_daemon::wait_until;
    use crate::ui::create_from::testing::{linear_issue, relist};
    use gpui_component::WindowExt as _;

    let (release, clones) = held_clone();
    let fake = big_tasty(Clones {
        refused: 1,
        ..clones
    });
    let (window, picker, _runtime) = creating_on_big_tasty(&fake, cx);
    wait_until(window, |_| !fake.requests("clone_project").is_empty());
    let app = picker.read_with(window, |picker, _| picker.app.clone());

    let asked = picker.read_with(window, |picker, _| picker.selected.clone());
    let left = [40, 41]
        .map(|number| linear_issue(number, ("org-acme", "Acme"), None, (project_id(1), 7)))
        .into_iter()
        .find(|issue| Some(&issue.key) != asked.as_ref())
        .expect("one of the two isn't selected");
    relist(&app, vec![left], window);
    release.send(()).expect("the clone waits");
    wait_until(window, |cx| {
        cx.run_until_parked();
        picker.read_with(cx, |picker, _| picker.making.is_none())
    });
    draw(window);

    picker.read_with(window, |picker, _| assert_eq!(picker.failed, None));
    assert_eq!(
        window.update(|window, cx| window.notifications(cx).len()),
        1
    );
}

/// The Person picked keeps their name while the Workspace is made, though
/// their issue left the Backlog.
#[gpui::test]
fn the_person_filter_keeps_its_name_while_a_workspace_is_made(cx: &mut TestAppContext) {
    use crate::model::trackers::AssigneeFilter;
    use crate::state::app::AppState;
    use crate::state::fake_daemon::cloning::{
        big_tasty, big_tasty_env, held_clone, with_big_tasty,
    };
    use crate::ui::create_from::testing::{linear_issue, relist};
    use ensemblr_core::integrations::Person;
    use gpui::AppContext as _;

    cx.update(|cx| {
        gpui_component::init(cx);
        ensemblr_ui::theme::init(cx);
    });
    let (release, clones) = held_clone();
    let fake = big_tasty(clones);
    let own = ensemblr_core::EnvironmentId::from_uuid(uuid::Uuid::from_u128(1));
    let mine = TrackerIssue {
        assignee: Some(Person {
            id: "ada".to_owned(),
            name: "Ada".to_owned(),
        }),
        ..linear_issue(40, ("org-acme", "Acme"), None, (project_id(1), 7))
    };
    let state = AppState::two_environments().with_backlog_in(own, vec![mine]);
    let (state, _runtime) = with_big_tasty(state, &fake, cx);
    let (_, cx) = cx.add_window_view(|window, cx| {
        let body = cx.new(|_| gpui::Empty);
        gpui::base::Root::new(body, window, cx)
    });
    let (app, picker) = cx.update(|window, cx| {
        let app = cx.new(|_| state);
        let picker = super::show(&app, None, window, cx);
        (app, picker)
    });
    cx.update(|window, cx| {
        picker.update(cx, |picker, cx| {
            picker.assignee = AssigneeFilter::Person("ada".to_owned());
            picker.choose_machine(big_tasty_env(), cx);
            picker.create(window, cx);
        });
    });

    relist(&app, Vec::new(), cx);

    picker.read_with(cx, |picker, cx| {
        assert!(picker.people(cx).iter().any(|person| person.id == "ada"));
    });
    drop(release);
}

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
    use crate::state::app::{AppState, Feed};
    use crate::state::environments::Slot;
    use crate::state::fake_daemon::cloning::{big_tasty_env, with_big_tasty};
    use crate::state::fake_daemon::wait_until;
    use ensemblr_client::WorkspacesEvent;
    use gpui::AppContext as _;

    cx.update(|cx| {
        gpui_component::init(cx);
        ensemblr_ui::theme::init(cx);
        cx.set_reduce_motion(true);
    });
    let studio = ensemblr_core::EnvironmentId::from_uuid(uuid::Uuid::from_u128(2));
    let state =
        AppState::two_environments().with_backlog_in(studio, issues_taken_by(project_id(101)));
    let (state, runtime) = with_big_tasty(state, fake, cx);
    let (_, window) = cx.add_window_view(|window, cx| {
        let body = cx.new(|_| gpui::Empty);
        gpui::base::Root::new(body, window, cx)
    });
    let (app, picker) = window.update(|window, cx| {
        let app = cx.new(|_| state);
        let picker = super::show(&app, None, window, cx);
        picker.update(cx, |picker, cx| {
            picker.retarget(project_id(101), cx);
            picker.keep_selection(cx);
            picker.selected = picker.rows(cx).get(1).map(|issue| issue.key.clone());
            picker.choose_machine(big_tasty_env(), cx);
            picker.create(window, cx);
        });
        (app, picker)
    });
    wait_until(window, |cx| {
        cx.run_until_parked();
        picker.read_with(cx, |picker, _| picker.making.is_none())
    });
    let key = picker
        .read_with(window, |picker, _| picker.selected.clone())
        .expect("a row is picked");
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
