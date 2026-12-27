//! Attachments the daemon answers for: what each is stored as, and where it
//! goes once the composer that asked is gone.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::mpsc::Sender;

use ensemblr_client::{SessionState, WorkspacesEvent};
use ensemblr_core::attachment::{Attachment, AttachmentKind};
use ensemblr_core::review::comment::Document;
use gpui::{AppContext as _, Entity, TestAppContext, VisualTestContext};
use serde_json::{Value, json};

use super::{ComposerState, deliver, hand_over};
use crate::command::chat::ChatTabCommand;
use crate::model::chat::TabKey;
use crate::model::workspaces::testing::workspace_id;
use crate::state::app::{AppState, Feed};
use crate::state::fake_daemon::{FakeDaemon, gate, wait_until};
use crate::state::review::ToChat;
use crate::ui::chat::tabs::ask_to_close;
use crate::ui::chat::view::ChatTabsView;
use crate::ui::chat::view::tests::{
    connected, fake, field, run, session, session_id, settle, tabs, window,
};

/// The composer showing in `chat`, read in `cx`.
fn shown(chat: &Entity<ChatTabsView>, cx: &mut VisualTestContext) -> Entity<ComposerState> {
    cx.update(|_, cx| chat.read(cx).composer().unwrap().read(cx).state().clone())
}

/// The tab open in `chat`, read in `cx`.
fn open_tab(chat: &Entity<ChatTabsView>, cx: &mut VisualTestContext) -> Option<TabKey> {
    let tabs = tabs(chat, cx);
    cx.update(|_, cx| tabs.read(cx).active())
}

/// A draft tab, `TabKey`, whose first prompt is on its way while the store of
/// a paste, asked by the composer it had before a tab switch, is still to
/// fail. Both answers wait for their sender.
struct Sending {
    _fake: FakeDaemon,
    _runtime: tokio::runtime::Runtime,
    app: Entity<AppState>,
    chat: Entity<ChatTabsView>,
    tab: TabKey,
    fail_store: Sender<()>,
    _answer_send: Sender<()>,
}

/// Sets up [`Sending`] in a window of `cx`. The store reaches the fake before
/// the prompt does, or the prompt's held answer would keep the fake from
/// reading it. Returns it and the window.
fn sending_after_a_paste(cx: &mut TestAppContext) -> (Sending, &mut VisualTestContext) {
    FakeDaemon::allow(cx);
    let (fail_store, hold_store) = gate();
    let (answer_send, hold_send) = gate();
    let fake = fake(Vec::new(), move |request| {
        if request["chat_tab"] == "store_attachment" {
            hold_store();
            return Some(json!({"err": {"code": "unsupported"}}));
        }
        (request["type"] == "start_session").then(|| {
            hold_send();
            json!({"err": {"code": "no_live_workspace"}})
        })
    });
    let (app, runtime) = connected(&fake, 0, cx);
    let (chat, cx) = window(&app, cx);
    let tab = open_tab(&chat, cx).unwrap();
    paste(&shown(&chat, cx), cx);
    settle(cx, |_| stored(&fake).len() == 1);
    run(&chat, ChatTabCommand::NewTab, cx);
    run(&chat, ChatTabCommand::GoToTab(1), cx);
    cx.simulate_input("hello");
    cx.simulate_keystrokes("enter");
    let sending = Sending {
        _fake: fake,
        _runtime: runtime,
        app,
        chat,
        tab,
        fail_store,
        _answer_send: answer_send,
    };
    (sending, cx)
}

#[gpui::test]
fn a_failed_paste_comes_back_and_leaves_the_next_send_on_its_way(cx: &mut TestAppContext) {
    let (sending, cx) = sending_after_a_paste(cx);
    let composer = shown(&sending.chat, cx);
    assert!(cx.update(|_, cx| composer.read(cx).is_sending()));

    drop(sending.fail_store);

    settle(cx, |cx| field(&sending.chat, cx) == "a long paste");
    cx.update(|_, cx| {
        let composer = composer.read(cx);
        assert!(composer.problem().is_some());
        assert!(composer.is_sending(), "the send was settled by the paste");
    });
}

