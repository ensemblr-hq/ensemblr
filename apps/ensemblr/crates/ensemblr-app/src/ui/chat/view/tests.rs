//! The chat tabs against a fake daemon or none (phase 8, part C): what
//! reaches the daemon when the user sends, steers, queues, closes and
//! reads, and what the tabs keep meanwhile.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use ensemblr_client::{SessionState, SessionSummary, WorkspacesEvent};
use ensemblr_core::followup::FollowUp;
use ensemblr_core::paths::Places;
use ensemblr_core::{HarnessId, SessionId};
use gpui::{AppContext as _, Entity, TestAppContext, VisualTestContext};
use serde_json::{Value, json};

use super::ChatTabsView;
use crate::command::chat::ChatTabCommand;
use crate::model::View;
use crate::model::chat::TabKey;
use crate::model::workspaces::testing::{project, workspace, workspace_id};
use crate::runtime::{self, Io};
use crate::state::app::{AppState, Feed};
use crate::state::chat::tabs::{TabsEvent, TabsModel};
use crate::state::fake_daemon::{FakeDaemon, done, wait_until};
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
    set(FollowUp::Queue, cx);
    cx.simulate_input("steer this");
    run(&chat, ChatTabCommand::SendNow, cx);
    settle(cx, |_| fake.requests("send_message").len() == 1);
    set(FollowUp::Steer, cx);
    cx.simulate_input("queue that");
    run(&chat, ChatTabCommand::Queue, cx);
    settle(cx, |_| fake.requests("send_message").len() == 2);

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

#[gpui::test]
fn a_refused_message_comes_back_into_the_draft(cx: &mut TestAppContext) {
    FakeDaemon::allow(cx);
    let fake = fake(Vec::new(), |request| {
        (request["type"] == "start_session").then(|| json!({"err": {"code": "no_live_workspace"}}))
    });
    let (app, _runtime) = connected(&fake, 0, cx);
    let (chat, cx) = window(&app, cx);
    cx.simulate_input("keep me");
    cx.simulate_keystrokes("enter");

    settle(cx, |cx| field(&chat, cx) == "keep me");
    assert_eq!(
        fake.requests("start_session")[0]["prompt"]["text"],
        "keep me"
    );
    let (problem, draft) = cx.update(|_, cx| {
        let composer = chat.read(cx).composer().unwrap().read(cx).state().read(cx);
        (composer.problem().cloned(), composer.draft(cx).message.text)
    });
    assert!(problem.is_some(), "the strip doesn't say why");
    assert_eq!(draft, "keep me");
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
    settle(cx, |_| fake.requests("mark_read").len() == 1);
    assert_eq!(
        fake.requests("mark_read")[0]["session"],
        json!(session_id(5))
    );

    // The other tab is read once it is the open one.
    run(&chat, ChatTabCommand::NextTab, cx);
    settle(cx, |_| fake.requests("mark_read").len() == 2);
    assert_eq!(
        fake.requests("mark_read")[1]["session"],
        json!(session_id(6))
    );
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
    settle(cx, |_| fake.requests("mark_read").len() == 1);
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
    assert!(cx.update(|window, cx| gpui_component::WindowExt::has_active_dialog(window, cx)));
    assert!(fake.requests("close_session").is_empty());

    cx.simulate_keystrokes("enter");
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
fn a_preview_tab_that_goes_drops_its_surface_and_document(cx: &mut TestAppContext) {
    let app = offline(Vec::new(), cx);
    let (chat, cx) = window(&app, cx);
    let review = cx.update(|_, cx| {
        let layout = cx.new(|_| Layout::in_memory());
        cx.new(|cx| ReviewState::new(app.clone(), cx).laid_out_by(layout, cx))
    });
    cx.update(|_, cx| chat.update(cx, |chat, cx| chat.follow_review(review.clone(), cx)));
    let preview = Preview::Diff {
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
