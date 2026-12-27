//! The draft tab Ensemblr opens in a Workspace with no tab: a root Session
//! takes its place until the user acts in it.

use std::path::PathBuf;

use ensemblr_client::{SessionState, WorkspacesEvent};
use ensemblr_core::HarnessId;
use ensemblr_core::attachment::{Attachment, AttachmentKind};
use ensemblr_core::catalogue::ModelEntry;
use gpui::{Entity, TestAppContext, VisualTestContext};
use gpui_component::input::InputContent;
use serde_json::json;

use super::{
    connected, fake, feed, field, offline, run, session, session_id, settle, tab_state, tabs,
    window,
};
use crate::command::chat::ChatTabCommand;
use crate::model::chat::TabKey;
use crate::state::agent::files::{link, pick_to_attach, unlink};
use crate::state::agent::modes::set_mode;
use crate::state::app::{AppState, Feed};
use crate::state::chat::composer::ComposerState;
use crate::state::dictation::Phase;
use crate::state::fake_daemon::{FakeDaemon, gate, wait_until};
use crate::ui::chat::view::ChatTabsView;

/// Session 7 of the shown Workspace arriving through `app`'s feed, as one
/// another client started.
fn arrives(app: &Entity<AppState>, cx: &mut VisualTestContext) {
    let summary = session(7, SessionState::Idle, 0);
    feed(
        app,
        Feed::Event(WorkspacesEvent::SessionsChanged(vec![summary])),
        cx,
    );
}

/// Asserts that the draft tab `draft` is still open and in front, beside the
/// Session that arrived.
fn draft_stayed(chat: &Entity<ChatTabsView>, draft: TabKey, cx: &mut VisualTestContext) {
    let (order, active, _) = tab_state(chat, cx);
    assert_eq!(order.len(), 2, "{order:?}");
    assert!(order.contains(&draft), "{order:?}");
    assert_eq!(active, Some(draft));
}

/// The state of the composer in front of `chat`, read in `cx`.
fn composing(chat: &Entity<ChatTabsView>, cx: &mut VisualTestContext) -> Entity<ComposerState> {
    cx.update(|_, cx| chat.read(cx).composer().unwrap().read(cx).state().clone())
}

/// The `store_attachment` requests `fake` got.
fn stores(fake: &FakeDaemon) -> usize {
    fake.requests("chat_tab")
        .into_iter()
        .filter(|request| request["chat_tab"] == "store_attachment")
        .count()
}

/// The fake daemon's answer to a `store_attachment`: a folder called
/// `notes` of the Workspace.
fn stored_folder() -> serde_json::Value {
    let attachment = Attachment {
        kind: AttachmentKind::Folder,
        name: "notes".to_owned(),
        path: PathBuf::from("notes"),
        bytes: 0,
        preview: None,
    };
    json!({"ok": {"type": "chat_tab", "chat_tab": "attached", "attachment": attachment}})
}

#[gpui::test]
fn a_draft_whose_folder_picker_is_open_stays_and_takes_the_folder(cx: &mut TestAppContext) {
    FakeDaemon::allow(cx);
    let fake = fake(Vec::new(), |request| {
        (request["chat_tab"] == "store_attachment").then(stored_folder)
    });
    let (app, _runtime) = connected(&fake, 0, cx);
    let (chat, cx) = window(&app, cx);
    let draft = tab_state(&chat, cx).1.unwrap();
    let composer = composing(&chat, cx);
    cx.update(|window, cx| pick_to_attach(&composer, window, cx));

    arrives(&app, cx);
    cx.simulate_path_prompt_response(|_| Some(vec![PathBuf::from("/srv/made-up/notes")]));

    draft_stayed(&chat, draft, cx);
    settle(cx, |cx| {
        app.read_with(cx, |app, _| {
            app.chat()
                .drafts
                .get(&draft)
                .is_some_and(|held| !held.message.tokens.is_empty())
        })
    });
}