#[gpui::test]
fn a_failed_paste_follows_its_draft_to_the_session_it_became(cx: &mut TestAppContext) {
    let (sending, cx) = sending_after_a_paste(cx);
    let TabKey::Draft(number) = sending.tab else {
        panic!("the first tab is a draft");
    };
    cx.update(|_, cx| {
        sending.app.update(cx, |app, cx| {
            let mut summary = session(9, SessionState::Starting, 0);
            summary.id = app
                .chat()
                .pending_opening(workspace_id(1), number)
                .expect("the send names its Session");
            app.fold(Feed::Event(WorkspacesEvent::SessionsChanged(vec![summary])));
            cx.notify();
        });
    });
    settle(cx, |cx| {
        let active = open_tab(&sending.chat, cx);
        matches!(active, Some(TabKey::Session(_)))
    });

    drop(sending.fail_store);

    settle(cx, |cx| field(&sending.chat, cx) == "a long paste");
    let composer = shown(&sending.chat, cx);
    assert!(cx.update(|_, cx| composer.read(cx).problem().is_some()));
}

#[gpui::test]
fn a_file_stored_after_its_draft_became_a_session_goes_to_its_tray(cx: &mut TestAppContext) {
    let app = cx.new(|_| AppState::offline());
    let (draft, held) = (TabKey::Draft(1), TabKey::Session(session_id(9)));
    app.update(cx, |app, _| {
        app.chat_mut().became.insert(draft, held);
    });
    let attachment = Attachment {
        kind: AttachmentKind::Text,
        name: "paste.txt".to_owned(),
        path: PathBuf::from(".context/attachments/3f9a/paste.txt"),
        bytes: 12,
        preview: None,
    };

    cx.update(|cx| hand_over(&app, draft, attachment.clone(), cx));

    app.read_with(cx, |app, _| {
        assert_eq!(app.chat().drafts[&held].message.tray, [attachment]);
        assert!(!app.chat().drafts.contains_key(&draft));
    });
}

#[gpui::test]
fn a_file_stored_after_its_untyped_draft_was_left_goes_to_its_tray(cx: &mut TestAppContext) {
    let app = cx.new(|_| AppState::offline());
    let (open, closed) = (TabKey::Draft(1), TabKey::Draft(2));
    app.update(cx, |app, _| {
        let tabs = app.chat_mut().workspaces.entry(workspace_id(1));
        tabs.or_default().drafts.push(1);
    });
    let attachment = Attachment {
        kind: AttachmentKind::Text,
        name: "paste.txt".to_owned(),
        path: PathBuf::from(".context/attachments/3f9a/paste.txt"),
        bytes: 12,
        preview: None,
    };

    cx.update(|cx| {
        hand_over(&app, open, attachment.clone(), cx);
        hand_over(&app, closed, attachment.clone(), cx);
    });

    app.read_with(cx, |app, _| {
        assert_eq!(app.chat().drafts[&open].message.tray, [attachment]);
        assert!(!app.chat().drafts.contains_key(&closed));
    });
}

#[gpui::test]
fn a_paste_that_fails_in_the_open_tab_goes_into_its_field(cx: &mut TestAppContext) {
    FakeDaemon::allow(cx);
    let fake = fake(Vec::new(), |request| {
        (request["chat_tab"] == "store_attachment").then(|| json!({"err": {"code": "unsupported"}}))
    });
    let (app, _runtime) = connected(&fake, 0, cx);
    let (chat, cx) = window(&app, cx);
    cx.simulate_input("see");
    let composer = shown(&chat, cx);

    paste(&composer, cx);

    settle(cx, |cx| field(&chat, cx) == "see\n\na long paste");
    cx.update(|_, cx| {
        let composer = composer.read(cx);
        assert!(composer.problem().is_some());
        assert_eq!(composer.tray(), []);
    });
}

/// Asks to close `tab` of `chat`, as its × does, in `cx`. Returns whether a
/// question came up first; without one the tab is closed.
fn asks_before_closing(
    chat: &Entity<ChatTabsView>,
    tab: TabKey,
    cx: &mut VisualTestContext,
) -> bool {
    let tabs = tabs(chat, cx);
    cx.update(|window, cx| ask_to_close(&tabs, tab, window, cx));
    cx.run_until_parked();
    cx.update(gpui_component::WindowExt::has_active_dialog)
}

