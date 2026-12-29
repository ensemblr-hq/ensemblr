//! The sidebar's message bell (ADR 0252): closed beside the health mark with
//! three messages unread, and its popover open over them, one that needs a
//! decision, one that is blocked and one that is done, each from a
//! different Workspace. With nothing unread the bell is not drawn, so there
//! is no empty state to show. And the automation notices' toasts (ADR 0317)
//! over the Main window.

use ensemblr_core::integrations::IssueSource;
use ensemblr_ui::title_bar::Chrome;
use gpui::{AnyView, App, AppContext as _, Window};
use gpui_component::WindowExt as _;

use super::fixtures::crowded;
use super::{Scene, scene};
use crate::model::automations::notices::{Kind, Notice};
use crate::model::automations::status::Cause;
use crate::model::environment::UNKNOWN;
use crate::model::notifications::{Notification, NotificationId};
use crate::model::workspaces::testing::{project_id, workspace_id};
use crate::state::automation_notices::toast;
use crate::state::layout::Layout;
use crate::ui::main_window::MainWindow;
use crate::ui::sidebar::OpenPopover;

/// Every notifications scene.
pub(super) fn scenes() -> Vec<Scene> {
    vec![
        scene("notifications-bell", bell),
        scene("notifications-popover", popover),
        scene("automation-notice", automation_notice),
    ]
}

/// Notification `n` from the Workspace numbered `workspace`.
fn note(n: u128, workspace: u128, text: &str, reason: &str) -> Notification {
    Notification {
        id: NotificationId {
            source: None,
            id: format!("n{n}"),
        },
        workspace: workspace_id(workspace),
        session: None,
        text: text.to_owned(),
        reason: reason.to_owned(),
    }
}

/// The three unread messages, oldest first as the daemon sends them.
fn unread() -> Vec<Notification> {
    vec![
        note(
            1,
            1,
            "Which of the two migrations should the backfill run first? The ticket doesn't say.",
            "need_decision",
        ),
        note(
            2,
            4,
            "The sweep is blocked: cargo deny can't reach the advisory database, and every retry \
             fails with the same TLS error from the proxy.",
            "blocked",
        ),
        note(
            3,
            9,
            "The automation list now refreshes when the daemon pushes a change.",
            "done",
        ),
    ]
}

/// The Main window with the three messages unread, the popover `open` or not,
/// in `chrome` and `window`, made through `cx`.
fn shown(open: bool, chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let app = cx.new(|_| crowded());
    app.update(cx, |app, cx| app.notifications_reset(None, unread(), cx));
    let layout = cx.new(|_| Layout::in_memory());
    let main = cx.new(|cx| MainWindow::new(app, layout, chrome, window, cx));
    if open {
        let sidebar = main.read(cx).sidebar().clone();
        sidebar.update(cx, |sidebar, cx| {
            sidebar.set_popover_open(OpenPopover::Inbox, true, cx);
        });
    }
    main.into()
}

/// The bell, popover closed.
fn bell(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    shown(false, chrome, window, cx)
}

/// The popover open over the three messages.
fn popover(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    shown(true, chrome, window, cx)
}

/// The Main window with an automation that can't run said in a toast, in
/// `chrome` and `window`, made through `cx`.
#[expect(clippy::expect_used, reason = "literal snapshot fixtures are valid")]
fn automation_notice(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let app = cx.new(|_| crowded());
    let layout = cx.new(|_| Layout::in_memory());
    let main = cx.new(|cx| MainWindow::new(app.clone(), layout, chrome, window, cx));
    let notice = Notice {
        at: Some((UNKNOWN, project_id(1))),
        count: 1,
        name: "implement".parse().expect("an automation name"),
        repository: "website".to_owned(),
        runner: UNKNOWN,
        kind: Kind::CantRun(Cause::SignedOut {
            machine: "build-box".to_owned(),
            tracker: IssueSource::Linear,
        }),
    };
    window.defer(cx, move |window, cx| {
        window.push_notification(toast(&app, &notice), cx);
    });
    main.into()
}
