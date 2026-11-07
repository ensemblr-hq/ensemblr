//! The forced states of the main controls, and what shows only for a
//! moment: a focused field's ring, a focused and a hovered sidebar row, a
//! pressed button, a tooltip on an icon-only title-band button, and a
//! toast of each kind the app raises.

use ensemblr_ui::title_bar::Chrome;
use gpui::{AnyView, App, Window};
use gpui_component::WindowExt as _;
use gpui_component::notification::Notification;

use super::super::board::on_board;
use super::super::fixtures;
use super::super::sidebar::main_window;
use super::super::surface::{Driver, Surface};
use super::surface;
use crate::model::workspaces::testing::{project_id, workspace_id};
use crate::strings::review::dialogs::merged;
use ensemblr_core::review::merge::MergeOutcome;

/// How long the pointer rests before a tooltip shows, with room.
const TOOLTIP_WAIT: u64 = 1_000;

/// Every forced state, tooltip and toast.
pub(super) fn scenes() -> Vec<Surface> {
    states()
        .into_iter()
        .chain(beside_selected())
        .chain(toasts())
        .collect()
}

/// Every forced state and tooltip.
fn states() -> Vec<Surface> {
    vec![
        surface("focus-ring-sidebar-filter", crowded, |d| {
            // Search opens the filter with the keyboard in it.
            d.click("search-workspaces");
        }),
        surface("focus-ring-sidebar-row", crowded, |d| {
            // A click selects the row and gives it the keyboard; ↓ moves the
            // keyboard to the next row, which wears the ring and shows its
            // pin and menu. The row sits below the fold at the smaller
            // sizes.
            reveal(d, 6);
            d.click(&row(6));
            d.keys("down");
        }),
        surface("focus-ring-sidebar-header", crowded, |d| {
            // A Project header on the keyboard shows its fold chevron.
            d.tab_to(&format!("project-{}", project_id(1)));
        }),
        surface("hover-sidebar-row", crowded, |d| {
            reveal(d, 6);
            d.hover(&row(6));
        }),
        // The pointer on a row's ⋯: its fill and the pin's stay inside the
        // row's, on a row with a status line and on one whose name takes
        // both lines.
        surface("hover-sidebar-row-menu", crowded, |d| {
            reveal(d, 6);
            d.hover(&format!("menu-{}", workspace_id(6)));
        }),
        surface("hover-sidebar-row-menu-two-line", crowded, |d| {
            reveal(d, 8);
            d.hover(&format!("menu-{}", workspace_id(8)));
        }),
        surface("focus-ring-approval", super::on("approval-pending"), |d| {
            // The card takes the keyboard (a click on it, as when it
            // appears); Tab puts it on the first answer, which wears the ring.
            d.focus_by_click("approval");
            d.keys("tab");
        }),
        surface("approval-not-sent", super::on("approval-pending"), |d| {
            // No daemon in a scene: the answer fails, and the card says so
            // with its buttons live again.
            d.click("approval-Allow-perm-5");
        }),
        surface(
            "question-armed-decline",
            super::on("question-single"),
            |d| {
                // One Esc arms a decline; a second would send it.
                d.keys("escape");
            },
        ),
        surface("focus-ring-confirmation", super::on("confirm-peer"), |d| {
            d.tab_to("confirmation");
        }),
        surface("pressed-chat-tab", super::on("timeline-kinds"), |d| {
            d.hold("chat-tab-1");
        }),
        surface("hover-chat-tab", super::on("timeline-kinds"), |d| {
            d.hover("chat-tab-1");
        }),
        // The pointer on a prompt shows its Branch from here.
        surface("hover-timeline-prompt", super::on("timeline-kinds"), |d| {
            d.hover("prompt-24");
        }),
        surface("pressed-dock-tab", super::on("dock-terminal"), |d| {
            d.hold("dock-tab-1");
        }),
        surface(
            "surface-dock-run-menu-up",
            super::on("dock-collapsed"),
            |d| {
                // A collapsed dock sits at the window's foot: the menu opens up.
                d.click("dock-run-more");
            },
        ),
        surface("surface-terminal-menu", super::on("dock-terminal"), |d| {
            d.right_click("terminal");
        }),
        surface(
            "surface-board-issue-menu",
            super::on("backlog-issues"),
            |d| {
                d.right_click("issue-#327");
            },
        ),
        surface("surface-sync-map", super::on("sync-board"), |d| {
            super::dialog(d, |d| {
                command(d, Box::new(crate::command::sync::MapOrCloneProject));
            });
        }),
        surface(
            "surface-sync-sign-out",
            super::on("sync-account-signed-in"),
            |d| {
                super::dialog(d, |d| d.click("sync-sign-out"));
            },
        ),
        surface(
            "surface-sync-remove-collaborator",
            super::on("sync-collaborators"),
            |d| super::dialog(d, |d| d.click("sync-remove-grace@example.com")),
        ),
        surface("pressed-button", crowded, |d| d.hold("search-workspaces")),
        surface("focus-ring-button", board, |d| {
            // The first tab stop: the Board's filter, then its buttons.
            d.keys("tab tab");
        }),
        surface("surface-tooltip-title-band", crowded, |d| {
            d.hover("toggle-sidebar");
            d.wait(TOOLTIP_WAIT);
        }),
    ]
}