/// An app whose first tab, a draft, has a long paste on its way to the daemon
/// and a second tab open in front. The store fails once its sender goes.
struct Left {
    _fake: FakeDaemon,
    _runtime: tokio::runtime::Runtime,
    app: Entity<AppState>,
    chat: Entity<ChatTabsView>,
    tab: TabKey,
    /// The composer that asked for the store.
    asked_by: gpui::WeakEntity<ComposerState>,
    fail_store: Sender<()>,
}

/// Sets up [`Left`] in a window of `cx`; `before` runs on the composer after the
/// paste and before the tab is left. Returns it and the window.
fn left_after_a_paste(
    before: impl FnOnce(&mut ComposerState, &mut gpui::Context<'_, ComposerState>),
    cx: &mut TestAppContext,
) -> (Left, &mut VisualTestContext) {
    FakeDaemon::allow(cx);
    let (fail_store, hold_store) = gate();
    let fake = fake(Vec::new(), move |request| {
        (request["chat_tab"] == "store_attachment").then(|| {
            hold_store();
            json!({"err": {"code": "unsupported"}})
        })
    });
    let (app, runtime) = connected(&fake, 0, cx);
    let (chat, cx) = window(&app, cx);
    let tab = open_tab(&chat, cx).unwrap();
    let composer = shown(&chat, cx);
    paste(&composer, cx);
    settle(cx, |_| stored(&fake).len() == 1);
    cx.update(|_, cx| composer.update(cx, before));
    let asked_by = composer.downgrade();
    drop(composer);
    run(&chat, ChatTabCommand::NewTab, cx);
    let left = Left {
        _fake: fake,
        _runtime: runtime,
        app,
        chat,
        tab,
        asked_by,
        fail_store,
    };
    (left, cx)
}

#[gpui::test]
fn closing_a_left_tab_asks_while_its_paste_is_stored_and_cancelling_keeps_it(
    cx: &mut TestAppContext,
) {
    let (left, cx) = left_after_a_paste(|_, _| {}, cx);
    assert!(left.asked_by.upgrade().is_none());

    assert!(asks_before_closing(&left.chat, left.tab, cx));
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    drop(left.fail_store);
    settle(cx, |cx| {
        cx.update(|_, cx| left.app.read(cx).chat().storing.is_empty())
    });
    run(&left.chat, ChatTabCommand::GoToTab(1), cx);

    assert_eq!(open_tab(&left.chat, cx), Some(left.tab));
    assert_eq!(field(&left.chat, cx), "a long paste");
    let composer = shown(&left.chat, cx);
    assert!(cx.update(|_, cx| composer.read(cx).problem().is_some()));
}

#[gpui::test]
fn closing_a_left_tab_whose_paste_was_taken_out_asks_nothing(cx: &mut TestAppContext) {
    let take_out = |composer: &mut ComposerState, cx: &mut gpui::Context<'_, ComposerState>| {
        let id = composer.tray()[0].id.clone();
        composer.remove_tray(&id, cx);
    };
    let (left, cx) = left_after_a_paste(take_out, cx);

    assert!(!asks_before_closing(&left.chat, left.tab, cx));

    let tabs = tabs(&left.chat, cx);
    cx.update(|_, cx| assert!(!tabs.read(cx).order().contains(&left.tab)));
}

#[gpui::test]
fn closing_a_session_asks_while_a_paste_of_the_draft_it_was_is_stored(cx: &mut TestAppContext) {
    let (left, cx) = left_after_a_paste(|_, _| {}, cx);
    let TabKey::Draft(number) = left.tab else {
        panic!("the first tab is a draft");
    };
    let held = TabKey::Session(session_id(9));
    cx.update(|_, cx| {
        left.app.update(cx, |app, cx| {
            app.chat_mut()
                .opening(workspace_id(1), number, session_id(9));
            let summary = session(9, SessionState::Idle, 0);
            app.fold(Feed::Event(WorkspacesEvent::SessionsChanged(vec![summary])));
            cx.notify();
        });
    });
    let tabs = tabs(&left.chat, cx);
    settle(cx, |cx| {
        cx.update(|_, cx| tabs.read(cx).order().contains(&held))
    });

    assert!(asks_before_closing(&left.chat, held, cx));

    cx.update(|_, cx| {
        left.app.update(cx, |app, _| {
            app.chat_mut().discard(held);
            assert!(!app.chat().is_storing(held));
        });
    });
}

