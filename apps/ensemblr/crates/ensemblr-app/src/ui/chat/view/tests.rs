//! The chat tabs against a fake daemon or none (phase 8, part C): what
//! reaches the daemon when the user sends, steers, queues, closes and
//! reads, and what the tabs keep meanwhile.

mod close;
mod connectors;
mod create_from;
mod drag;
mod queue;
mod sub_agent;
mod switch;

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use ensemblr_client::{SessionState, SessionSummary, WorkspacesEvent};
use ensemblr_core::followup::FollowUp;
use ensemblr_core::paths::Places;
use ensemblr_core::{HarnessId, SessionId};
use gpui::{AppContext as _, Entity, Focusable as _, TestAppContext, VisualTestContext};
use serde_json::{Value, json};

use super::ChatTabsView;
use crate::command::chat::ChatTabCommand;
use crate::model::View;
use crate::model::chat::TabKey;
use crate::model::chat::echo::EchoState;
use crate::model::chat::failure::Recovery;
use crate::model::chat::timeline::Row;
use crate::model::workspaces::testing::{project, workspace, workspace_id};
use crate::runtime::{self, Io};
use crate::state::app::{AppState, Feed};
use crate::state::chat::tabs::{TabsEvent, TabsModel};
use crate::state::fake_daemon::{FakeDaemon, done, gate, wait_until};
use crate::state::layout::Layout;
use crate::state::review::{KeepPreview, Preview, ReviewState};
use crate::strings::chat::tabs as words;

/// Session `n` of Workspace 1.
pub(crate) fn session_id(n: u128) -> SessionId {
    SessionId::from_uuid(uuid::Uuid::from_u128(
        0x0195_0000_0000_7000_8000_0000_0000_0000 + n,
    ))
}

/// Session `n` of Workspace 1, in `state` with `unread` entries.
pub(crate) fn session(n: u128, state: SessionState, unread: u32) -> SessionSummary {
    SessionSummary {
        unread,
        name: Some(format!("Session {n}")),
        rank: format!("{n:0>3}"),
        ..SessionSummary::new(
            session_id(n),
            workspace_id(1),
            HarnessId::ClaudeCode,
            None,
            state,
        )
    }
}

/// The state with Workspace 1 of two selected, `sessions` in it, no
/// daemon.
pub(crate) fn offline(sessions: Vec<SessionSummary>, cx: &mut TestAppContext) -> Entity<AppState> {
    cx.update(ensemblr_ui::theme::init);
    let mut app = AppState::offline();
    app.fold(Feed::Event(WorkspacesEvent::Resubscribed {
        projects: vec![project(1, "ensemblr")],
        workspaces: vec![workspace(1, 1, "One"), workspace(2, 1, "Two")],
        sessions,
        harnesses: Vec::new(),
    }));
    cx.new(|_| app.selecting(workspace_id(1)))
}

/// The state connected to `fake`, which starts from Workspace 1 and
/// `sessions`, with Workspace 1 selected; the runtime the client runs on.
pub(crate) fn connected(
    fake: &FakeDaemon,
    sessions: usize,
    cx: &mut TestAppContext,
) -> (Entity<AppState>, tokio::runtime::Runtime) {
    cx.update(ensemblr_ui::theme::init);
    let runtime = runtime::start().unwrap();
    let io = Io::new(runtime.handle().clone());
    let dir = std::env::temp_dir().join("ensemblr-app-test-chat-places");
    let places = Places {
        root: dir.join("root"),
        config_dir: dir.join("config"),
        data_dir: dir.join("data"),
        socket: fake.socket().to_path_buf(),
    };
    let app = cx.new(|cx| AppState::connect(&io, places, cx));
    wait_until(cx, |cx| {
        app.read_with(cx, |app, _| {
            app.store().sessions.len() == sessions && app.store().workspaces().count() == 1
        })
    });
    app.update(cx, |app, cx| app.select(workspace_id(1), cx));
    (app, runtime)
}

/// A fake daemon that starts from Workspace 1 and `sessions`, and answers
/// everything else with `respond`.
pub(crate) fn fake(
    sessions: Vec<SessionSummary>,
    respond: impl Fn(&Value) -> Option<Value> + Send + Sync + 'static,
) -> FakeDaemon {
    let workspaces = json!([serde_json::to_value(workspace(1, 1, "One")).unwrap()]);
    let projects = json!([serde_json::to_value(project(1, "ensemblr")).unwrap()]);
    let sessions = serde_json::to_value(sessions).unwrap();
    FakeDaemon::start(move |request| match request["type"].as_str() {
        Some("subscribe_workspaces") => json!({"ok": {
            "type": "workspaces_subscribed",
            "projects": projects,
            "workspaces": workspaces,
            "sessions": sessions,
            "harnesses": [],
        }}),
        _ => respond(request).unwrap_or_else(done),
    })
}

/// The chat tabs of `app` in a window of their own.
pub(crate) fn window<'a>(
    app: &Entity<AppState>,
    cx: &'a mut TestAppContext,
) -> (Entity<ChatTabsView>, &'a mut VisualTestContext) {
    let app = app.clone();
    let made: Rc<RefCell<Option<Entity<ChatTabsView>>>> = Rc::default();
    let kept = Rc::clone(&made);
    // Under gpui-component's root, as in the Main window, for the toasts.
    let (_, cx) = cx.add_window_view(move |window, cx| {
        let layout = cx.new(|_| Layout::in_memory());
        let chat = cx.new(|cx| ChatTabsView::new(app, &layout, cx));
        *kept.borrow_mut() = Some(chat.clone());
        gpui::base::Root::new(chat, window, cx)
    });
    cx.run_until_parked();
    let chat = made.borrow_mut().take().unwrap();
    // The composer takes the keyboard as Focus Composer (⌘L) gives it.
    run(&chat, ChatTabCommand::FocusComposer, cx);
    (chat, cx)
}

/// The shown Workspace's tabs.
pub(crate) fn tabs(chat: &Entity<ChatTabsView>, cx: &mut VisualTestContext) -> Entity<TabsModel> {
    cx.update(|_, cx| chat.read(cx).current().cloned()).unwrap()
}

/// Runs `command` as its key would.
pub(crate) fn run(
    chat: &Entity<ChatTabsView>,
    command: ChatTabCommand,
    cx: &mut VisualTestContext,
) {
    cx.update(|window, cx| chat.update(cx, |chat, cx| chat.run(command, window, cx)));
    cx.run_until_parked();
}