/// What the user can change in a draft and change back.
#[derive(Debug, Clone, Copy)]
enum Change {
    PlanMode,
    Model,
    LinkedDirectory,
}

/// Makes `change` in the draft tab in front of `chat` and takes it back,
/// where it can be taken back; a mode is set through `app`, all in `cx`.
fn change_and_revert(
    change: Change,
    app: &Entity<AppState>,
    chat: &Entity<ChatTabsView>,
    cx: &mut VisualTestContext,
) {
    let composer = composing(chat, cx);
    cx.update(|window, cx| match change {
        Change::PlanMode => {
            let tab = composer.read(cx).tab();
            let handle = window.window_handle();
            set_mode(app, tab, true, true, handle, cx);
            set_mode(app, tab, true, false, handle, cx);
        }
        Change::Model => {
            let entry = ModelEntry {
                id: "made-up".to_owned(),
                harness: HarnessId::ClaudeCode,
                provider: "anthropic".to_owned(),
                display_name: "Made Up".to_owned(),
                levels: Vec::new(),
                default_level: None,
                is_default: false,
                context_window: None,
            };
            composer.update(cx, |composer, cx| composer.pick_model(&entry, None, cx));
        }
        Change::LinkedDirectory => {
            let dir = PathBuf::from("/srv/made-up/sibling");
            link(&composer, vec![dir.clone()], window, cx);
            unlink(&composer, &dir, window, cx);
        }
    });
    cx.run_until_parked();
}

#[gpui::test]
fn a_draft_changed_and_changed_back_stays(cx: &mut TestAppContext) {
    let lost: Vec<Change> = [Change::PlanMode, Change::Model, Change::LinkedDirectory]
        .into_iter()
        .filter(|&change| {
            let app = offline(Vec::new(), cx);
            let (chat, cx) = window(&app, cx);
            let draft = tab_state(&chat, cx).1.unwrap();
            change_and_revert(change, &app, &chat, cx);
            arrives(&app, cx);
            tab_state(&chat, cx).1 != Some(draft)
        })
        .collect();

    assert!(lost.is_empty(), "{lost:?}");
}

#[gpui::test]
fn a_draft_whose_long_paste_was_taken_out_stays(cx: &mut TestAppContext) {
    FakeDaemon::allow(cx);
    let (release, hold) = gate();
    let fake = fake(Vec::new(), move |request| {
        (request["chat_tab"] == "store_attachment").then(|| {
            hold();
            stored_folder()
        })
    });
    let (app, _runtime) = connected(&fake, 0, cx);
    let (chat, cx) = window(&app, cx);
    let draft = tab_state(&chat, cx).1.unwrap();
    let composer = composing(&chat, cx);
    cx.update(|_, cx| {
        composer.update(cx, |composer, cx| {
            let text = "a long paste".to_owned();
            let name = "paste.txt".to_owned();
            composer.attach_text(text, AttachmentKind::Text, name, cx);
            let id = composer.tray()[0].id.clone();
            composer.remove_tray(&id, cx);
        });
    });
    wait_until(cx, |_| stores(&fake) == 1);

    arrives(&app, cx);

    draft_stayed(&chat, draft, cx);
    drop(release);
}

/// What the app and the user do that changes nothing a draft holds.
#[derive(Debug, Clone, Copy)]
enum Glance {
    OpenATab,
    SaveAnEmptyTray,
    MoveTheCaret,
}

#[gpui::test]
fn a_draft_only_looked_at_still_gives_way(cx: &mut TestAppContext) {
    for glance in [
        Glance::OpenATab,
        Glance::SaveAnEmptyTray,
        Glance::MoveTheCaret,
    ] {
        let app = offline(Vec::new(), cx);
        let (chat, cx) = window(&app, cx);
        let draft = tab_state(&chat, cx).1.unwrap();
        let composer = composing(&chat, cx);
        match glance {
            Glance::OpenATab => run(&chat, ChatTabCommand::NewTab, cx),
            Glance::SaveAnEmptyTray => cx.update(|_, cx| {
                composer.update(cx, |composer, cx| composer.remove_tray("none", cx));
            }),
            Glance::MoveTheCaret => cx.update(|_, cx| {
                composer.update(cx, |composer, cx| {
                    composer.edited(&InputContent::new(""), 0, cx);
                });
            }),
        }
        cx.run_until_parked();

        arrives(&app, cx);

        let (order, _, _) = tab_state(&chat, cx);
        assert!(!order.contains(&draft), "{glance:?}: {order:?}");
    }
}

