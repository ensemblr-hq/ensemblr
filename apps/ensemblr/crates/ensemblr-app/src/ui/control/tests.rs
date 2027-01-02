//! The confirmation card against a fake daemon, and a focus request
//! against the Main window with none.

use std::cell::RefCell;
use std::rc::Rc;

use ensemblr_client::{
    ConfirmationKind, ControlEvent, FocusPanel, FocusTarget, PendingConfirmation, SessionState,
    SessionSummary,
};
use ensemblr_core::control::ConfirmationId;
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
use crate::ui::chat::view::tests::{field, settle};
use crate::ui::main_window::MainWindow;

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
        workspace: Some(workspace_id(1)),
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
    let app =
        cx.new(|cx| AppState::connect(&io, crate::state::app::tests::places(fake.socket()), cx));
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
    cx.update(|cx| super::start(&app, cx));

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
    cx.update(|cx| super::start(&app, cx));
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

#[gpui::test]
fn a_dock_request_for_another_workspace_waits_there_for_the_user(cx: &mut TestAppContext) {
    let (app, layout, _, cx) = crowded_main(cx);
    let terminal = crate::model::dock::testing::terminal_id(3);

    request(cx, workspace_id(2), FocusTarget::DockTab { terminal });

    cx.update(|_, cx| {
        assert_eq!(
            app.read(cx).selected(),
            Some(workspace_id(1)),
            "the user stays where they are"
        );
        assert!(!layout.read(cx).saved().dock_open(workspace_id(2)));
        let asked = app.read(cx).asked_terminal(workspace_id(2));
        assert_eq!(asked, Some(terminal));
    });
}

/// Confirmation `n`, of `workspace`, or of none: a Task's creating one.
fn waiting(n: u128, workspace: Option<WorkspaceId>) -> PendingConfirmation {
    PendingConfirmation {
        id: ConfirmationId::from_uuid(uuid::Uuid::from_u128(
            0x0196_0000_0000_7000_8000_0000_0000_0d00 + n,
        )),
        workspace,
        session: None,
        kind: match workspace {
            Some(_) => ConfirmationKind::ControlWrite {
                op: "setWorkspaceStatus".to_owned(),
            },
            None => ConfirmationKind::CreateWorkspace {
                task: "Fix the flaky login test".to_owned(),
                project: "ensemblr".to_owned(),
                name: "Flaky login".to_owned(),
            },
        },
    }
}

/// Hands the app `pending` as the daemon's feed does.
fn receive(cx: &mut VisualTestContext, pending: Vec<PendingConfirmation>) {
    cx.update(|_, cx| {
        Confirmations::of(cx).update(cx, |confirmations, cx| {
            confirmations.receive(ControlEvent::Confirmations(pending), cx);
        });
    });
    cx.run_until_parked();
}

/// Enter, down and up, which is how the focused button is pressed.
fn press_enter(cx: &mut VisualTestContext) {
    let keystroke = gpui::Keystroke::parse("enter").expect("enter parses");
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx.simulate_event(gpui::KeyDownEvent {
        keystroke: keystroke.clone(),
        is_held: false,
        prefer_character_input: false,
    });
    cx.simulate_event(gpui::KeyUpEvent { keystroke });
    cx.run_until_parked();
}

/// The answers given so far.
fn sent(cx: &mut VisualTestContext) -> Vec<(ConfirmationId, bool)> {
    cx.update(|_, cx| Confirmations::of(cx).read(cx).sent().to_vec())
}

/// Whether the question's facts are on screen.
fn asked(cx: &mut VisualTestContext) -> bool {
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx.debug_bounds("confirmation-task").is_some()
}

#[gpui::test]
fn the_question_keeps_typing_keys_from_answering_and_escape_denies(cx: &mut TestAppContext) {
    let (app, _layout, main, cx) = crowded_main(cx);
    app.update(cx, |app, cx| app.select(workspace_id(1), cx));
    cx.run_until_parked();
    let chat = main.read_with(cx, |main, _| main.chat().clone());
    let composer = cx
        .update(|_, cx| chat.read(cx).composer().cloned())
        .expect("the selected Workspace has a composer");
    cx.update(|window, cx| composer.update(cx, |composer, cx| composer.focus(window, cx)));
    cx.simulate_input("half a thought");

    receive(cx, vec![waiting(1, None)]);
    assert!(asked(cx), "it opens over the Workspace");
    press_enter(cx);
    cx.simulate_keystrokes("space");
    cx.simulate_keystrokes("enter");
    assert_eq!(sent(cx), [], "Enter and Space answer nothing");
    assert!(asked(cx));

    cx.simulate_keystrokes("escape");
    assert_eq!(sent(cx), [(waiting(1, None).id, false)], "Escape denies");
    assert!(!asked(cx));
    assert_eq!(field(&chat, cx), "half a thought");
    cx.simulate_input(", finished");
    assert_eq!(
        field(&chat, cx),
        "half a thought, finished",
        "the composer has the keyboard back"
    );
}