/// Says yes to the red question on top, as the keyboard does: Cancel has the
/// focus, so Tab to its button, then Enter, down and up.
pub(crate) fn press_danger(cx: &mut VisualTestContext) {
    let keystroke = gpui::Keystroke::parse("enter").expect("enter parses");
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx.simulate_keystrokes("tab");
    cx.simulate_event(gpui::KeyDownEvent {
        keystroke: keystroke.clone(),
        is_held: false,
        prefer_character_input: false,
    });
    cx.simulate_event(gpui::KeyUpEvent { keystroke });
}

/// What the composer's field holds.
pub(crate) fn field(chat: &Entity<ChatTabsView>, cx: &mut VisualTestContext) -> String {
    cx.update(|_, cx| {
        chat.read(cx)
            .composer()
            .map(|composer| composer.read(cx).input().read(cx).value().to_string())
            .unwrap_or_default()
    })
}

/// Runs the window until `done` holds, as the fake answers in real time.
pub(crate) fn settle(
    cx: &mut VisualTestContext,
    mut done: impl FnMut(&mut VisualTestContext) -> bool,
) {
    let started = std::time::Instant::now();
    loop {
        cx.run_until_parked();
        if done(cx) {
            return;
        }
        assert!(
            started.elapsed() < Duration::from_secs(10),
            "the window never got there"
        );
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[gpui::test]
fn a_draft_survives_switching_tabs(cx: &mut TestAppContext) {
    let app = offline(Vec::new(), cx);
    let (chat, cx) = window(&app, cx);
    cx.simulate_input("first draft");
    run(&chat, ChatTabCommand::NewTab, cx);
    assert_eq!(field(&chat, cx), "");
    cx.simulate_input("second");

    run(&chat, ChatTabCommand::GoToTab(1), cx);
    assert_eq!(field(&chat, cx), "first draft");
    run(&chat, ChatTabCommand::GoToLastTab, cx);
    assert_eq!(field(&chat, cx), "second");
    let tabs = tabs(&chat, cx);
    assert_eq!(cx.update(|_, cx| tabs.read(cx).order().len()), 2);
}

#[gpui::test]
fn send_now_steers_and_queue_queues_whatever_the_setting(cx: &mut TestAppContext) {
    FakeDaemon::allow(cx);
    let sessions = vec![session(5, SessionState::Running, 0)];
    let fake = fake(sessions, |request| {
        (request["type"] == "send_message").then(|| {
            let disposition = if request["how"] == "queue" {
                "queue"
            } else {
                "steer"
            };
            json!({"ok": {"type": "sent", "disposition": disposition}})
        })
    });
    let (app, _runtime) = connected(&fake, 1, cx);
    let (chat, cx) = window(&app, cx);

    let set = |follow_up, cx: &mut VisualTestContext| {
        cx.update(|_, cx| {
            app.update(cx, |app, cx| {
                app.chat_mut().preferences.follow_up = follow_up;
                cx.notify();
            });
        });
    };
    let steered = ("steer this".to_owned(), EchoState::Sending);
    let queued = ("queue that".to_owned(), EchoState::Queued);
    set(FollowUp::Queue, cx);
    cx.simulate_input("steer this");
    run(&chat, ChatTabCommand::SendNow, cx);
    settle(cx, |cx| echoes(&app, &chat, cx).first() == Some(&steered));
    set(FollowUp::Steer, cx);
    cx.simulate_input("queue that");
    run(&chat, ChatTabCommand::Queue, cx);
    settle(cx, |cx| echoes(&app, &chat, cx).last() == Some(&queued));
    // Steered in, it shows on its way; queued, only the strip shows it.
    assert_eq!(pending(&chat, cx), ["steer this"]);

    let requests = fake.requests("send_message");
    let how = |at: usize| {
        (
            requests[at]["how"].as_str(),
            requests[at]["message"]["text"].as_str(),
        )
    };
    assert_eq!(how(0), (Some("steer"), Some("steer this")));
    assert_eq!(how(1), (Some("queue"), Some("queue that")));
    assert_eq!(requests[0]["session"], json!(session_id(5)));
    assert_eq!(field(&chat, cx), "");
}

/// The open tab's echoes: each one's text and state.
fn echoes(
    app: &Entity<AppState>,
    chat: &Entity<ChatTabsView>,
    cx: &mut VisualTestContext,
) -> Vec<(String, EchoState)> {
    let tabs = tabs(chat, cx);
    cx.update(|_, cx| {
        let open = tabs.read(cx).active().unwrap();
        app.read(cx)
            .chat()
            .echoes_of(open)
            .iter()
            .map(|echo| (echo.message.text.clone(), echo.state.clone()))
            .collect()
    })
}

/// The prompts on their way the open tab's timeline shows, in order.
fn pending(chat: &Entity<ChatTabsView>, cx: &mut VisualTestContext) -> Vec<String> {
    let tabs = tabs(chat, cx);
    cx.update(|_, cx| {
        let Some(timeline) = tabs.read(cx).timeline() else {
            return Vec::new();
        };
        timeline
            .read(cx)
            .rows()
            .iter()
            .filter_map(|row| match row {
                Row::Pending { message, .. } => Some(message.text.clone()),
                _ => None,
            })
            .collect()
    })
}

/// The open tab's timeline's last row, as a prompt on its way shows it.
fn last_pending(chat: &Entity<ChatTabsView>, cx: &mut VisualTestContext) -> Option<String> {
    let tabs = tabs(chat, cx);
    cx.update(|_, cx| {
        let timeline = tabs.read(cx).timeline()?.read(cx);
        match timeline.rows().last()? {
            Row::Pending { message, .. } => Some(message.text.clone()),
            _ => None,
        }
    })
}

/// The prompt shows, on its way, while the daemon hasn't answered, and goes
/// under the echo's id, which the recorded prompt carries back.
#[gpui::test]
fn a_sent_prompt_shows_in_the_timeline_in_the_same_update(cx: &mut TestAppContext) {
    FakeDaemon::allow(cx);
    let sessions = vec![session(5, SessionState::Idle, 0)];
    let (_release, hold) = gate();
    let fake = fake(sessions, move |request| {
        (request["type"] == "send_message").then(|| {
            hold();
            json!({"ok": {"type": "sent", "disposition": "start"}})
        })
    });
    let (app, _runtime) = connected(&fake, 1, cx);
    let (chat, cx) = window(&app, cx);
    cx.simulate_input("fix the band");
    cx.simulate_keystrokes("enter");
    assert_eq!(last_pending(&chat, cx).as_deref(), Some("fix the band"));
    assert_eq!(
        echoes(&app, &chat, cx),
        [("fix the band".to_owned(), EchoState::Sending)]
    );
    settle(cx, |_| fake.requests("send_message").len() == 1);
    let tabs = tabs(&chat, cx);
    let sent_as = cx.update(|_, cx| {
        let open = tabs.read(cx).active().unwrap();
        app.read(cx).chat().echoes_of(open)[0].prompt_id
    });
    assert_eq!(
        fake.requests("send_message")[0]["prompt_id"],
        serde_json::to_value(sent_as).unwrap()
    );
}

/// A draft tab's first prompt shows before its Session exists, and Edit
/// prompt puts a refused one back in the draft, its row gone.
#[gpui::test]
fn a_first_prompt_shows_at_once_and_a_refused_one_says_why_with_edit(cx: &mut TestAppContext) {
    FakeDaemon::allow(cx);
    let (release, hold) = gate();
    let fake = fake(Vec::new(), move |request| {
        (request["type"] == "start_session").then(|| {
            hold();
            json!({"err": {"code": "no_live_workspace"}})
        })
    });
    let (app, _runtime) = connected(&fake, 0, cx);
    let (chat, cx) = window(&app, cx);
    cx.simulate_input("keep me");
    cx.simulate_keystrokes("enter");
    assert_eq!(last_pending(&chat, cx).as_deref(), Some("keep me"));
    drop(release);

    settle(cx, |cx| {
        matches!(
            echoes(&app, &chat, cx).first(),
            Some((_, EchoState::Failed(_)))
        )
    });
    assert_eq!(
        fake.requests("start_session")[0]["prompt"]["text"],
        "keep me"
    );
    assert!(
        fake.requests("start_session")[0]["prompt_id"].is_string(),
        "the first prompt goes under an id too"
    );
    assert_eq!(field(&chat, cx), "", "the timeline holds it, not the field");
    assert_eq!(last_pending(&chat, cx).as_deref(), Some("keep me"));

    let echo = cx.update(|_, cx| app.read(cx).chat().next_echo);
    let composer = cx.update(|_, cx| chat.read(cx).composer().unwrap().read(cx).state().clone());
    cx.update(|_, cx| {
        composer.update(cx, |composer, cx| {
            composer.recover_echo(Recovery::EditPrompt, echo, cx);
        });
    });
    settle(cx, |cx| field(&chat, cx) == "keep me");
    assert_eq!(echoes(&app, &chat, cx), []);
    assert_eq!(last_pending(&chat, cx), None);
}

/// Whether the app told `fake` that Session `number` was read, at least once.
/// It can say so again before the fake's unread count changes, which does no
/// harm, so these tests never count the requests.
fn reads(fake: &FakeDaemon, number: u128) -> bool {
    let session = json!(session_id(number));
    fake.requests("mark_read")
        .iter()
        .any(|read| read["session"] == session)
}

#[gpui::test]
fn unread_clears_only_when_the_tab_is_seen(cx: &mut TestAppContext) {
    FakeDaemon::allow(cx);
    let sessions = vec![
        session(5, SessionState::Idle, 3),
        session(6, SessionState::Idle, 2),
    ];
    let fake = fake(sessions, |_| None);
    let (app, _runtime) = connected(&fake, 2, cx);
    let (chat, cx) = window(&app, cx);
    let tabs = tabs(&chat, cx);
    let open = cx.update(|_, cx| tabs.read(cx).active());
    assert_eq!(open, Some(TabKey::Session(session_id(5))));
    std::thread::sleep(Duration::from_millis(50));
    cx.run_until_parked();
    assert!(
        fake.requests("mark_read").is_empty(),
        "read while the window isn't the one the user is in"
    );

    cx.update(|window, _| window.activate_window());
    settle(cx, |_| reads(&fake, 5));
    assert!(!reads(&fake, 6), "read before its tab was the open one");

    run(&chat, ChatTabCommand::NextTab, cx);
    settle(cx, |_| reads(&fake, 6));
}

#[gpui::test]
fn a_workspace_first_shown_in_the_active_window_clears_its_unread(cx: &mut TestAppContext) {
    FakeDaemon::allow(cx);
    let fake = fake(vec![session(5, SessionState::Idle, 0)], |_| None);
    let (app, _runtime) = connected(&fake, 1, cx);
    let (_chat, cx) = window(&app, cx);
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
    let mut other = session(7, SessionState::Idle, 2);
    other.workspace = workspace_id(2);
    feed(
        &app,
        Feed::Event(WorkspacesEvent::SessionsChanged(vec![other])),
        cx,
    );
    feed(
        &app,
        Feed::Event(WorkspacesEvent::WorkspaceChanged(workspace(2, 1, "Two"))),
        cx,
    );

    cx.update(|_, cx| app.update(cx, |app, cx| app.select(workspace_id(2), cx)));

    settle(cx, |_| reads(&fake, 7));
}

#[gpui::test]
fn renaming_an_unnamed_tab_and_leaving_it_saves_no_name(cx: &mut TestAppContext) {
    FakeDaemon::allow(cx);
    let mut unnamed = session(5, SessionState::Idle, 0);
    unnamed.name = None;
    let fake = fake(vec![unnamed], |_| None);
    let (app, _runtime) = connected(&fake, 1, cx);
    let (chat, cx) = window(&app, cx);
    let strip = cx.update(|_, cx| chat.read(cx).strip().cloned()).unwrap();
    cx.update(|window, cx| {
        strip.update(cx, |strip, cx| {
            strip.start_rename(session_id(5), window, cx);
        });
    });
    cx.run_until_parked();

    cx.simulate_keystrokes("enter");
    let tabs = tabs(&chat, cx);
    cx.update(|_, cx| tabs.update(cx, |tabs, cx| tabs.rename(session_id(5), "Parser", cx)));

    settle(cx, |_| !fake.requests("rename_session").is_empty());
    let renames = fake.requests("rename_session");
    assert_eq!(renames.len(), 1, "{renames:?}");
    assert_eq!(renames[0]["name"], json!("Parser"));
}

#[gpui::test]
fn a_tab_left_lets_its_timeline_go(cx: &mut TestAppContext) {
    FakeDaemon::allow(cx);
    let sessions = vec![
        session(5, SessionState::Idle, 0),
        session(6, SessionState::Idle, 0),
    ];
    let fake = fake(sessions, |_| None);
    let (app, _runtime) = connected(&fake, 2, cx);
    let (chat, cx) = window(&app, cx);
    let tabs = tabs(&chat, cx);
    let first = cx
        .update(|_, cx| tabs.read(cx).timeline().map(Entity::downgrade))
        .unwrap();
    run(&chat, ChatTabCommand::NextTab, cx);
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    assert!(
        first.upgrade().is_none(),
        "the left tab's timeline lives on"
    );
}

#[gpui::test]
fn the_board_covers_the_tabs_so_nothing_is_read_behind_it(cx: &mut TestAppContext) {
    FakeDaemon::allow(cx);
    let fake = fake(vec![session(5, SessionState::Idle, 3)], |_| None);
    let (app, _runtime) = connected(&fake, 1, cx);
    let (chat, cx) = window(&app, cx);
    let tabs = tabs(&chat, cx);
    cx.update(|_, cx| app.update(cx, |app, cx| app.show(View::Board, cx)));
    cx.update(|window, _| window.activate_window());
    std::thread::sleep(Duration::from_millis(50));
    cx.run_until_parked();
    assert!(
        fake.requests("mark_read").is_empty(),
        "read while the Board covered the tab"
    );
    let open = cx
        .update(|_, cx| tabs.read(cx).timeline().cloned())
        .unwrap();
    assert!(cx.update(|_, cx| open.read(cx).is_suspended()));

    cx.update(|_, cx| app.update(cx, |app, cx| app.show(View::Workspace, cx)));
    settle(cx, |_| reads(&fake, 5));
    assert!(!cx.update(|_, cx| open.read(cx).is_suspended()));
}

#[gpui::test]
fn closing_a_tab_says_how_many_queued_messages_it_dropped(cx: &mut TestAppContext) {
    FakeDaemon::allow(cx);
    let sessions = vec![session(5, SessionState::Running, 0)];
    let fake = fake(sessions, |request| {
        (request["type"] == "close_session")
            .then(|| json!({"ok": {"type": "closed", "dropped": 2}}))
    });
    let (app, _runtime) = connected(&fake, 1, cx);
    let (chat, cx) = window(&app, cx);
    let tabs = tabs(&chat, cx);
    let told: Rc<RefCell<Vec<String>>> = Rc::default();
    let heard = Rc::clone(&told);
    cx.update(|_, cx| {
        cx.subscribe(&tabs, move |_, event: &TabsEvent, _| {
            let (TabsEvent::Told(text) | TabsEvent::Failed(text)) = event;
            heard.borrow_mut().push(text.to_string());
        })
        .detach();
    });

    // A turn runs: Close Tab asks first, and closes nothing yet.
    run(&chat, ChatTabCommand::CloseTab, cx);
    cx.run_until_parked();
    assert!(cx.update(gpui_component::WindowExt::has_active_dialog));
    assert_eq!(fake.requests("close_session").len(), 0);

    press_danger(cx);
    settle(cx, |_| !told.borrow().is_empty());

    assert_eq!(told.borrow().as_slice(), [words::dropped(2)]);
    assert_eq!(
        fake.requests("close_session")[0]["session"],
        json!(session_id(5))
    );
    // A Workspace always shows a composer: a draft tab took its place.
    let (order, active) =
        cx.update(|_, cx| (tabs.read(cx).order().to_vec(), tabs.read(cx).active()));
    assert!(matches!(active, Some(TabKey::Draft(_))), "{active:?}");
    assert_eq!(order.len(), 1);
}

/// What the code surface in front shows, after a draw.
fn surface_title(chat: &Entity<ChatTabsView>, cx: &mut VisualTestContext) -> Option<String> {
    cx.update(|window, cx| {
        chat.update(cx, |chat, cx| chat.build_views(window, cx));
        let surface = chat.read(cx).surface()?;
        Some(surface.read(cx).doc().read(cx).title())
    })
}

#[gpui::test]
fn two_kept_previews_of_one_path_are_told_apart_by_the_childs_name(cx: &mut TestAppContext) {
    let app = offline(Vec::new(), cx);
    let child = |n: u128, name: &str| ensemblr_client::WorktreeSummary {
        id: ensemblr_core::WorktreeId::from_uuid(uuid::Uuid::from_u128(n)),
        name: ensemblr_core::WorktreeName::new(name).unwrap(),
        branch: ensemblr_core::BranchName::new(format!("you/alpha--{name}")).unwrap(),
        state: ensemblr_core::WorktreeState::Live,
        ahead: None,
        behind: None,
        dirty: None,
        sessions: 0,
        working: 0,
        path: None,
    };
    let children = [child(1, "parser"), child(2, "lexer")];
    let mut summary = workspace(1, 1, "Review the diff");
    summary.children = children.to_vec();
    app.update(cx, |app, cx| {
        app.receive(Feed::Event(WorkspacesEvent::WorkspaceChanged(summary)), cx);
    });
    let (chat, cx) = window(&app, cx);
    let review = cx.update(|_, cx| {
        let layout = cx.new(|_| Layout::in_memory());
        cx.new(|cx| ReviewState::new(app.clone(), cx).laid_out_by(layout, cx))
    });
    cx.update(|_, cx| chat.update(cx, |chat, cx| chat.follow_review(review.clone(), cx)));
    for worktree in [None, Some(children[0].id)] {
        let preview = Preview::Diff {
            worktree,
            workspace: workspace_id(1),
            source: ensemblr_core::review::DiffSource::AllChanges,
            path: ensemblr_core::RepoPath::parse("src/a.rs").unwrap(),
        };
        cx.update(|_, cx| {
            review.update(cx, |review, cx| {
                review.open(preview, cx);
                cx.emit(KeepPreview);
            });
        });
        cx.run_until_parked();
    }
    cx.update(|_, cx| {
        review.update(cx, |review, cx| {
            review.pick_worktree(workspace_id(1), Some(children[1].id), cx);
        });
    });
    cx.run_until_parked();
    let strip = cx.update(|_, cx| chat.read(cx).strip().cloned()).unwrap();
    let drawn = cx.update(|_, cx| {
        strip
            .read(cx)
            .previews()
            .0
            .iter()
            .map(|facts| [&facts.label, &facts.tip, &facts.path].map(ToString::to_string))
            .collect::<Vec<_>>()
    });
    assert_eq!(
        drawn,
        [
            ["a.rs", "src/a.rs", "src/a.rs"],
            ["a.rs \u{b7} parser", "src/a.rs \u{b7} parser", "src/a.rs"],
        ]
    );
}

#[gpui::test]
fn a_preview_shows_its_code_surface_in_front_of_the_chat_until_a_chat_tab_comes_back(
    cx: &mut TestAppContext,
) {
    let app = offline(Vec::new(), cx);
    let (chat, cx) = window(&app, cx);
    let review = cx.update(|_, cx| {
        let layout = cx.new(|_| Layout::in_memory());
        cx.new(|cx| ReviewState::new(app.clone(), cx).laid_out_by(layout, cx))
    });
    cx.update(|_, cx| chat.update(cx, |chat, cx| chat.follow_review(review.clone(), cx)));
    let open = |path: &str, cx: &mut VisualTestContext| {
        let preview = Preview::Diff {
            worktree: None,
            workspace: workspace_id(1),
            source: ensemblr_core::review::DiffSource::AllChanges,
            path: ensemblr_core::RepoPath::parse(path).unwrap(),
        };
        cx.update(|_, cx| review.update(cx, |review, cx| review.open(preview, cx)));
        cx.run_until_parked();
    };

    open("src/a.rs", cx);
    assert_eq!(surface_title(&chat, cx).as_deref(), Some("src/a.rs"));
    let strip = cx.update(|_, cx| chat.read(cx).strip().cloned()).unwrap();
    let drawn = cx.update(|_, cx| {
        let (previews, shown) = strip.read(cx).previews();
        (
            previews
                .iter()
                .map(|facts| (facts.label.to_string(), facts.kept))
                .collect::<Vec<_>>(),
            shown,
        )
    });
    assert_eq!(drawn, (vec![("a.rs".to_owned(), false)], Some(0)));
    open("src/b.rs", cx);
    let tabs = tabs(&chat, cx);
    assert_eq!(cx.update(|_, cx| tabs.read(cx).previews().tabs().len()), 1);

    // Kept, it stays beside the next one.
    cx.update(|_, cx| review.update(cx, |_, cx| cx.emit(KeepPreview)));
    open("src/c.rs", cx);
    assert_eq!(cx.update(|_, cx| tabs.read(cx).previews().tabs().len()), 2);
    assert_eq!(surface_title(&chat, cx).as_deref(), Some("src/c.rs"));

    // Close Tab closes the preview in front, and the chat comes back.
    run(&chat, ChatTabCommand::CloseTab, cx);
    assert_eq!(surface_title(&chat, cx), None);
    assert_eq!(cx.update(|_, cx| tabs.read(cx).previews().tabs().len()), 1);

    // A chat tab in front hides the preview tab without closing it.
    cx.update(|_, cx| tabs.update(cx, |tabs, cx| tabs.show_preview(0, cx)));
    assert_eq!(surface_title(&chat, cx).as_deref(), Some("src/b.rs"));
    run(&chat, ChatTabCommand::GoToTab(1), cx);
    assert_eq!(surface_title(&chat, cx), None);
    assert_eq!(cx.update(|_, cx| tabs.read(cx).previews().tabs().len()), 1);
}

#[gpui::test]
fn the_panels_selected_file_follows_the_preview_tab_in_front(cx: &mut TestAppContext) {
    let app = offline(Vec::new(), cx);
    let (chat, cx) = window(&app, cx);
    let review = cx.update(|_, cx| {
        let layout = cx.new(|_| Layout::in_memory());
        cx.new(|cx| ReviewState::new(app.clone(), cx).laid_out_by(layout, cx))
    });
    cx.update(|_, cx| chat.update(cx, |chat, cx| chat.follow_review(review.clone(), cx)));
    let diff = |path: &str| Preview::Diff {
        worktree: None,
        workspace: workspace_id(1),
        source: ensemblr_core::review::DiffSource::AllChanges,
        path: ensemblr_core::RepoPath::parse(path).unwrap(),
    };
    let front = |cx: &mut VisualTestContext| cx.update(|_, cx| review.read(cx).front().cloned());

    cx.update(|_, cx| review.update(cx, |review, cx| review.open(diff("src/a.rs"), cx)));
    cx.run_until_parked();
    assert_eq!(front(cx), Some(diff("src/a.rs")));
    cx.update(|_, cx| review.update(cx, |_, cx| cx.emit(KeepPreview)));
    cx.update(|_, cx| review.update(cx, |review, cx| review.open(diff("src/b.rs"), cx)));
    cx.run_until_parked();
    assert_eq!(front(cx), Some(diff("src/b.rs")));

    // Another preview tab in front takes the selection with it.
    let tabs = tabs(&chat, cx);
    cx.update(|_, cx| tabs.update(cx, |tabs, cx| tabs.show_preview(0, cx)));
    cx.run_until_parked();
    assert_eq!(front(cx), Some(diff("src/a.rs")));

    // Behind a chat tab, no file is selected.
    run(&chat, ChatTabCommand::GoToTab(1), cx);
    assert_eq!(front(cx), None);

    // Closing the preview tab in front lets the selection go.
    cx.update(|_, cx| tabs.update(cx, |tabs, cx| tabs.show_preview(1, cx)));
    cx.run_until_parked();
    assert_eq!(front(cx), Some(diff("src/b.rs")));
    cx.update(|_, cx| tabs.update(cx, |tabs, cx| tabs.close_preview(1, cx)));
    cx.run_until_parked();
    assert_eq!(front(cx), None);
}

#[gpui::test]
fn a_preview_tab_that_goes_drops_its_surface_and_document(cx: &mut TestAppContext) {
    let app = offline(Vec::new(), cx);
    let (chat, cx) = window(&app, cx);
    let review = cx.update(|_, cx| {
        let layout = cx.new(|_| Layout::in_memory());
        cx.new(|cx| ReviewState::new(app.clone(), cx).laid_out_by(layout, cx))
    });
    cx.update(|_, cx| chat.update(cx, |chat, cx| chat.follow_review(review.clone(), cx)));
    let preview = Preview::Diff {
        worktree: None,
        workspace: workspace_id(1),
        source: ensemblr_core::review::DiffSource::AllChanges,
        path: ensemblr_core::RepoPath::parse("src/a.rs").unwrap(),
    };
    cx.update(|_, cx| review.update(cx, |review, cx| review.open(preview, cx)));
    cx.run_until_parked();
    let (surface, doc) = cx.update(|window, cx| {
        chat.update(cx, |chat, cx| chat.build_views(window, cx));
        let surface = chat.read(cx).surface().cloned().unwrap();
        let doc = surface.read(cx).doc().downgrade();
        (surface.downgrade(), doc)
    });
    cx.run_until_parked();

    run(&chat, ChatTabCommand::CloseTab, cx);
    cx.update(|window, cx| chat.update(cx, |chat, cx| chat.build_views(window, cx)));
    cx.run_until_parked();

    assert!(surface.upgrade().is_none(), "the surface outlived its tab");
    assert!(doc.upgrade().is_none(), "the document outlived its tab");
}

/// The shown tabs' order and open tab, and whether the composer has the
/// keyboard.
fn tab_state(
    chat: &Entity<ChatTabsView>,
    cx: &mut VisualTestContext,
) -> (Vec<TabKey>, Option<TabKey>, bool) {
    let tabs = tabs(chat, cx);
    cx.update(|window, cx| {
        let focused = chat
            .read(cx)
            .composer()
            .is_some_and(|view| view.read(cx).focus_handle(cx).contains_focused(window, cx));
        let tabs = tabs.read(cx);
        (tabs.order().to_vec(), tabs.active(), focused)
    })
}

/// The Session the app named in its `start_session`, once it asked.
type Named = Arc<std::sync::Mutex<Option<SessionId>>>;

/// A fake daemon that opens the Session a draft tab's first message
/// names, once `hold` returns, having written its id to `named`.
fn opens_named(named: Named, hold: impl Fn() + Send + Sync + 'static) -> FakeDaemon {
    fake(Vec::new(), move |request| {
        (request["type"] == "start_session").then(|| {
            let id: SessionId = serde_json::from_value(request["id"].clone()).unwrap();
            *named.lock().unwrap() = Some(id);
            hold();
            let summary = SessionSummary {
                id,
                ..session(7, SessionState::Running, 0)
            };
            json!({"ok": {"type": "session_started", "summary": summary}})
        })
    })
}

#[gpui::test]
fn the_first_message_from_an_empty_tab_makes_it_the_sessions_and_keeps_focus(
    cx: &mut TestAppContext,
) {
    FakeDaemon::allow(cx);
    let named = Named::default();
    let fake = opens_named(Arc::clone(&named), || {});
    let (app, _runtime) = connected(&fake, 0, cx);
    let (chat, cx) = window(&app, cx);
    cx.simulate_input("hello");
    cx.simulate_keystrokes("enter");

    settle(cx, |cx| {
        matches!(tab_state(&chat, cx).1, Some(TabKey::Session(_)))
    });
    let opened = TabKey::Session(named.lock().unwrap().unwrap());
    assert_eq!(tab_state(&chat, cx), (vec![opened], Some(opened), true));
}

/// The daemon tells every client of the new Session before it answers.
#[gpui::test]
fn the_sessions_summary_landing_before_the_answer_adds_no_tab(cx: &mut TestAppContext) {
    FakeDaemon::allow(cx);
    let named = Named::default();
    let (release, hold) = gate();
    let fake = opens_named(Arc::clone(&named), hold);
    let (app, _runtime) = connected(&fake, 0, cx);
    let (chat, cx) = window(&app, cx);
    cx.simulate_input("hello");
    cx.simulate_keystrokes("enter");
    settle(cx, |_| named.lock().unwrap().is_some());
    let id = named.lock().unwrap().unwrap();
    let summary = SessionSummary {
        id,
        ..session(7, SessionState::Starting, 0)
    };
    feed(
        &app,
        Feed::Event(WorkspacesEvent::SessionsChanged(vec![summary])),
        cx,
    );

    let opened = TabKey::Session(id);
    assert_eq!(tab_state(&chat, cx), (vec![opened], Some(opened), true));
    drop(release);
    settle(cx, |cx| {
        cx.update(|_, cx| {
            !chat
                .read(cx)
                .composer()
                .unwrap()
                .read(cx)
                .state()
                .read(cx)
                .is_sending()
        })
    });
    assert_eq!(tab_state(&chat, cx), (vec![opened], Some(opened), true));
}

/// The Session is recorded, then its Harness fails to start.
#[gpui::test]
fn a_session_whose_start_failed_keeps_the_tab_and_its_failed_prompt(cx: &mut TestAppContext) {
    FakeDaemon::allow(cx);
    let named = Named::default();
    let kept = Arc::clone(&named);
    let (release, hold) = gate();
    let fake = fake(Vec::new(), move |request| {
        (request["type"] == "start_session").then(|| {
            let id: SessionId = serde_json::from_value(request["id"].clone()).unwrap();
            *kept.lock().unwrap() = Some(id);
            hold();
            json!({"err": {"code": "no_live_workspace"}})
        })
    });
    let (app, _runtime) = connected(&fake, 0, cx);
    let (chat, cx) = window(&app, cx);
    cx.simulate_input("try this");
    cx.simulate_keystrokes("enter");
    settle(cx, |_| named.lock().unwrap().is_some());
    let id = named.lock().unwrap().unwrap();
    let summary = SessionSummary {
        id,
        ..session(7, SessionState::Starting, 0)
    };
    feed(
        &app,
        Feed::Event(WorkspacesEvent::SessionsChanged(vec![summary])),
        cx,
    );
    drop(release);

    settle(
        cx,
        |cx| matches!(echoes(&app, &chat, cx).first(), Some((text, EchoState::Failed(_))) if text == "try this"),
    );
    let opened = TabKey::Session(id);
    assert_eq!(tab_state(&chat, cx), (vec![opened], Some(opened), true));
}

/// Workspace 1 of two, with `sessions`, as the daemon starts a
/// subscription from.
fn resubscribed(sessions: Vec<SessionSummary>) -> Feed {
    Feed::Event(WorkspacesEvent::Resubscribed {
        projects: vec![project(1, "ensemblr")],
        workspaces: vec![workspace(1, 1, "One"), workspace(2, 1, "Two")],
        sessions,
        harnesses: Vec::new(),
    })
}

/// Hands `feed` to `app` as the summaries subscription would.
fn feed(app: &Entity<AppState>, feed: Feed, cx: &mut VisualTestContext) {
    cx.update(|_, cx| app.update(cx, |app, cx| app.receive(feed, cx)));
    cx.run_until_parked();
}

#[gpui::test]
fn a_replayed_or_repeated_summary_adds_no_tab(cx: &mut TestAppContext) {
    let sessions = vec![
        session(1, SessionState::Idle, 0),
        session(2, SessionState::Idle, 0),
    ];
    let app = offline(sessions.clone(), cx);
    let (chat, cx) = window(&app, cx);
    let before = tab_state(&chat, cx);

    for _ in 0..3 {
        feed(
            &app,
            Feed::Event(WorkspacesEvent::SessionsChanged(sessions.clone())),
            cx,
        );
        feed(&app, resubscribed(sessions.clone()), cx);
    }

    assert_eq!(tab_state(&chat, cx).0, before.0);
    assert_eq!(tab_state(&chat, cx).1, before.1);
}

#[gpui::test]
fn reconnecting_keeps_the_same_tabs_and_the_open_one(cx: &mut TestAppContext) {
    let sessions = vec![
        session(1, SessionState::Idle, 0),
        session(2, SessionState::Idle, 0),
    ];
    let app = offline(sessions.clone(), cx);
    let (chat, cx) = window(&app, cx);
    run(&chat, ChatTabCommand::GoToTab(2), cx);
    let before = tab_state(&chat, cx);
    assert_eq!(before.1, Some(TabKey::Session(session_id(2))));

    for _ in 0..3 {
        feed(&app, Feed::Event(WorkspacesEvent::Disconnected), cx);
        feed(&app, resubscribed(sessions.clone()), cx);
    }

    assert_eq!(tab_state(&chat, cx), before);
}

#[gpui::test]
fn a_remote_workspaces_tabs_wait_while_its_environment_reconnects(cx: &mut TestAppContext) {
    use crate::model::Connection;
    use crate::model::environment::Reach;
    use crate::state::environments::EnvironmentConn;

    cx.update(ensemblr_ui::theme::init);
    let app = cx.new(|_| {
        let mut remote = EnvironmentConn::saved(
            ensemblr_core::EnvironmentId::from_uuid(uuid::Uuid::from_u128(2)),
            "BigMac".to_owned(),
            Reach::Ssh(
                ensemblr_client::SshTarget {
                    host: "bigmac".to_owned(),
                    user: None,
                    port: None,
                    identity: None,
                },
                None,
            ),
        );
        remote.connection = Connection::Ready;
        let mut state = AppState::offline().with_environments(None, vec![remote]);
        state.fold_into_saved(
            0,
            WorkspacesEvent::Resubscribed {
                projects: vec![project(1, "ensemblr")],
                workspaces: vec![workspace(1, 1, "One")],
                sessions: vec![
                    session(1, SessionState::Idle, 0),
                    session(2, SessionState::Idle, 0),
                ],
                harnesses: Vec::new(),
            },
        );
        state.selecting(workspace_id(1))
    });
    app.update(cx, |app, cx| {
        app.set_saved_connection(0, Connection::Ready, cx);
    });
    let (chat, cx) = window(&app, cx);
    run(&chat, ChatTabCommand::GoToTab(2), cx);
    let before = tab_state(&chat, cx);
    assert_eq!(before.1, Some(TabKey::Session(session_id(2))));

    // The laptop slept: BigMac's Sessions leave the Store for a while.
    for connection in [Connection::Connecting, Connection::Unreachable] {
        cx.update(|_, cx| {
            app.update(cx, |app, cx| app.set_saved_connection(0, connection, cx));
        });
        cx.run_until_parked();
        assert_eq!(
            tab_state(&chat, cx).1,
            before.1,
            "no New chat while it's away"
        );
    }
    cx.update(|_, cx| {
        app.update(cx, |app, cx| {
            app.set_saved_connection(0, Connection::Ready, cx);
        });
    });
    cx.run_until_parked();

    assert_eq!(tab_state(&chat, cx), before);
}

#[gpui::test]
fn tabs_shown_before_the_first_summaries_arrive_end_as_the_sessions(cx: &mut TestAppContext) {
    cx.update(ensemblr_ui::theme::init);
    let app = cx.new(|_| AppState::offline().selecting(workspace_id(1)));
    let (chat, cx) = window(&app, cx);

    let sessions = vec![
        session(1, SessionState::Idle, 0),
        session(2, SessionState::Idle, 0),
    ];
    feed(&app, resubscribed(sessions), cx);

    let (order, active, _) = tab_state(&chat, cx);
    let (one, two) = (
        TabKey::Session(session_id(1)),
        TabKey::Session(session_id(2)),
    );
    assert_eq!(order, vec![one, two]);
    assert_eq!(active, Some(one));
}

#[gpui::test]
fn a_daemon_that_drops_the_connection_leaves_the_tabs_as_they_were(cx: &mut TestAppContext) {
    FakeDaemon::allow(cx);
    let sessions = vec![
        session(1, SessionState::Idle, 0),
        session(2, SessionState::Idle, 0),
    ];
    let fake = fake(sessions, |_| None);
    let (app, _runtime) = connected(&fake, 2, cx);
    let (chat, cx) = window(&app, cx);
    run(&chat, ChatTabCommand::GoToTab(2), cx);
    let before = tab_state(&chat, cx);

    for round in 1..=3 {
        fake.drop_connections();
        settle(cx, |_| fake.requests("subscribe_workspaces").len() > round);
        settle(cx, |cx| {
            cx.update(|_, cx| app.read(cx).connection() == crate::model::Connection::Ready)
        });
    }

    assert_eq!(tab_state(&chat, cx).0, before.0);
    assert_eq!(tab_state(&chat, cx).1, before.1);
}

/// `name`'s bounds, drawn first.
fn bounds_of(name: &'static str, cx: &mut VisualTestContext) -> gpui::Bounds<gpui::Pixels> {
    cx.update(|window, cx| {
        let _drawn = window.draw(cx);
    });
    cx.debug_bounds(name)
        .unwrap_or_else(|| panic!("{name} isn't drawn"))
}

#[gpui::test]
fn the_timeline_keeps_clear_of_the_composer_after_resizing(cx: &mut TestAppContext) {
    let app = offline(vec![session(1, SessionState::Idle, 0)], cx);
    let (chat, cx) = window(&app, cx);
    // Offline, a Session's tab has no timeline until one is shown.
    let tabs = tabs(&chat, cx);
    let timeline = cx.new(|_| {
        crate::state::chat::timeline::SessionTimeline::with_rows(
            session_id(1),
            Vec::new(),
            Vec::new(),
            None,
        )
    });
    cx.update(|_, cx| tabs.update(cx, |tabs, cx| tabs.show_timeline(timeline, cx)));
    cx.run_until_parked();
    for (width, height) in [(800., 600.), (600., 400.)] {
        cx.simulate_resize(gpui::size(gpui::px(width), gpui::px(height)));
        for _ in 0..3 {
            cx.update(|window, cx| {
                let _drawn = window.draw(cx);
            });
            cx.run_until_parked();
        }
        let timeline = bounds_of("chat-timeline-viewport", cx);
        let composer = bounds_of("chat-composer", cx);
        let gap = (composer.top() - timeline.bottom()).as_f32();
        assert!(
            (gap - 4.).abs() <= 1.,
            "the viewport must match Concierge’s 4 px composer gap at {width}×{height}, got {gap}"
        );
    }
}

#[gpui::test]
fn the_strip_keeps_a_gap_before_n_more_and_new_tab_on_the_labels_line(cx: &mut TestAppContext) {
    use ensemblr_ui::tab_strip::{CONTROL, CONTROL_GAP};
    let sessions = (1..=40)
        .map(|n| session(n, SessionState::Idle, 0))
        .collect();
    let app = offline(sessions, cx);
    let (_chat, cx) = window(&app, cx);
    let more = bounds_of("chat-tabs-more-button", cx);
    let new = bounds_of("chat-tabs-new", cx);
    // The last tab the strip shows: the rightmost one drawn left of "N more".
    let last = (0..40)
        .filter_map(|at| {
            let name: &'static str = format!("chat-tab-{at}").leak();
            cx.debug_bounds(name)
        })
        .filter(|tab| tab.right() <= more.left())
        .map(|tab| tab.right())
        .max()
        .expect("a tab shows");
    assert_eq!(more.left() - last, gpui::px(CONTROL_GAP));
    assert_eq!(new.left() - more.right(), gpui::px(CONTROL_GAP));
    assert_eq!(more.size.height, gpui::px(CONTROL));
    assert_eq!(new.size.height, gpui::px(CONTROL));
    assert_eq!(more.center().y, new.center().y);
}

#[gpui::test]
fn a_preview_tab_is_the_strips_tab_with_its_close_where_a_chat_tabs_is(cx: &mut TestAppContext) {
    let app = offline(vec![session(1, SessionState::Idle, 0)], cx);
    let (chat, cx) = window(&app, cx);
    let review = cx.update(|_, cx| {
        let layout = cx.new(|_| Layout::in_memory());
        cx.new(|cx| ReviewState::new(app.clone(), cx).laid_out_by(layout, cx))
    });
    cx.update(|_, cx| chat.update(cx, |chat, cx| chat.follow_review(review.clone(), cx)));
    let preview = Preview::Diff {
        worktree: None,
        workspace: workspace_id(1),
        source: ensemblr_core::review::DiffSource::AllChanges,
        path: ensemblr_core::RepoPath::parse("deny.toml").unwrap(),
    };
    cx.update(|_, cx| review.update(cx, |review, cx| review.open(preview, cx)));
    cx.run_until_parked();
    let chat_tab = bounds_of("chat-tab-0", cx);
    let preview_tab = bounds_of("preview-tab-0", cx);
    assert_eq!(preview_tab.top(), chat_tab.top());
    assert_eq!(preview_tab.size.height, chat_tab.size.height);
    let chat_close = bounds_of("chat-tab-close-0-box", cx);
    let preview_close = bounds_of("preview-tab-close-0-box", cx);
    assert_eq!(
        preview_tab.right() - preview_close.right(),
        chat_tab.right() - chat_close.right()
    );
    assert_eq!(preview_close.top(), chat_close.top());
    assert_eq!(preview_close.size, chat_close.size);
}

/// Reads one of the code surface's toggles from its preferences.
type ReadPref = fn(crate::state::review::Prefs) -> bool;

#[gpui::test]
fn the_code_surfaces_icon_toggles_turn_on_and_off(cx: &mut TestAppContext) {
    let app = offline(Vec::new(), cx);
    let (chat, cx) = window(&app, cx);
    let review = cx.update(|_, cx| {
        let layout = cx.new(|_| Layout::in_memory());
        cx.new(|cx| ReviewState::new(app.clone(), cx).laid_out_by(layout, cx))
    });
    cx.update(|_, cx| chat.update(cx, |chat, cx| chat.follow_review(review.clone(), cx)));
    let preview = Preview::Diff {
        worktree: None,
        workspace: workspace_id(1),
        source: ensemblr_core::review::DiffSource::AllChanges,
        path: ensemblr_core::RepoPath::parse("deny.toml").unwrap(),
    };
    cx.update(|_, cx| review.update(cx, |review, cx| review.open(preview, cx)));
    cx.run_until_parked();
    cx.update(|window, cx| chat.update(cx, |chat, cx| chat.build_views(window, cx)));
    cx.run_until_parked();
    let prefs = |cx: &mut VisualTestContext| cx.update(|_, cx| review.read(cx).prefs());
    let toggles: [(&'static str, ReadPref); 2] = [
        ("surface-wrap", |prefs| prefs.wrap),
        ("surface-hidden", |prefs| prefs.hidden),
    ];
    for (name, on) in toggles {
        let was = on(prefs(cx));
        for flip in [!was, was] {
            let at = bounds_of(name, cx).center();
            cx.simulate_click(at, gpui::Modifiers::none());
            cx.run_until_parked();
            assert_eq!(on(prefs(cx)), flip, "{name}");
        }
    }
}