/// The composer of draft tab 1 of Workspace 1 in an app connected to a fake
/// daemon that answers every request but the subscriptions as done, in `cx`.
/// Returns the fake, the runtime its client runs on, the app and the composer.
fn connected_composer(
    cx: &mut TestAppContext,
) -> (
    FakeDaemon,
    tokio::runtime::Runtime,
    Entity<AppState>,
    Entity<ComposerState>,
) {
    FakeDaemon::allow(cx);
    let fake = fake(Vec::new(), |_| None);
    let (app, runtime) = connected(&fake, 0, cx);
    let composer =
        cx.new(|cx| ComposerState::new(app.clone(), workspace_id(1), TabKey::Draft(1), None, cx));
    (fake, runtime, app, composer)
}

#[gpui::test]
fn a_thread_of_a_file_named_diff_is_stored_as_review_threads(cx: &mut TestAppContext) {
    let (fake, _runtime, _app, composer) = connected_composer(cx);
    let document = |file_name: &str| Document {
        file_name: file_name.to_owned(),
        markdown: "text".to_owned(),
    };
    composer.update(cx, |composer, cx| {
        composer.attach_review(
            ToChat::Documents {
                workspace: workspace_id(1),
                documents: vec![
                    document("review-diff.rs-L3-abcdef12.md"),
                    document("diff-lib.rs.md"),
                ],
            },
            cx,
        );
    });

    let stores = || -> Vec<Value> {
        fake.requests("chat_tab")
            .into_iter()
            .filter(|request| request["chat_tab"] == "store_attachment")
            .collect()
    };
    wait_until(cx, |_| stores().len() == 2);
    let kinds: BTreeMap<String, Value> = stores()
        .iter()
        .map(|request| {
            let source = &request["source"];
            let name = source["name"].as_str().expect("a stored text is named");
            (name.to_owned(), source["kind"].clone())
        })
        .collect();
    assert_eq!(
        kinds,
        BTreeMap::from([
            ("diff-lib.rs.md".to_owned(), json!("diff")),
            (
                "review-diff.rs-L3-abcdef12.md".to_owned(),
                json!("review_threads")
            ),
        ])
    );
}

/// The source of each store asked of `fake`, oldest first.
fn stored(fake: &FakeDaemon) -> Vec<Value> {
    fake.requests("chat_tab")
        .into_iter()
        .filter(|request| request["chat_tab"] == "store_attachment")
        .map(|request| request["source"].clone())
        .collect()
}

/// Asks `composer` to store a long paste, in `cx`.
fn paste(composer: &Entity<ComposerState>, cx: &mut VisualTestContext) {
    cx.update(|_, cx| {
        composer.update(cx, |composer, cx| {
            composer.attach_text(
                "a long paste".to_owned(),
                AttachmentKind::Text,
                "paste.txt".to_owned(),
                cx,
            );
        });
    });
}

#[gpui::test]
fn a_failed_paste_comes_back_beside_a_file_still_being_stored(cx: &mut TestAppContext) {
    FakeDaemon::allow(cx);
    let (fail_paste, hold_paste) = gate();
    let (store_file, hold_file) = gate();
    let file = Attachment {
        kind: AttachmentKind::File,
        name: "spec.txt".to_owned(),
        path: PathBuf::from(".context/attachments/3f9a/spec.txt"),
        bytes: 4,
        preview: None,
    };
    let kept = file.clone();
    let fake = fake(Vec::new(), move |request| {
        if request["chat_tab"] != "store_attachment" {
            return None;
        }
        if request["source"]["from"] == "text" {
            hold_paste();
            return Some(json!({"err": {"code": "unsupported"}}));
        }
        hold_file();
        Some(json!({"ok": {
            "type": "chat_tab", "chat_tab": "attached", "attachment": kept.clone(),
        }}))
    });
    let (app, _runtime) = connected(&fake, 0, cx);
    let (chat, cx) = window(&app, cx);
    paste(&shown(&chat, cx), cx);
    settle(cx, |_| stored(&fake).len() == 1);
    run(&chat, ChatTabCommand::NewTab, cx);
    run(&chat, ChatTabCommand::GoToTab(1), cx);
    let composer = shown(&chat, cx);
    cx.update(|_, cx| {
        composer.update(cx, |composer, cx| {
            composer.attach_paths(vec![PathBuf::from("/nowhere/spec.txt")], cx);
        });
    });
    cx.run_until_parked();

    drop(fail_paste);

    settle(cx, |cx| field(&chat, cx).contains("a long paste"));
    assert_eq!(field(&chat, cx), "spec.txt \n\na long paste");

    drop(store_file);

    settle(cx, |cx| cx.update(|_, cx| !composer.read(cx).any_storing()));
    cx.update(|_, cx| {
        let draft = composer.read(cx).draft(cx).message;
        let tokens: Vec<&Attachment> = draft.tokens.iter().map(|token| &token.attachment).collect();
        assert_eq!(tokens, [&file]);
        assert_eq!(draft.text, "spec.txt \n\na long paste");
    });
}