#[gpui::test]
fn tab_reaches_deny_then_allow(cx: &mut TestAppContext) {
    let (app, _layout, _main, cx) = crowded_main(cx);
    app.update(cx, |app, cx| app.show(crate::model::View::Board, cx));
    receive(cx, vec![waiting(1, None)]);
    assert!(asked(cx), "it opens with no Workspace in front");

    cx.simulate_keystrokes("tab tab");
    press_enter(cx);
    assert_eq!(sent(cx), [(waiting(1, None).id, true)]);
}

#[gpui::test]
fn the_question_waits_for_another_dialog(cx: &mut TestAppContext) {
    let (_app, _layout, _main, cx) = crowded_main(cx);
    cx.update(|window, cx| {
        let question = ensemblr_ui::dialog::Question {
            title: "Another".into(),
            description: "First in line.".into(),
            ok: "Go".into(),
            variant: gpui_component::button::ButtonVariant::Primary,
        };
        ensemblr_ui::dialog::confirm(question, |_| {}, window, cx);
    });
    receive(cx, vec![waiting(1, None)]);
    assert!(!asked(cx), "the other dialog is in front");

    cx.simulate_keystrokes("escape");
    assert!(asked(cx), "and now it's this one");
    assert_eq!(sent(cx), [], "Escape left the other dialog only");
}

#[gpui::test]
fn a_withdrawn_question_closes_and_the_next_one_opens(cx: &mut TestAppContext) {
    let (_app, _layout, _main, cx) = crowded_main(cx);
    receive(cx, vec![waiting(1, None), waiting(3, None)]);
    assert!(asked(cx));

    receive(cx, vec![waiting(3, None)]);
    assert!(asked(cx), "the second follows");
    cx.simulate_keystrokes("tab tab");
    press_enter(cx);
    assert_eq!(sent(cx), [(waiting(3, None).id, true)]);

    receive(cx, Vec::new());
    assert!(!asked(cx), "withdrawn, so it closes");
}

#[gpui::test]
fn a_scoped_card_keeps_its_place_under_the_question(cx: &mut TestAppContext) {
    let (app, _layout, _main, cx) = crowded_main(cx);
    app.update(cx, |app, cx| app.select(workspace_id(1), cx));
    receive(
        cx,
        vec![waiting(2, Some(workspace_id(1))), waiting(1, None)],
    );
    assert!(asked(cx));
    assert!(cx.debug_bounds("confirmation").is_some(), "nothing moved");
}

#[gpui::test]
fn a_failed_answer_stays_in_the_dialog_and_says_so(cx: &mut TestAppContext) {
    let (_app, _layout, _main, cx) = crowded_main(cx);
    receive(cx, vec![waiting(1, None)]);
    assert!(asked(cx));
    cx.simulate_keystrokes("tab tab");
    press_enter(cx);
    assert_eq!(sent(cx), [(waiting(1, None).id, true)]);

    cx.update(|_, cx| {
        Confirmations::of(cx).update(cx, Confirmations::fail);
    });
    assert!(asked(cx), "it stays open");
    assert!(
        cx.debug_bounds("confirmation-failed").is_some(),
        "and says so"
    );
}

#[gpui::test]
fn the_question_waits_while_a_cards_answer_is_on_its_way(cx: &mut TestAppContext) {
    let (app, _layout, _main, cx) = crowded_main(cx);
    app.update(cx, |app, cx| app.select(workspace_id(1), cx));
    let card = waiting(2, Some(workspace_id(1)));
    receive(cx, vec![card.clone()]);
    cx.update(|_, cx| {
        Confirmations::of(cx).update(cx, |held, cx| held.answer(card.id, true, cx));
    });

    receive(cx, vec![card.clone(), waiting(1, None)]);
    assert!(!asked(cx), "its Deny couldn't be sent");

    cx.update(|_, cx| Confirmations::of(cx).update(cx, Confirmations::fail));
    assert!(asked(cx), "the answer has settled");
    cx.simulate_keystrokes("escape");
    assert_eq!(sent(cx), [(card.id, true), (waiting(1, None).id, false)]);
}
