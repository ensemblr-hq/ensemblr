//! The confirmation card against a fake daemon, and a focus request
//! against the Main window with none.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use ensemblr_client::{
    ConfirmationKind, ControlEvent, FocusPanel, FocusTarget, PendingConfirmation, SessionState,
    SessionSummary,
};
use ensemblr_core::control::ConfirmationId;
use ensemblr_core::paths::Places;
use ensemblr_core::{HarnessId, SessionId, WorkspaceId};
use ensemblr_ui::title_bar::Chrome;
use gpui::base::Root;
use gpui::{AppContext as _, Entity, Modifiers, TestAppContext, VisualTestContext};
use serde_json::json;

use crate::model::chat::TabKey;
use crate::model::review::PanelTab;
use crate::model::workspaces::testing::{project, workspace, workspace_id};
use crate::runtime::{self, Io};
use crate::state::app::AppState;
use crate::state::control::Confirmations;
use crate::state::fake_daemon::{FakeDaemon, done, wait_until};
use crate::state::layout::Layout;
use crate::ui::chat::view::ChatTabsView;
use crate::ui::main_window::MainWindow;

/// Runs the window until `done` holds, as the fake answers in real time.
fn settle(cx: &mut VisualTestContext, mut done: impl FnMut(&mut VisualTestContext) -> bool) {
    let started = std::time::Instant::now();
    while !done(cx) {
        assert!(
            started.elapsed() < Duration::from_secs(10),
            "the window never got there"
        );
        std::thread::sleep(Duration::from_millis(5));
        cx.run_until_parked();
    }
}

#[gpui::test]
fn a_confirmation_shows_in_the_asking_tab_and_answers(cx: &mut TestAppContext) {
    FakeDaemon::allow(cx);
    let session = SessionId::from_uuid(uuid::Uuid::from_u128(
        0x0196_0000_0000_7000_8000_0000_0000_0001,
    ));
    let confirmation = ConfirmationId::from_uuid(uuid::Uuid::from_u128(
        0x0196_0000_0000_7000_8000_0000_0000_0c01,
    ));
    let pending = PendingConfirmation {
        id: confirmation,
        workspace: workspace_id(1),
        session: Some(session),
        kind: ConfirmationKind::ControlWrite {
            op: "setWorkspaceStatus".to_owned(),
        },
    };
    let summary = SessionSummary::new(
        session,
        workspace_id(1),
        HarnessId::ClaudeCode,
        None,
        SessionState::Running,
    );
    let subscribed = json!({"ok": {
        "type": "workspaces_subscribed",
        "projects": [serde_json::to_value(project(1, "ensemblr")).unwrap()],
        "workspaces": [serde_json::to_value(workspace(1, 1, "One")).unwrap()],
        "sessions": [serde_json::to_value(&summary).unwrap()],
        "harnesses": [],
    }});
    let waiting = json!({"ok": {
        "type": "control",
        "control": "subscribed",
        "pending": [serde_json::to_value(&pending).unwrap()],
        "notifications": [],
    }});
    let fake = FakeDaemon::start(move |request| {
        match (request["type"].as_str(), request["control"].as_str()) {
            (Some("subscribe_workspaces"), _) => subscribed.clone(),
            (Some("control"), Some("subscribe")) => waiting.clone(),
            _ => done(),
        }
    });
    cx.update(ensemblr_ui::theme::init);
    let runtime = runtime::start().unwrap();
    let io = Io::new(runtime.handle().clone());
    let dir = std::env::temp_dir().join("ensemblr-app-test-control-places");
    let places = Places {
        root: dir.join("root"),
        config_dir: dir.join("config"),
        data_dir: dir.join("data"),
        socket: fake.socket().to_path_buf(),
    };
    let app = cx.new(|cx| AppState::connect(&io, places, cx));
    wait_until(cx, |cx| {
        app.read_with(cx, |app, _| app.store().sessions.contains_key(&session))
    });
    app.update(cx, |app, cx| {
        let tabs = app
            .chat_mut()
            .workspaces
            .entry(workspace_id(1))
            .or_default();
        tabs.active = Some(TabKey::Session(session));
        app.select(workspace_id(1), cx);
    });
    let layout = cx.new(|_| Layout::in_memory());
    cx.update(|cx| super::start(&app, &layout, cx));

    let chat_app = app.clone();
    let (_, cx) = cx.add_window_view(move |window, cx| {
        let chat = cx.new(|cx| ChatTabsView::new(chat_app, &layout, cx));
        Root::new(chat, window, cx)
    });
    settle(cx, |cx| cx.debug_bounds("confirmation-approve").is_some());

    let approve = cx.debug_bounds("confirmation-approve").unwrap();
    cx.simulate_click(approve.center(), Modifiers::none());
    settle(cx, |_| {
        fake.requests("control")
            .iter()
            .any(|request| request["control"] == "answer_confirmation")
    });
    let answers: Vec<_> = fake
        .requests("control")
        .into_iter()
        .filter(|request| request["control"] == "answer_confirmation")
        .collect();
    assert_eq!(
        answers,
        [json!({
            "type": "control",
            "control": "answer_confirmation",
            "confirmation": confirmation.to_string(),
            "approve": true,
        })]
    );
    let sent = cx.update(|_, cx| Confirmations::of(cx).read(cx).sent().to_vec());
    assert_eq!(sent, [(confirmation, true)], "one answer, by its button");
}