#[gpui::test]
fn a_root_session_takes_the_untouched_drafts_tab_and_composer(cx: &mut TestAppContext) {
    let app = offline(Vec::new(), cx);
    let (chat, cx) = window(&app, cx);

    arrives(&app, cx);

    let opened = TabKey::Session(session_id(7));
    let (order, active, _) = tab_state(&chat, cx);
    assert_eq!((order, active), (vec![opened], Some(opened)));
    let composed = cx.update(|_, cx| {
        chat.read(cx)
            .composer()
            .map(|composer| composer.read(cx).state().read(cx).tab())
    });
    assert_eq!(composed, Some(opened));
}

#[gpui::test]
fn a_draft_typed_in_and_cleared_stays(cx: &mut TestAppContext) {
    let app = offline(Vec::new(), cx);
    let (chat, cx) = window(&app, cx);
    let draft = tab_state(&chat, cx).1.unwrap();
    cx.simulate_input("a");
    cx.simulate_keystrokes("backspace");
    assert_eq!(field(&chat, cx), "");

    arrives(&app, cx);

    draft_stayed(&chat, draft, cx);
}

#[gpui::test]
fn a_draft_being_dictated_into_stays(cx: &mut TestAppContext) {
    let app = offline(Vec::new(), cx);
    let dictation = cx.update(|cx| crate::state::dictation::offline(&app, cx));
    let (chat, cx) = window(&app, cx);
    let draft = tab_state(&chat, cx).1.unwrap();
    let owner = cx.update(|_, cx| chat.read(cx).composer().unwrap().entity_id());
    cx.update(|_, cx| {
        dictation.update(cx, |dictation, cx| {
            dictation.stage(Phase::Starting, Some(owner), None, cx);
        });
    });
    cx.run_until_parked();

    arrives(&app, cx);

    draft_stayed(&chat, draft, cx);
}

#[gpui::test]
fn a_refused_command_comes_back_to_its_draft_tab(cx: &mut TestAppContext) {
    FakeDaemon::allow(cx);
    let (release, hold) = gate();
    let fake = fake(Vec::new(), move |request| {
        (request["type"] == "terminal" && request["request"] == "start").then(|| {
            hold();
            json!({"err": {"code": "no_live_workspace"}})
        })
    });
    let (app, _runtime) = connected(&fake, 0, cx);
    let (chat, cx) = window(&app, cx);
    let draft = tab_state(&chat, cx).1.unwrap();
    cx.simulate_input("!ls");
    cx.simulate_keystrokes("enter");
    assert_eq!(field(&chat, cx), "");

    arrives(&app, cx);
    draft_stayed(&chat, draft, cx);

    drop(release);
    settle(cx, |cx| field(&chat, cx) == "!ls");
    draft_stayed(&chat, draft, cx);
}

#[gpui::test]
fn a_refused_close_of_the_last_tab_leaves_no_new_draft(cx: &mut TestAppContext) {
    let app = offline(vec![session(1, SessionState::Idle, 0)], cx);
    let (chat, cx) = window(&app, cx);
    let kept = TabKey::Session(session_id(1));
    let tabs = tabs(&chat, cx);

    cx.update(|_, cx| tabs.update(cx, |tabs, cx| tabs.close(kept, cx)));
    run(&chat, ChatTabCommand::FocusComposer, cx);

    let (order, active, _) = tab_state(&chat, cx);
    assert_eq!((order, active), (vec![kept], Some(kept)));
}