#[gpui::test]
fn a_closed_sessions_failed_paste_stays_gone_when_it_reopens(cx: &mut TestAppContext) {
    FakeDaemon::allow(cx);
    let (fail_paste, hold_paste) = gate();
    let sessions = vec![
        session(1, SessionState::Idle, 0),
        session(2, SessionState::Idle, 0),
    ];
    let fake = fake(sessions, move |request| {
        if request["chat_tab"] == "store_attachment" {
            hold_paste();
            return Some(json!({"err": {"code": "unsupported"}}));
        }
        match request["type"].as_str() {
            Some("close_session") => Some(json!({"ok": {"type": "closed", "dropped": 0}})),
            Some("reopen_session") => Some(json!({"ok": {
                "type": "session", "summary": session(1, SessionState::Idle, 0),
            }})),
            _ => None,
        }
    });
    let (app, _runtime) = connected(&fake, 2, cx);
    let (chat, cx) = window(&app, cx);
    let tab = TabKey::Session(session_id(1));
    assert_eq!(open_tab(&chat, cx), Some(tab));
    paste(&shown(&chat, cx), cx);
    settle(cx, |_| stored(&fake).len() == 1);
    run(&chat, ChatTabCommand::GoToTab(2), cx);
    drop(fail_paste);
    settle(cx, |cx| {
        cx.update(|_, cx| app.read(cx).chat().unstored.contains_key(&tab))
    });
    let tabs = tabs(&chat, cx);
    cx.update(|_, cx| tabs.update(cx, |tabs, cx| tabs.close(tab, cx)));
    settle(cx, |cx| {
        cx.update(|_, cx| {
            let workspaces = &app.read(cx).chat().workspaces;
            workspaces[&workspace_id(1)].closing.is_empty()
        })
    });

    cx.update(|_, cx| tabs.update(cx, |tabs, cx| tabs.reopen(session_id(1), cx)));

    settle(cx, |cx| open_tab(&chat, cx) == Some(tab));
    assert_eq!(field(&chat, cx), "");
    let composer = shown(&chat, cx);
    assert!(cx.update(|_, cx| composer.read(cx).problem().is_none()));
}

#[gpui::test]
fn a_store_answering_after_its_tab_was_discarded_leaves_nothing(cx: &mut TestAppContext) {
    let app = cx.new(|_| AppState::offline());
    let tab = TabKey::Session(session_id(9));
    let asked = app.read_with(cx, |app, _| app.chat().discards(tab));
    app.update(cx, |app, _| app.chat_mut().discard(tab));
    let attachment = Attachment {
        kind: AttachmentKind::Text,
        name: "paste.txt".to_owned(),
        path: PathBuf::from(".context/attachments/3f9a/paste.txt"),
        bytes: 12,
        preview: None,
    };

    cx.update(|cx| {
        let pasted = Some("a long paste".to_owned());
        deliver(&app, (tab, asked), Err("full".into()), pasted, cx);
        deliver(&app, (tab, asked), Ok(attachment), None, cx);
    });

    app.read_with(cx, |app, _| {
        assert!(app.chat().unstored.is_empty());
        assert!(app.chat().drafts.is_empty());
    });
}