/// The crowded app, Workspace 1 on screen, in a Main window that hears
/// focus requests.
///
/// `cx` is the test's app context. Returns the app's state, its layout, the
/// Main window's view and the window's context.
pub(super) fn crowded_main(
    cx: &mut TestAppContext,
) -> (
    Entity<AppState>,
    Entity<Layout>,
    Entity<MainWindow>,
    &mut VisualTestContext,
) {
    cx.update(gpui_component::init);
    let app = cx.new(|_| crate::ui::snapshots::fixtures::crowded());
    let layout = cx.new(|_| Layout::in_memory());
    assert!(
        app.read_with(cx, |app, _| app
            .store()
            .live()
            .any(|summary| summary.id == workspace_id(2))),
        "Workspace 2 is live too"
    );
    cx.update(|cx| super::start(&app, &layout, cx));
    let main_app = app.clone();
    let main_layout = layout.clone();
    let made: Rc<RefCell<Option<Entity<MainWindow>>>> = Rc::default();
    let kept = Rc::clone(&made);
    let (_, cx) = cx.add_window_view(move |window, cx| {
        let chrome = Chrome::of(window);
        let main = cx.new(|cx| MainWindow::new(main_app, main_layout, chrome, window, cx));
        *kept.borrow_mut() = Some(main.clone());
        Root::new(main, window, cx)
    });
    cx.run_until_parked();
    let main = made.borrow_mut().take().unwrap();
    (app, layout, main, cx)
}

/// An agent asks to bring `target` forward in `workspace`.
fn request(cx: &mut VisualTestContext, workspace: WorkspaceId, target: FocusTarget) {
    cx.update(|_, cx| {
        Confirmations::of(cx).update(cx, |confirmations, cx| {
            confirmations.receive(ControlEvent::Focus { workspace, target }, cx);
        });
    });
    cx.run_until_parked();
}

const CHECKS: FocusTarget = FocusTarget::Panel {
    panel: FocusPanel::Checks,
};

#[gpui::test]
fn a_focus_request_brings_the_shown_workspaces_panel_forward(cx: &mut TestAppContext) {
    let (app, layout, main, cx) = crowded_main(cx);

    request(cx, workspace_id(1), CHECKS);

    cx.update(|_, cx| {
        assert_eq!(app.read(cx).selected(), Some(workspace_id(1)));
        assert!(
            layout.read(cx).saved().open.right_panel,
            "the right panel opened"
        );
        let review = main.read(cx).review().read(cx);
        assert_eq!(review.shown().workspace, Some(workspace_id(1)));
        assert_eq!(review.view().tab, PanelTab::Checks, "on Checks");
    });
}

#[gpui::test]
fn a_focus_request_for_the_agents_panel_shows_the_agents_tab(cx: &mut TestAppContext) {
    let (_, layout, main, cx) = crowded_main(cx);

    request(
        cx,
        workspace_id(1),
        FocusTarget::Panel {
            panel: FocusPanel::Agents,
        },
    );

    cx.update(|_, cx| {
        assert!(
            layout.read(cx).saved().open.right_panel,
            "the right panel opened"
        );
        let review = main.read(cx).review().read(cx);
        assert_eq!(review.view().tab, PanelTab::Agents, "on Agents");
    });
}

#[gpui::test]
fn a_focus_request_never_switches_the_user_to_another_workspace(cx: &mut TestAppContext) {
    let (app, layout, main, cx) = crowded_main(cx);
    let before = cx.update(|_, cx| {
        (
            layout.read(cx).saved().open.right_panel,
            main.read(cx).review().read(cx).view().tab,
        )
    });

    request(cx, workspace_id(2), CHECKS);

    cx.update(|_, cx| {
        assert_eq!(
            app.read(cx).selected(),
            Some(workspace_id(1)),
            "the user stays where they are"
        );
        let after = (
            layout.read(cx).saved().open.right_panel,
            main.read(cx).review().read(cx).view().tab,
        );
        assert_eq!(after, before, "the panel didn't change");
    });

    // The Concierge Bridge's focus_workspace asks for the Workspace itself.
    request(cx, workspace_id(2), FocusTarget::Workspace);
    cx.update(|_, cx| assert_eq!(app.read(cx).selected(), Some(workspace_id(2))));
}
