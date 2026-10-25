//! The composer's keys and its drawing (phase 8, part C): Enter by the send
//! key, a token taken whole, the tray a delete never reaches, Escape on the
//! popup first, and a keystroke that draws the composer alone.

use std::cell::Cell;
use std::path::PathBuf;
use std::rc::Rc;

use ensemblr_client::{SessionDetail, SessionState};
use ensemblr_core::attachment::{Attachment, AttachmentKind};
use ensemblr_core::message::Message;
use gpui::{AppContext as _, Entity, TestAppContext, VisualTestContext};
use gpui_component::input::InlineToken;
use serde_json::json;

use crate::model::chat::draft::Draft;
use crate::model::chat::{SendKey, TabKey};
use crate::state::app::AppState;
use crate::state::chat::timeline::SessionTimeline;
use crate::state::fake_daemon::FakeDaemon;
use crate::ui::chat::composer::ComposerView;
use crate::ui::chat::view::ChatTabsView;
use crate::ui::chat::view::tests::{
    connected, fake, field, offline, session, session_id, settle, tabs, window,
};

/// The shown composer.
fn composer(chat: &Entity<ChatTabsView>, cx: &mut VisualTestContext) -> Entity<ComposerView> {
    cx.update(|_, cx| chat.read(cx).composer().cloned())
        .unwrap()
}

/// `app`'s draft of the open tab.
fn draft(app: &Entity<AppState>, chat: &Entity<ChatTabsView>, cx: &mut VisualTestContext) -> Draft {
    let tabs = tabs(chat, cx);
    cx.update(|_, cx| {
        let open = tabs.read(cx).active().unwrap();
        app.read(cx)
            .chat()
            .drafts
            .get(&open)
            .cloned()
            .unwrap_or_default()
    })
}

#[gpui::test]
fn a_keystroke_renders_the_composer_and_not_the_timeline(cx: &mut TestAppContext) {
    let app = offline(vec![session(1, SessionState::Idle, 0)], cx);
    let (chat, cx) = window(&app, cx);
    let tabs = tabs(&chat, cx);
    let timeline = cx.new(|_| {
        SessionTimeline::with_rows(
            session_id(1),
            Vec::new(),
            Vec::new(),
            Some(SessionDetail::default()),
        )
    });
    cx.update(|_, cx| tabs.update(cx, |tabs, cx| tabs.show_timeline(timeline.clone(), cx)));
    cx.run_until_parked();
    let view = composer(&chat, cx);
    cx.update(|window, cx| view.update(cx, |view, cx| view.focus(window, cx)));
    cx.run_until_parked();

    let notified = Rc::new(Cell::new(0));
    let (strip, timeline_view) = cx.update(|_, cx| {
        let chat = chat.read(cx);
        (
            chat.strip().cloned().unwrap(),
            chat.timeline_view().cloned().unwrap(),
        )
    });
    cx.update(|_, cx| {
        let (one, two, three) = (
            Rc::clone(&notified),
            Rc::clone(&notified),
            Rc::clone(&notified),
        );
        cx.observe(&timeline, move |_, _| one.set(one.get() + 1))
            .detach();
        cx.observe(&timeline_view, move |_, _| two.set(two.get() + 1))
            .detach();
        cx.observe(&app, move |_, _| three.set(three.get() + 1))
            .detach();
    });
    // GPUI draws the whole window once when the keyboard takes over from
    // the pointer; the keys after it are what typing costs.
    cx.simulate_input("a");
    cx.run_until_parked();
    let (composer_at, strip_at) =
        cx.update(|_, cx| (view.read(cx).renders(), strip.read(cx).renders()));

    cx.simulate_input("b");
    cx.run_until_parked();

    let (composer_now, strip_now) =
        cx.update(|_, cx| (view.read(cx).renders(), strip.read(cx).renders()));
    assert!(
        composer_now > composer_at,
        "the composer didn't draw the key"
    );
    assert_eq!(strip_now, strip_at, "the strip drew again");
    assert_eq!(
        notified.get(),
        0,
        "the timeline or the app was told of a keystroke"
    );
    assert_eq!(draft(&app, &chat, cx).message.text, "ab");
}

