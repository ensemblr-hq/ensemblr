//! A notice's Open Connectors button, clicked in the chat tabs: it opens
//! the composer's Connectors panel wherever the keyboard was.

use std::sync::Arc;

use ensemblr_client::SessionState;
use ensemblr_core::failure::ConnectorTrouble;
use ensemblr_core::timeline::{EntryKind, SessionNotice};
use gpui::{AppContext as _, Entity, Modifiers, TestAppContext, VisualTestContext};

use super::{ChatTabsView, offline, session, session_id, tabs, window};
use crate::model::chat::timeline::Row;
use crate::model::chat::timeline::rows::EntryRow;
use crate::state::chat::timeline::SessionTimeline;
use crate::ui::snapshots::chat::fixtures::entry;

/// Shows a timeline of one "Notion needs you to sign in" notice, entry 4,
/// in the open Session's tab.
fn show_notice(chat: &Entity<ChatTabsView>, cx: &mut VisualTestContext) {
    let notice = EntryKind::Notice {
        notice: SessionNotice::ConnectorDown {
            name: "Notion".to_owned(),
            trouble: ConnectorTrouble::NeedsSignIn,
        },
        detail: None,
    };
    let rows = vec![Row::Entry(Arc::new(EntryRow {
        entry: entry(4, 1, notice),
        followers: Vec::new(),
        steps: Vec::new(),
    }))];
    let timeline = cx.new(|_| SessionTimeline::with_rows(session_id(1), rows, Vec::new(), None));
    let tabs = tabs(chat, cx);
    cx.update(|_, cx| tabs.update(cx, |tabs, cx| tabs.show_timeline(timeline, cx)));
    cx.run_until_parked();
    cx.update(|window, cx| {
        let _drawn = window.draw(cx);
    });
}

/// Whether the open tab's composer has its Connectors panel open.
fn open(chat: &Entity<ChatTabsView>, cx: &mut VisualTestContext) -> bool {
    cx.update(|_, cx| {
        chat.read(cx)
            .composer()
            .is_some_and(|composer| composer.read(cx).connectors_open())
    })
}

/// Clicks the notice's Open Connectors button, and lets the window settle.
fn click_remedy(cx: &mut VisualTestContext) {
    let button = cx
        .debug_bounds("notice-remedy-4")
        .expect("the notice draws its Open Connectors button");
    cx.simulate_click(button.center(), Modifiers::none());
    for _ in 0..3 {
        cx.run_until_parked();
        cx.update(|window, cx| {
            let _drawn = window.draw(cx);
        });
    }
}

#[gpui::test]
fn open_connectors_in_a_notice_opens_the_composers_panel(cx: &mut TestAppContext) {
    let app = offline(vec![session(1, SessionState::Idle, 0)], cx);
    let (chat, cx) = window(&app, cx);
    show_notice(&chat, cx);
    assert!(!open(&chat, cx));

    click_remedy(cx);

    assert!(open(&chat, cx), "the click left the Connectors panel shut");
}

#[gpui::test]
fn open_connectors_in_a_notice_opens_the_panel_with_the_keyboard_elsewhere(
    cx: &mut TestAppContext,
) {
    let app = offline(vec![session(1, SessionState::Idle, 0)], cx);
    let (chat, cx) = window(&app, cx);
    show_notice(&chat, cx);
    cx.update(gpui::Window::blur);
    cx.run_until_parked();

    click_remedy(cx);

    assert!(open(&chat, cx), "the click left the Connectors panel shut");
}