/// A toast of each kind, over the crowded sidebar.
fn toasts() -> Vec<Surface> {
    vec![
        surface("surface-toast-info", crowded, |d| {
            toast(d, Notification::info(crate::strings::open_in::COPIED));
        }),
        surface("surface-toast-success", crowded, |d| {
            toast(
                d,
                Notification::success(merged(&MergeOutcome::Queued { number: 97 })),
            );
        }),
        surface("surface-toast-error", crowded, |d| {
            toast(
                d,
                Notification::error(crate::strings::terminals::too_large(None)),
            );
        }),
    ]
}

/// A hovered row beside the selected one, in the sidebar's Workspaces,
/// its Board and History, and Settings' nav: the fills keep a gap.
fn beside_selected() -> Vec<Surface> {
    vec![
        surface("hover-sidebar-row-beside-selected", crowded, |d| {
            reveal(d, 7);
            d.click(&row(6));
            d.hover(&row(7));
        }),
        surface("hover-sidebar-nav-beside-selected", board, |d| {
            d.hover("nav-history");
        }),
        surface(
            "hover-settings-nav-beside-selected",
            super::on("settings-appearance"),
            |d| d.hover("settings-nav-Integrations"),
        ),
    ]
}

/// The crowded sidebar, nothing open.
fn crowded(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    main_window(chrome, window, cx).into()
}

/// The Board, nothing open.
fn board(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    on_board(fixtures::crowded(), |_, _| {}, chrome, window, cx)
}

/// Workspace `n`'s row.
fn row(n: u128) -> String {
    format!("workspace-{}", workspace_id(n))
}

/// Brings Workspace `n`'s row into the sidebar's view. The list lays out
/// only the rows it shows, so on a short window the wheel turns until the
/// row exists, then until it shows whole.
fn reveal(d: &mut Driver<'_>, n: u128) {
    for _ in 0..20 {
        if ensemblr_ui::probe::bounds(&row(n)).is_some() {
            break;
        }
        d.scroll_down("sidebar-list", 40.);
    }
    d.scroll_into_view(&row(n), "sidebar-list");
}

/// Raises `toast` as the app does, through the window.
fn toast(d: &mut Driver<'_>, toast: Notification) {
    d.in_window("a toast", move |window, cx| {
        window.push_notification(toast, cx);
    });
}

/// Runs `action` as its menu item or shortcut would, from inside the
/// window: the keyboard on its first control, so the window's handlers
/// hear it.
fn command(d: &mut Driver<'_>, action: Box<dyn gpui::Action>) {
    d.in_window("a command", move |window, cx| {
        window.focus_next(cx);
        window.dispatch_action(action, cx);
    });
}

/// The nested controls (round 12): each control inside a control hovered,
/// its box inside its parent with one inset on every side.
pub(super) fn nested() -> Vec<Surface> {
    vec![
        surface("hover-chat-tab-close", super::on("timeline-kinds"), |d| {
            d.hover("chat-tab-1");
            d.hover("chat-tab-close-1-box");
        }),
        surface("hover-dock-tab-close", super::on("dock-terminal"), |d| {
            d.hover("dock-close-2-box");
        }),
        surface("hover-dock-toggle", super::on("dock-terminal"), |d| {
            d.hover("dock-toggle");
        }),
        surface("hover-dock-new-terminal", super::on("dock-terminal"), |d| {
            d.hover("dock-new-terminal");
        }),
        surface("hover-chat-tabs-new", super::on("tabs-overflow"), |d| {
            d.hover("chat-tabs-new");
        }),
        surface(
            "hover-composer-chip-remove",
            super::on("composer-attachments"),
            |d| {
                d.hover("composer-chip-remove");
            },
        ),
        surface(
            "hover-composer-linked-remove",
            super::on("composer-linked-recents"),
            |d| {
                d.hover("composer-unlink");
            },
        ),
        surface("hover-sidebar-project-add", crowded, |d| {
            d.hover(&format!("project-add-{}", project_id(1)));
        }),
    ]
}