#[gpui::test]
fn enter_sends_or_breaks_the_line_by_the_send_key(cx: &mut TestAppContext) {
    FakeDaemon::allow(cx);
    let sessions = vec![session(5, SessionState::Idle, 0)];
    let fake = fake(sessions, |request| {
        (request["type"] == "send_message")
            .then(|| json!({"ok": {"type": "sent", "disposition": "start"}}))
    });
    let (app, _runtime) = connected(&fake, 1, cx);
    let (chat, cx) = window(&app, cx);

    cx.simulate_input("first");
    cx.simulate_keystrokes("shift-enter");
    assert_eq!(field(&chat, cx), "first\n");
    cx.simulate_keystrokes("enter");
    settle(cx, |_| fake.requests("send_message").len() == 1);
    assert_eq!(
        fake.requests("send_message")[0]["message"]["text"],
        "first\n"
    );
    assert_eq!(field(&chat, cx), "");

    cx.update(|_, cx| {
        app.update(cx, |app, cx| {
            app.chat_mut().preferences.send_with = SendKey::ModEnter;
            cx.notify();
        });
    });
    cx.run_until_parked();
    cx.simulate_input("second");
    cx.simulate_keystrokes("enter");
    assert_eq!(field(&chat, cx), "second\n");
    assert_eq!(fake.requests("send_message").len(), 1);
    cx.simulate_keystrokes("secondary-enter");
    settle(cx, |_| fake.requests("send_message").len() == 2);
    assert_eq!(
        fake.requests("send_message")[1]["message"]["text"],
        "second\n"
    );
}

#[gpui::test]
fn backspace_removes_an_inline_attachment_whole(cx: &mut TestAppContext) {
    let app = offline(Vec::new(), cx);
    let (chat, cx) = window(&app, cx);
    let view = composer(&chat, cx);
    cx.update(|window, cx| {
        view.update(cx, |view, cx| {
            view.input().update(cx, |input, cx| {
                input
                    .replace_range_with_token(0..0, InlineToken::new("a9", "lib.rs"), window, cx)
                    .unwrap();
                input.insert(" ", window, cx);
            });
        });
    });
    assert_eq!(field(&chat, cx), "lib.rs ");

    cx.simulate_keystrokes("backspace");
    assert_eq!(field(&chat, cx), "lib.rs");
    cx.simulate_keystrokes("backspace");

    assert_eq!(field(&chat, cx), "");
    let tokens = cx.update(|_, cx| view.read(cx).input().read(cx).tokens().len());
    assert_eq!(tokens, 0);
}

#[gpui::test]
fn the_tray_survives_a_delete_at_the_start_of_the_text(cx: &mut TestAppContext) {
    let app = offline(Vec::new(), cx);
    let stored = Attachment {
        kind: AttachmentKind::Text,
        name: "Pasted text.txt".to_owned(),
        path: PathBuf::from(".context/attachments/ab/Pasted text.txt"),
        bytes: 9_000,
        preview: Some("first line".to_owned()),
    };
    // The draft the tab had: stored text in the tray, nothing typed yet.
    let draft_tab = TabKey::Draft(77);
    app.update(cx, |app, _| {
        let chat = app.chat_mut();
        let tabs = chat
            .workspaces
            .entry(crate::model::workspaces::testing::workspace_id(1))
            .or_default();
        tabs.drafts.push(77);
        tabs.active = Some(draft_tab);
        chat.drafts.insert(
            draft_tab,
            Draft {
                message: Message {
                    tray: vec![stored.clone()],
                    ..Message::default()
                },
                ..Draft::default()
            },
        );
    });
    let (chat, cx) = window(&app, cx);
    cx.simulate_input("x");
    cx.simulate_keystrokes("home backspace backspace delete backspace");

    assert_eq!(field(&chat, cx), "");
    let view = composer(&chat, cx);
    let tray = cx.update(|_, cx| view.read(cx).state().read(cx).tray().len());
    assert_eq!(tray, 1);
    assert_eq!(draft(&app, &chat, cx).message.tray, vec![stored]);
}

#[gpui::test]
fn escape_closes_autocomplete_first(cx: &mut TestAppContext) {
    let app = offline(Vec::new(), cx);
    let (chat, cx) = window(&app, cx);
    let view = composer(&chat, cx);
    let popup = |cx: &mut VisualTestContext| {
        cx.update(|_, cx| view.read(cx).state().read(cx).popup().is_some())
    };

    cx.simulate_input("see @li");
    assert!(popup(cx), "@ opened no popup");
    cx.simulate_keystrokes("escape");
    assert!(!popup(cx), "Escape left the popup open");
    assert_eq!(field(&chat, cx), "see @li");
    cx.simulate_input("b");
    assert!(!popup(cx), "the popup came back for the word Escape closed");
    // With nothing open, Escape leaves the draft alone.
    cx.simulate_keystrokes("escape");
    assert_eq!(field(&chat, cx), "see @lib");
}
