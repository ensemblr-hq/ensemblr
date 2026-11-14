//! The composer's keys and its drawing (phase 8, part C): Enter by the send
//! key, a token taken whole, the tray a delete never reaches, Escape on the
//! popup first, a keystroke that draws the composer alone, and saved
//! summaries offered by what the field holds now.

use std::cell::Cell;
use std::path::PathBuf;
use std::rc::Rc;

use ensemblr_client::{
    LeaseView, MachineApp, MachineView, OrphanedRef, SavedSummary, SessionDetail, SessionState,
    SyncOverview, SyncStatus, TerminalInfo, WorkspaceSyncView,
};
use ensemblr_core::MachineId;
use ensemblr_core::attachment::{Attachment, AttachmentKind};
use ensemblr_core::message::Message;
use ensemblr_core::terminal::{TerminalId, TerminalKind, TerminalState};
use gpui::{AppContext as _, Entity, Modifiers, TestAppContext, VisualTestContext, px};
use gpui_component::input::InlineToken;
use serde_json::json;

use crate::command::chat::ChatTabCommand;
use crate::model::chat::draft::Draft;
use crate::model::chat::{SendKey, TabKey};
use crate::model::sync::SyncModel;
use crate::state::app::AppState;
use crate::state::chat::timeline::SessionTimeline;
use crate::state::fake_daemon::FakeDaemon;
use crate::ui::chat::composer::ComposerView;
use crate::ui::chat::view::ChatTabsView;
use crate::ui::chat::view::tests::{
    connected, fake, field, offline, run, session, session_id, settle, tabs, window,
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

fn sync_model(lease: LeaseView, orphaned: Vec<OrphanedRef>) -> SyncModel {
    SyncModel {
        overview: Some(SyncOverview {
            status: SyncStatus::SignedOut,
            account: None,
            workspaces: vec![WorkspaceSyncView {
                workspace: crate::model::workspaces::testing::workspace_id(1),
                lease,
                orphaned,
                collaborators: Vec::new(),
                remote: None,
            }],
        }),
    }
}

#[gpui::test]
fn a_keystroke_renders_the_composer_and_not_the_timeline(cx: &mut TestAppContext) {
    let app = offline(vec![session(1, SessionState::Idle, 0)], cx);
    app.update(cx, |app, _| {
        *app.sync_mut() = sync_model(LeaseView::Free, Vec::new());
    });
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
    let banner = cx.update(|_, cx| view.read(cx).sync_banner().clone());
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
    let (composer_at, strip_at, banner_at) = cx.update(|_, cx| {
        (
            view.read(cx).renders(),
            strip.read(cx).renders(),
            banner.read(cx).renders(),
        )
    });
    assert!(banner_at > 0, "the sync banner never drew");

    cx.simulate_input("b");
    cx.run_until_parked();

    let (composer_now, strip_now, banner_now) = cx.update(|_, cx| {
        (
            view.read(cx).renders(),
            strip.read(cx).renders(),
            banner.read(cx).renders(),
        )
    });
    assert!(
        composer_now > composer_at,
        "the composer didn't draw the key"
    );
    assert_eq!(strip_now, strip_at, "the strip drew again");
    assert_eq!(banner_now, banner_at, "the sync banner drew again");
    assert_eq!(
        notified.get(),
        0,
        "the timeline or the app was told of a keystroke"
    );
    assert_eq!(draft(&app, &chat, cx).message.text, "ab");
}

#[gpui::test]
fn the_sync_banner_follows_lease_changes_and_dismisses_a_notice(cx: &mut TestAppContext) {
    const EXPECTED_TWO_LINE_HEIGHT: f32 = 56.;

    let app = offline(vec![session(1, SessionState::Idle, 0)], cx);
    let (chat, cx) = window(&app, cx);
    let banner = composer(&chat, cx).read_with(cx, |view, _| view.sync_banner().clone());
    cx.run_until_parked();
    assert!(!banner.read_with(cx, |banner, _| banner.is_visible()));

    cx.update(|_, cx| {
        app.update(cx, |app, cx| {
            *app.sync_mut() = sync_model(LeaseView::Free, Vec::new());
            cx.notify();
        });
    });
    cx.run_until_parked();
    assert!(banner.read_with(cx, |banner, _| banner.is_visible()));
    assert!(banner.read_with(cx, |banner, _| banner.renders()) > 0);
    assert_eq!(
        cx.debug_bounds("sync-banner-view").unwrap().size.height,
        px(EXPECTED_TWO_LINE_HEIGHT)
    );

    let machine = MachineView {
        id: MachineId::from_uuid(uuid::Uuid::from_u128(7)),
        name: "other".to_owned(),
        app: MachineApp::Ensemblr,
        email: None,
    };
    let orphaned = OrphanedRef {
        name: "refs/ensemblr/orphaned/test".to_owned(),
        machine,
        at: 1,
    };
    cx.update(|_, cx| {
        app.update(cx, |app, cx| {
            *app.sync_mut() = sync_model(LeaseView::Free, vec![orphaned]);
            cx.notify();
        });
    });
    cx.run_until_parked();
    let dismiss = cx.debug_bounds("sync-orphaned-dismiss").unwrap();
    cx.simulate_click(dismiss.center(), Modifiers::none());
    cx.run_until_parked();

    assert!(banner.read_with(cx, |banner, _| banner.is_visible()));
    assert!(cx.debug_bounds("sync-orphaned-dismiss").is_none());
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

/// The Dock Shell the fake starts for a `!`.
const SHELL: &str = "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d6e";

/// The fake's answer to a terminal start: the Shell [`SHELL`] started.
fn shell_started() -> serde_json::Value {
    let info = serde_json::to_value(TerminalInfo {
        id: SHELL.parse().unwrap(),
        kind: TerminalKind::Shell { ordinal: 2 },
        state: TerminalState::Running,
        title: None,
        prompt: None,
        port: None,
        restored: false,
        command: None,
    })
    .unwrap();
    json!({"ok": {"type": "terminal", "answer": "started", "info": info}})
}

#[gpui::test]
fn a_bang_starts_a_dock_shell_then_sends_the_session_its_terminal(cx: &mut TestAppContext) {
    FakeDaemon::allow(cx);
    let terminal: TerminalId = SHELL.parse().unwrap();
    let sessions = vec![session(5, SessionState::Idle, 0)];
    let fake = fake(sessions, move |request| match request["type"].as_str() {
        Some("terminal") => Some(shell_started()),
        Some("send_message") => Some(json!({"ok": {"type": "sent", "disposition": "start"}})),
        _ => None,
    });
    let (app, _runtime) = connected(&fake, 1, cx);
    let (chat, cx) = window(&app, cx);

    cx.simulate_input("!cargo test");
    assert!(
        cx.debug_bounds("composer-shell-cue").is_some(),
        "the cue shows"
    );
    cx.simulate_keystrokes("enter");
    settle(cx, |_| fake.requests("send_message").len() == 1);

    let start = &fake.requests("terminal")[0];
    assert_eq!(start["request"], "start");
    assert_eq!(
        start["start"],
        json!({"kind": "command", "line": "cargo test"})
    );
    let sent = &fake.requests("send_message")[0]["message"];
    assert_eq!(sent["text"], "cargo test");
    let attachment = &sent["tokens"][0]["attachment"];
    assert_eq!(attachment["kind"], "terminal");
    assert_eq!(attachment["path"], terminal.to_string());
    assert_eq!(attachment["name"], "cargo test");
    assert_eq!(field(&chat, cx), "");
}

#[gpui::test]
fn a_bang_reaches_its_session_though_the_tab_was_left_while_the_shell_started(
    cx: &mut TestAppContext,
) {
    FakeDaemon::allow(cx);
    let sessions = vec![session(5, SessionState::Idle, 0)];
    let fake = fake(sessions, |request| match request["type"].as_str() {
        Some("terminal") => {
            std::thread::sleep(std::time::Duration::from_millis(300));
            Some(shell_started())
        }
        Some("send_message") => Some(json!({"ok": {"type": "sent", "disposition": "start"}})),
        _ => None,
    });
    let (app, _runtime) = connected(&fake, 1, cx);
    let (chat, cx) = window(&app, cx);

    cx.simulate_input("!cargo test");
    cx.simulate_keystrokes("enter");
    run(&chat, ChatTabCommand::NewTab, cx);
    settle(cx, |_| fake.requests("send_message").len() == 1);

    let sent = &fake.requests("send_message")[0];
    assert_eq!(sent["session"], session_id(5).to_string());
    assert_eq!(sent["message"]["tokens"][0]["attachment"]["path"], SHELL);
}

/// A fake daemon whose Dock Shell start is refused after a pause.
fn refusing_shell() -> FakeDaemon {
    let sessions = vec![session(5, SessionState::Idle, 0)];
    fake(sessions, |request| {
        (request["type"] == "terminal").then(|| {
            std::thread::sleep(std::time::Duration::from_millis(300));
            json!({"err": {"code": "no_live_workspace"}})
        })
    })
}

/// What the shown composer's strip says.
fn said(chat: &Entity<ChatTabsView>, cx: &mut VisualTestContext) -> Option<String> {
    let view = composer(chat, cx);
    cx.update(|_, cx| {
        view.read(cx)
            .state()
            .read(cx)
            .problem()
            .map(ToString::to_string)
    })
}

#[gpui::test]
fn a_refused_bang_waits_for_the_left_tabs_next_composer_with_why(cx: &mut TestAppContext) {
    FakeDaemon::allow(cx);
    let fake = refusing_shell();
    let (app, _runtime) = connected(&fake, 1, cx);
    let (chat, cx) = window(&app, cx);

    cx.simulate_input("!cargo test");
    cx.simulate_keystrokes("enter");
    run(&chat, ChatTabCommand::NewTab, cx);
    settle(cx, |cx| {
        cx.update(|_, cx| {
            app.read(cx)
                .chat()
                .given_back
                .contains_key(&TabKey::Session(session_id(5)))
        })
    });
    run(&chat, ChatTabCommand::GoToTab(1), cx);

    assert_eq!(field(&chat, cx), "!cargo test");
    assert!(said(&chat, cx).is_some(), "the strip says why");
    assert_eq!(
        fake.requests("send_message"),
        Vec::<serde_json::Value>::new()
    );
}

#[gpui::test]
fn a_refused_bang_reaches_the_composer_showing_when_the_tab_was_left_and_reopened(
    cx: &mut TestAppContext,
) {
    FakeDaemon::allow(cx);
    let fake = refusing_shell();
    let (app, _runtime) = connected(&fake, 1, cx);
    let (chat, cx) = window(&app, cx);

    cx.simulate_input("!cargo test");
    cx.simulate_keystrokes("enter");
    run(&chat, ChatTabCommand::NewTab, cx);
    run(&chat, ChatTabCommand::GoToTab(1), cx);
    assert_eq!(field(&chat, cx), "", "the new composer starts empty");
    settle(cx, |cx| field(&chat, cx) == "!cargo test");

    assert!(said(&chat, cx).is_some(), "the strip says why");
    // The next edit keeps the command in the draft.
    cx.simulate_input(" --all");
    assert_eq!(draft(&app, &chat, cx).message.text, "!cargo test --all");
}

#[gpui::test]
fn a_refused_bang_returns_to_the_open_tabs_field_with_why(cx: &mut TestAppContext) {
    FakeDaemon::allow(cx);
    let fake = refusing_shell();
    let (app, _runtime) = connected(&fake, 1, cx);
    let (chat, cx) = window(&app, cx);

    cx.simulate_input("!cargo test");
    cx.simulate_keystrokes("enter");
    settle(cx, |cx| field(&chat, cx) == "!cargo test");

    assert!(said(&chat, cx).is_some(), "the strip says why");
    assert_eq!(draft(&app, &chat, cx).message.text, "!cargo test");
}

#[gpui::test]
fn a_bang_alone_is_not_sent_and_says_to_type_a_command(cx: &mut TestAppContext) {
    let app = offline(Vec::new(), cx);
    let (chat, cx) = window(&app, cx);

    cx.simulate_input("!");
    cx.simulate_keystrokes("enter");

    assert_eq!(field(&chat, cx), "!");
    let view = composer(&chat, cx);
    let said = cx.update(|_, cx| {
        view.read(cx)
            .state()
            .read(cx)
            .problem()
            .map(ToString::to_string)
    });
    assert_eq!(
        said.as_deref(),
        Some(crate::strings::chat::composer::SHELL_EMPTY)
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

#[test]
fn the_popup_never_reaches_past_the_top_of_the_chat_column() {
    use super::parts::popup_max;
    // Room enough: its full height.
    assert!((popup_max(900.) - 280.).abs() < f32::EPSILON);
    // A grown composer at the smallest window: it shrinks to fit, keeping
    // its margin.
    assert!((popup_max(200.) - 188.).abs() < f32::EPSILON);
    // Never under one row, whatever is left.
    assert!((popup_max(10.) - 34.).abs() < f32::EPSILON);
    // Not measured yet: as before.
    assert!((popup_max(0.) - 280.).abs() < f32::EPSILON);
}

#[gpui::test]
fn an_at_with_no_daemon_says_it_cant_search(cx: &mut TestAppContext) {
    let app = offline(Vec::new(), cx);
    let (chat, cx) = window(&app, cx);
    let view = composer(&chat, cx);

    cx.simulate_input("see @li");
    let items = cx.update(|_, cx| {
        view.read(cx)
            .state()
            .read(cx)
            .popup()
            .map(|popup| popup.items.clone())
    });
    assert_eq!(
        items,
        Some(vec![crate::state::chat::composer::PopupItem::Note(
            crate::strings::chat::composer::SEARCH_FAILED
        )])
    );
}

#[gpui::test]
fn a_popup_with_no_rows_yet_draws_no_frame(cx: &mut TestAppContext) {
    use crate::model::chat::composer::{Sigil, Trigger};
    use crate::state::chat::composer::Popup;
    let app = offline(Vec::new(), cx);
    let (chat, cx) = window(&app, cx);
    let view = composer(&chat, cx);
    let waiting = Popup {
        trigger: Trigger {
            sigil: Sigil::Files,
            at: 0,
            query: "li".to_owned(),
        },
        items: Vec::new(),
        selected: 0,
        index: None,
    };
    let drawn = cx.update(|_, cx| {
        view.update(cx, |view, cx| {
            view.state()
                .update(cx, |state, cx| state.show_popup(waiting, cx));
            view.popup(cx).is_some()
        })
    });
    assert!(!drawn, "an empty frame flashed while the search ran");
}

#[gpui::test]
fn the_model_control_opens_the_picker_where_a_level_is_picked(cx: &mut TestAppContext) {
    use ensemblr_core::catalogue::{Catalogue, ModelEntry, ProviderGroup};
    use ensemblr_core::{HarnessId, ThinkingLevel};
    let app = offline(Vec::new(), cx);
    let (chat, cx) = window(&app, cx);
    let view = composer(&chat, cx);
    let opus = ModelEntry {
        id: "opus".to_owned(),
        harness: HarnessId::ClaudeCode,
        provider: "anthropic".to_owned(),
        display_name: "Opus".to_owned(),
        levels: vec![ThinkingLevel::Low, ThinkingLevel::High],
        default_level: Some(ThinkingLevel::High),
        is_default: true,
        context_window: None,
    };
    cx.update(|_, cx| {
        let state = view.read(cx).state().clone();
        state.update(cx, |state, cx| {
            state.set_catalogue(Catalogue {
                groups: vec![ProviderGroup {
                    provider: "anthropic".to_owned(),
                    models: vec![opus],
                }],
            });
            cx.notify();
        });
    });
    cx.run_until_parked();

    let button =
        ensemblr_ui::probe::bounds("composer-picker-button").expect("the model control shows");
    cx.simulate_click(button.center(), Modifiers::none());
    cx.run_until_parked();
    let picker = cx
        .update(|_, cx| view.read(cx).picker().cloned())
        .expect("the control opened the picker");
    let (highlighted, level) = cx.update(|_, cx| {
        let picker = picker.read(cx);
        (picker.highlighted(), picker.highlighted_level())
    });
    assert_eq!(highlighted, Some(0), "the model the tab runs on");
    assert_eq!(level, Some(1), "its default level, High");

    // The levels column, Low, then pick: the picker closes.
    cx.simulate_keystrokes("right up enter");
    assert_eq!(draft(&app, &chat, cx).thinking, Some(ThinkingLevel::Low));
    assert!(cx.update(|_, cx| view.read(cx).picker().is_none()));
}

#[gpui::test]
fn a_draft_tab_runs_on_the_configured_model_and_level_until_it_picks_one(cx: &mut TestAppContext) {
    use ensemblr_core::catalogue::{Catalogue, ModelEntry, ProviderGroup};
    use ensemblr_core::config::spec::SettingId;
    use ensemblr_core::{HarnessId, ThinkingLevel};
    let app = offline(Vec::new(), cx);
    cx.update(|cx| crate::state::prefs::Prefs::offline(&app, cx));
    let (chat, cx) = window(&app, cx);
    let view = composer(&chat, cx);
    let state = cx.update(|_, cx| view.read(cx).state().clone());
    let entry = |id: &str, is_default| ModelEntry {
        id: id.to_owned(),
        harness: HarnessId::ClaudeCode,
        provider: "anthropic".to_owned(),
        display_name: id.to_owned(),
        levels: vec![
            ThinkingLevel::Low,
            ThinkingLevel::Medium,
            ThinkingLevel::High,
        ],
        default_level: Some(ThinkingLevel::Medium),
        is_default,
        context_window: None,
    };
    let (opus, sonnet) = (entry("opus", true), entry("sonnet", false));
    cx.update(|_, cx| {
        state.update(cx, |state, _| {
            state.set_catalogue(Catalogue {
                groups: vec![ProviderGroup {
                    provider: "anthropic".to_owned(),
                    models: vec![opus.clone(), sonnet],
                }],
            });
        });
    });
    let set = |id, value: &str, cx: &mut VisualTestContext| {
        cx.update(|_, cx| {
            let config = crate::state::prefs::Prefs::get(cx).unwrap().config.clone();
            config.update(cx, |config, cx| config.set(id, Some(json!(value)), cx));
        });
    };
    let shown = |cx: &mut VisualTestContext| cx.update(|_, cx| state.read(cx).model(cx));
    assert_eq!(
        shown(cx),
        (None, None),
        "the Harness's default, with no default configured"
    );

    set(SettingId::DefaultModel, "sonnet", cx);
    set(SettingId::DefaultThinkingLevel, "xhigh", cx);
    assert_eq!(
        shown(cx),
        (Some("sonnet".to_owned()), Some(ThinkingLevel::High)),
        "Settings' defaults, the level the closest the model takes"
    );

    set(SettingId::DefaultModel, "gone", cx);
    assert_eq!(
        shown(cx),
        (None, Some(ThinkingLevel::High)),
        "a default the catalogue doesn't list is passed over"
    );

    let pick = |level, cx: &mut VisualTestContext| {
        cx.update(|_, cx| state.update(cx, |state, cx| state.pick_model(&opus, level, cx)));
    };
    pick(None, cx);
    assert_eq!(
        draft(&app, &chat, cx).thinking,
        Some(ThinkingLevel::High),
        "a model picked with no level takes the configured one, not its own Medium"
    );

    pick(Some(ThinkingLevel::Low), cx);
    assert_eq!(
        shown(cx),
        (Some("opus".to_owned()), Some(ThinkingLevel::Low)),
        "the draft's pick wins"
    );
}

/// A model of `harness`, its default when `default`.
fn model(
    id: &str,
    harness: ensemblr_core::HarnessId,
    default: bool,
) -> ensemblr_core::catalogue::ModelEntry {
    ensemblr_core::catalogue::ModelEntry {
        id: id.to_owned(),
        harness,
        provider: id.to_owned(),
        display_name: id.to_owned(),
        levels: Vec::new(),
        default_level: None,
        is_default: default,
        context_window: None,
    }
}

#[gpui::test]
fn picking_another_harnesss_model_renames_both_headings_in_the_same_update(
    cx: &mut TestAppContext,
) {
    use ensemblr_core::HarnessId;
    use ensemblr_core::catalogue::{Catalogue, ProviderGroup};
    let app = offline(Vec::new(), cx);
    let (chat, cx) = window(&app, cx);
    let view = composer(&chat, cx);
    let state = cx.update(|_, cx| view.read(cx).state().clone());
    let sol = model("gpt-6.1-sol", HarnessId::Codex, true);
    // The composer's heading, and the one drawn while a card takes its place.
    let headings = |cx: &mut VisualTestContext| {
        cx.update(|_, cx| (state.read(cx).picked_harness(cx), chat.read(cx).picked()))
    };
    assert_eq!(
        headings(cx),
        (None, None),
        "nothing guessed before the catalogue"
    );

    cx.update(|_, cx| {
        state.update(cx, |state, cx| {
            state.set_catalogue(Catalogue {
                groups: vec![
                    ProviderGroup {
                        provider: "anthropic".to_owned(),
                        models: vec![model("opus", HarnessId::ClaudeCode, true)],
                    },
                    ProviderGroup {
                        provider: "openai".to_owned(),
                        models: vec![sol.clone()],
                    },
                ],
            });
            cx.notify();
        });
    });
    let default = Some(HarnessId::ClaudeCode);
    assert_eq!(
        headings(cx),
        (default, default),
        "the default model's Harness"
    );

    cx.update(|_, cx| state.update(cx, |state, cx| state.pick_model(&sol, None, cx)));
    let codex = Some(HarnessId::Codex);
    assert_eq!(headings(cx), (codex, codex));
}

#[gpui::test]
fn the_connectors_button_shows_before_its_list_and_counts_once_the_list_arrives(
    cx: &mut TestAppContext,
) {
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

    assert!(
        ensemblr_ui::probe::bounds("composer-connectors").is_some(),
        "the footer has no Connectors button before the daemon lists them"
    );
    let before = cx.update(|_, cx| view.read(cx).connectors().map(|c| (c.listed, c.count())));
    assert_eq!(before, Some((false, 0)));

    let detail = SessionDetail {
        mcp_servers: Some(vec![ensemblr_client::McpServerInfo::named(
            "notes",
            "connected",
        )]),
        ..SessionDetail::default()
    };
    cx.update(|_, cx| timeline.update(cx, |timeline, cx| timeline.set_detail(detail, cx)));
    cx.run_until_parked();

    let after = cx.update(|_, cx| view.read(cx).connectors().map(|c| (c.listed, c.count())));
    assert_eq!(
        after,
        Some((true, 1)),
        "the list that arrived later redrew nothing"
    );
    assert!(ensemblr_ui::probe::bounds("composer-connectors").is_some());
}

#[gpui::test]
fn every_sessions_footer_has_the_connectors_button(cx: &mut TestAppContext) {
    use ensemblr_core::HarnessId;
    let cases = [
        (SessionState::Starting, HarnessId::ClaudeCode, None),
        (SessionState::Idle, HarnessId::ClaudeCode, Some(Vec::new())),
        (
            SessionState::Running,
            HarnessId::ClaudeCode,
            Some(Vec::new()),
        ),
        // Codex's settings can't change, but the panel still shows them.
        (SessionState::Idle, HarnessId::Codex, Some(Vec::new())),
    ];
    for (state, harness, servers) in cases {
        ensemblr_ui::probe::clear();
        let summary = ensemblr_client::SessionSummary {
            harness,
            ..session(1, state, 0)
        };
        let app = offline(vec![summary], cx);
        let (chat, cx) = window(&app, cx);
        let tabs = tabs(&chat, cx);
        let detail = SessionDetail {
            mcp_servers: servers,
            ..SessionDetail::default()
        };
        let timeline = cx.new(|_| {
            SessionTimeline::with_rows(session_id(1), Vec::new(), Vec::new(), Some(detail))
        });
        cx.update(|_, cx| tabs.update(cx, |tabs, cx| tabs.show_timeline(timeline, cx)));
        cx.run_until_parked();

        assert!(
            ensemblr_ui::probe::bounds("composer-connectors").is_some(),
            "no Connectors button for {harness:?} {state:?}"
        );
    }
}

/// A saved summary of another chat of Workspace 1.
fn parser_summary() -> SavedSummary {
    SavedSummary {
        session: Some(session_id(9)),
        title: "Fixed the parser".to_owned(),
        captured_at: 1_000,
        path: PathBuf::from(".context/summaries/parser.md"),
    }
}

/// A fake daemon that lists `summary` as the Workspace's one saved
/// summary, and stores it as the Workspace file it is.
fn summaries_fake(summary: &SavedSummary) -> FakeDaemon {
    let listed = serde_json::to_value(vec![summary.clone()]).unwrap();
    let attachment = serde_json::to_value(Attachment {
        kind: AttachmentKind::File,
        name: "parser.md".to_owned(),
        path: summary.path.clone(),
        bytes: 120,
        preview: None,
    })
    .unwrap();
    fake(Vec::new(), move |request| {
        match request["chat_tab"].as_str() {
            Some("list_summaries") => Some(json!({"ok": {
                "type": "chat_tab", "chat_tab": "summaries", "summaries": listed.clone(),
            }})),
            Some("store_attachment") => Some(json!({"ok": {
                "type": "chat_tab", "chat_tab": "attached", "attachment": attachment.clone(),
            }})),
            _ => None,
        }
    })
}

#[gpui::test]
fn a_summary_deleted_from_the_field_is_offered_again(cx: &mut TestAppContext) {
    FakeDaemon::allow(cx);
    let summary = parser_summary();
    let fake = summaries_fake(&summary);
    let (app, _runtime) = connected(&fake, 0, cx);
    let (chat, cx) = window(&app, cx);
    let view = composer(&chat, cx);
    let state = cx.update(|_, cx| view.read(cx).state().clone());
    let offered =
        |cx: &mut VisualTestContext| cx.update(|_, cx| state.read(cx).summary_choices(cx));
    settle(cx, |cx| offered(cx) == [summary.clone()]);

    cx.update(|_, cx| state.update(cx, |state, cx| state.attach_summary(&summary, cx)));
    settle(cx, |cx| draft(&app, &chat, cx).message.tokens.len() == 1);
    let while_attached = offered(cx);
    // The space after the token, then the token whole.
    cx.simulate_keystrokes("backspace backspace");
    cx.run_until_parked();

    assert!(while_attached.is_empty(), "offered while in the field");
    assert_eq!(field(&chat, cx), "");
    assert_eq!(offered(cx), [summary]);
}

#[gpui::test]
fn a_summary_clicked_twice_before_it_is_stored_is_attached_once(cx: &mut TestAppContext) {
    FakeDaemon::allow(cx);
    let summary = parser_summary();
    let fake = summaries_fake(&summary);
    let (app, _runtime) = connected(&fake, 0, cx);
    let (chat, cx) = window(&app, cx);
    let view = composer(&chat, cx);
    let state = cx.update(|_, cx| view.read(cx).state().clone());
    settle(cx, |cx| {
        cx.update(|_, cx| !state.read(cx).summary_choices(cx).is_empty())
    });

    // Two clicks, nothing run between them: the first store can't answer.
    cx.update(|_, cx| state.update(cx, |state, cx| state.attach_summary(&summary, cx)));
    cx.update(|_, cx| state.update(cx, |state, cx| state.attach_summary(&summary, cx)));
    settle(cx, |cx| draft(&app, &chat, cx).message.tokens.len() == 1);

    let tokens = cx.update(|_, cx| view.read(cx).input().read(cx).tokens().len());
    let stored = fake
        .requests("chat_tab")
        .into_iter()
        .filter(|request| request["chat_tab"] == "store_attachment")
        .count();
    assert_eq!(tokens, 1, "one token in the field");
    assert_eq!(stored, 1, "one store asked for");
}
