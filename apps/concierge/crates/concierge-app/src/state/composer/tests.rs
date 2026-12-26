use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::time::{Duration, Instant};

use concierge_client::{
    ClaudeOptions, CommandOption, ModelOption, TaskInfo, TaskState, TaskStatus, Update,
};
use concierge_core::{AccessLevel, ApprovalMode, Harness, TaskId, ThinkingLevel};
use gpui::{AppContext as _, Entity, TestAppContext};
use serde_json::json;
use tokio::runtime::Runtime;

use super::{ComposerState, SEARCH_DELAY, Suggestions};
use crate::model::attachments::NO_FOLDERS;
use crate::model::composer::Edit;
use crate::model::draft::DraftFor;
use crate::model::grants::HELD_BACK;
use crate::runtime::{self, Io};
use crate::state::app::{AppState, ListFeed};
use crate::state::fake_daemon::{
    FakeDaemon, done, files, gate, refused, refusing_when_released, wait_until,
};
use crate::state::placement::tests::{HOME, entry};
use crate::state::task::{TaskFeed, TaskModel};

const TASK: &str = "0190f0e2-6c1e-7b1a-9f00-000000000001";

fn command(name: &str) -> CommandOption {
    CommandOption {
        name: name.to_owned(),
        description: format!("Runs {name}"),
        argument_hint: String::new(),
        terminal_only: false,
    }
}

fn options() -> ClaudeOptions {
    ClaudeOptions {
        models: vec![
            ModelOption {
                value: "default".to_owned(),
                display_name: "Default".to_owned(),
                description: "Claude Code's pick".to_owned(),
                thinking_levels: None,
                is_default: false,
                default_level: None,
            },
            ModelOption {
                value: "opus".to_owned(),
                display_name: "Opus".to_owned(),
                description: "The most capable".to_owned(),
                thinking_levels: None,
                is_default: false,
                default_level: None,
            },
        ],
        commands: ["compact", "context", "cost", "doctor"]
            .into_iter()
            .map(command)
            .collect(),
    }
}

fn info() -> TaskInfo {
    TaskInfo {
        id: TASK.parse::<TaskId>().unwrap(),
        title: Some("Notes".to_owned()),
        archived: false,
        pinned: None,
        project: None,
        folders: Vec::new(),
        read_only: Vec::new(),
        access: AccessLevel::FullAccess,
        grants: Vec::new(),
        approval_mode: ApprovalMode::Ask,
        model: None,
        thinking_level: None,
        harness: Harness::ClaudeCode,
        harness_missing: false,
        can_change_harness: false,
        status: TaskStatus::Idle,
        created: 0,
        last_activity: 0,
        place: 0,
        places: Vec::new(),
        account: concierge_core::AccountChoice::ThisMachineOnly,
        can_change_account: false,
        ensemblr_projects: Vec::new(),
    }
}

/// A composer for a Task already attached, its app on `app`.
fn composer_on(app: Entity<AppState>, cx: &mut TestAppContext) -> Entity<ComposerState> {
    let id = TASK.parse::<TaskId>().unwrap();
    let task = cx.new(|cx| TaskModel::new(id, app, cx));
    task.update(cx, |task, cx| {
        task.receive(
            TaskFeed::Attached {
                history: Vec::new(),
                state: Box::new(TaskState {
                    task: info(),
                    last_entry: None,
                    partial: None,
                    prompts: Vec::new(),
                    questions: Vec::new(),
                    options: options(),
                    context_window: None,
                    subagents: Vec::new(),
                    held: Vec::new(),
                    waiting: Vec::new(),
                    sharing: concierge_client::Sharing::default(),
                    typing: Vec::new(),
                }),
            },
            cx,
        );
    });
    cx.new(|cx| ComposerState::new(task, cx))
}

/// A composer with no daemon behind it.
fn offline(cx: &mut TestAppContext) -> (Entity<ComposerState>, Runtime) {
    let runtime = runtime::start().unwrap();
    let io = Io::new(runtime.handle().clone());
    let app = cx.new(|_| AppState::new(io));
    (composer_on(app, cx), runtime)
}

/// A composer whose app reached `fake`.
fn connected(fake: &FakeDaemon, cx: &mut TestAppContext) -> (Entity<ComposerState>, Runtime) {
    let runtime = runtime::start().unwrap();
    let client = fake.client(&runtime, cx);
    let io = Io::new(runtime.handle().clone());
    let app = cx.new(|_| AppState::new(io));
    app.update(cx, |app, cx| {
        app.receive(
            ListFeed::Connected {
                client,
                tasks: Vec::new(),
            },
            cx,
        );
    });
    (composer_on(app, cx), runtime)
}

fn type_text(composer: &Entity<ComposerState>, text: &str, cx: &mut TestAppContext) {
    composer.update(cx, |composer, cx| composer.edited(text, text.len(), cx));
}

/// The names the open popup lists, and which one is selected.
fn listed(
    composer: &Entity<ComposerState>,
    cx: &mut TestAppContext,
) -> Option<(Vec<String>, usize)> {
    composer.read_with(cx, |composer, _| {
        composer.popup().map(|popup| {
            let names = match popup.suggestions() {
                Suggestions::Commands(commands) => commands
                    .iter()
                    .map(|command| command.name.clone())
                    .collect(),
                Suggestions::Files { files, .. } => {
                    files.iter().map(|file| file.shown.clone()).collect()
                }
            };
            (names, popup.selected())
        })
    })
}

fn searching(composer: &Entity<ComposerState>, cx: &mut TestAppContext) -> bool {
    composer.read_with(cx, |composer, _| {
        matches!(
            composer.popup().map(super::Popup::suggestions),
            Some(Suggestions::Files {
                searching: true,
                ..
            })
        )
    })
}

#[gpui::test]
fn a_slash_lists_the_matching_commands_and_the_arrows_move_through_them(cx: &mut TestAppContext) {
    let (composer, _runtime) = offline(cx);

    type_text(&composer, "/co", cx);
    let names = ["compact", "context", "cost", "doctor"].map(str::to_owned);
    assert_eq!(listed(&composer, cx), Some((names.to_vec(), 0)));

    composer.update(cx, |composer, cx| composer.move_selection(1, cx));
    assert_eq!(listed(&composer, cx).map(|(_, selected)| selected), Some(1));
    composer.update(cx, |composer, cx| composer.move_selection(-2, cx));
    assert_eq!(listed(&composer, cx).map(|(_, selected)| selected), Some(3));

    let picked = composer.update(cx, ComposerState::pick_selected);
    assert_eq!(
        picked,
        Some(Edit {
            text: "/doctor ".to_owned(),
            cursor: 8,
        })
    );
    assert_eq!(listed(&composer, cx), None);
    composer.read_with(cx, |composer, _| assert_eq!(composer.text(), "/doctor "));
}

#[gpui::test]
fn escape_keeps_the_popup_closed_until_the_cursor_leaves_its_trigger(cx: &mut TestAppContext) {
    let (composer, _runtime) = offline(cx);

    type_text(&composer, "/", cx);
    assert!(composer.update(cx, ComposerState::dismiss));
    assert_eq!(listed(&composer, cx), None);

    type_text(&composer, "/c", cx);
    assert_eq!(listed(&composer, cx), None);
    assert!(!composer.update(cx, ComposerState::dismiss));

    type_text(&composer, "", cx);
    type_text(&composer, "/c", cx);
    assert!(listed(&composer, cx).is_some());
}

#[gpui::test]
fn commands_claude_reports_later_refresh_the_open_popup(cx: &mut TestAppContext) {
    let (composer, _runtime) = offline(cx);
    type_text(&composer, "/co", cx);

    let task = composer.read_with(cx, |composer, _| composer.task().clone());
    task.update(cx, |task, cx| {
        task.receive(
            TaskFeed::Update(Update::OptionsChanged {
                options: ClaudeOptions {
                    commands: vec![command("compact")],
                    ..options()
                },
            }),
            cx,
        );
    });
    assert_eq!(listed(&composer, cx), Some((vec!["compact".to_owned()], 0)));

    // Nothing to offer: no popup at all.
    type_text(&composer, "/x", cx);
    assert_eq!(listed(&composer, cx), None);
}

#[gpui::test]
fn attachments_are_kept_once_and_folders_are_turned_away(cx: &mut TestAppContext) {
    let (composer, _runtime) = offline(cx);
    let directory = tempfile::tempdir().unwrap();
    let report = directory.path().join("report.pdf");
    let notes = directory.path().join("notes.md");
    std::fs::write(&report, "pdf").unwrap();
    std::fs::write(&notes, "md").unwrap();

    composer.update(cx, |composer, cx| {
        composer.add_attachments(
            [
                report.clone(),
                notes.clone(),
                report.clone(),
                directory.path().to_path_buf(),
            ],
            cx,
        );
    });
    // Which paths are folders is looked up off the UI thread.
    cx.run_until_parked();
    composer.read_with(cx, |composer, cx| {
        assert_eq!(composer.attachments(), [report.clone(), notes.clone()]);
        assert_eq!(composer.problem(), Some(NO_FOLDERS.get()));
        // Attachments alone are enough to send.
        assert!(composer.can_send(cx));
    });

    composer.update(cx, |composer, cx| composer.remove_attachment(0, cx));
    composer.read_with(cx, |composer, _| {
        assert_eq!(composer.attachments(), std::slice::from_ref(&notes));
        assert_eq!(composer.problem(), None);
    });
}

#[gpui::test]
fn while_another_task_uses_the_computer_the_composer_sends_nothing_and_keeps_its_text(
    cx: &mut TestAppContext,
) {
    let fake = FakeDaemon::start(|request| match request["type"].as_str() {
        Some("send_message") => done(),
        _ => refused("unsupported", "not in this test"),
    });
    let (composer, _runtime) = connected(&fake, cx);
    type_text(&composer, "Hello", cx);
    composer.read_with(cx, |composer, cx| assert!(composer.can_send(cx)));
    let task = composer.read_with(cx, |composer, _| composer.task().clone());
    let app = task.read_with(cx, |task, _| task.app().clone());
    let other = "0190f0e2-6c1e-7b1a-9f00-000000000002"
        .parse::<TaskId>()
        .unwrap();
    app.update(cx, |app, cx| app.set_computer_use_session(Some(other), cx));

    composer.read_with(cx, |composer, cx| assert!(!composer.can_send(cx)));
    composer.update(cx, |composer, cx| composer.send("Hello".to_owned(), cx));
    cx.run_until_parked();

    task.read_with(cx, |task, _| {
        assert_eq!(task.error(), Some(HELD_BACK.get()));
        assert!(!task.is_sending());
    });
    assert_eq!(fake.requests("send_message").len(), 0);

    // The session's own Task is still written to.
    let own = TASK.parse::<TaskId>().unwrap();
    app.update(cx, |app, cx| app.set_computer_use_session(Some(own), cx));
    composer.read_with(cx, |composer, cx| assert!(composer.can_send(cx)));
}

#[gpui::test]
fn a_message_with_only_attachments_goes_out_and_they_leave_the_composer_with_it(
    cx: &mut TestAppContext,
) {
    let fake = FakeDaemon::start(|request| match request["type"].as_str() {
        Some("send_message") => done(),
        _ => refused("unsupported", "not in this test"),
    });
    let (composer, _runtime) = connected(&fake, cx);
    let directory = tempfile::tempdir().unwrap();
    let report = directory.path().join("report.pdf");
    std::fs::write(&report, "pdf").unwrap();

    composer.update(cx, |composer, cx| {
        composer.add_attachments([report.clone()], cx);
    });
    cx.run_until_parked();
    composer.update(cx, |composer, cx| composer.send(String::new(), cx));
    composer.read_with(cx, |composer, _| {
        assert_eq!(composer.attachments(), Vec::<PathBuf>::new());
    });
    wait_until(cx, |cx| {
        composer.read_with(cx, |composer, cx| !composer.task().read(cx).is_sending())
    });

    assert_eq!(
        fake.requests("send_message"),
        [json!({
            "type": "send_message",
            "task": TASK,
            "text": "",
            "attachments": [report],
            "without_unmapped": false,
        })]
    );
}

#[gpui::test]
fn a_warning_about_other_files_goes_when_the_daemon_cant_be_asked(cx: &mut TestAppContext) {
    let fake = FakeDaemon::start(|_| refused("unsupported", "not in this test"));
    let (composer, _runtime) = connected(&fake, cx);
    let app = composer.read_with(cx, |composer, cx| composer.task().read(cx).app().clone());
    app.update(cx, |app, cx| {
        app.take_in_accounts(&[entry(HOME, "ada@home.example", Vec::new())], cx);
    });
    composer.update(cx, |composer, cx| {
        composer.show_reach("From Work: a.txt", cx);
    });
    let directory = tempfile::tempdir().unwrap();
    let report = directory.path().join("report.pdf");
    std::fs::write(&report, "pdf").unwrap();

    composer.update(cx, |composer, cx| composer.add_attachments([report], cx));

    wait_until(cx, |cx| {
        !fake.requests("account_reach").is_empty()
            && composer.read_with(cx, |composer, _| composer.reach().is_none())
    });
}

#[gpui::test]
fn nothing_sends_until_a_dropped_file_is_in_the_composer(cx: &mut TestAppContext) {
    let fake = FakeDaemon::start(|request| match request["type"].as_str() {
        Some("send_message") => done(),
        _ => refused("unsupported", "not in this test"),
    });
    let (composer, _runtime) = connected(&fake, cx);
    let directory = tempfile::tempdir().unwrap();
    let report = directory.path().join("report.pdf");
    std::fs::write(&report, "pdf").unwrap();
    type_text(&composer, "Summarize the attached report", cx);

    // The drop is still being looked at off the UI thread.
    composer.update(cx, |composer, cx| {
        composer.add_attachments([report.clone()], cx);
        assert!(!composer.can_send(cx));
        composer.send("Summarize the attached report".to_owned(), cx);
    });
    cx.run_until_parked();
    assert_eq!(fake.requests("send_message").len(), 0);

    composer.update(cx, |composer, cx| {
        assert!(composer.can_send(cx));
        composer.send("Summarize the attached report".to_owned(), cx);
    });
    wait_until(cx, |cx| {
        composer.read_with(cx, |composer, cx| !composer.task().read(cx).is_sending())
    });
    let sent = fake.requests("send_message");
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0]["attachments"], json!([report]));
}

#[gpui::test]
fn nothing_sends_while_a_paste_is_still_reading_the_clipboard(cx: &mut TestAppContext) {
    let fake = FakeDaemon::start(|request| match request["type"].as_str() {
        Some("send_message") => done(),
        _ => refused("unsupported", "not in this test"),
    });
    let (composer, _runtime) = connected(&fake, cx);
    let directory = tempfile::tempdir().unwrap();
    let shot = directory.path().join("shot.png");
    std::fs::write(&shot, "png").unwrap();
    type_text(&composer, "What is this?", cx);

    // The paste is still keeping its picture when the user presses Send.
    composer.update(cx, |composer, cx| {
        let kept = cx.background_executor().timer(Duration::from_secs(1));
        let path = shot.clone();
        let pasting = cx.background_spawn(async move {
            kept.await;
            Some(Ok(vec![path]))
        });
        composer.take_in_paste(pasting, cx);
        assert!(!composer.can_send(cx));
        composer.send("What is this?".to_owned(), cx);
    });
    cx.run_until_parked();
    assert_eq!(fake.requests("send_message").len(), 0);

    cx.executor().advance_clock(Duration::from_secs(2));
    cx.run_until_parked();
    composer.update(cx, |composer, cx| {
        assert_eq!(composer.attachments.files(), std::slice::from_ref(&shot));
        assert!(composer.can_send(cx));
    });
}

#[gpui::test]
fn an_attachment_added_while_a_message_is_on_its_way_stays_for_the_next(cx: &mut TestAppContext) {
    // The daemon holds its answer to the message until the test lets it go.
    let (release, held) = std::sync::mpsc::channel::<()>();
    let held = std::sync::Mutex::new(held);
    let arrived = Arc::new(AtomicBool::new(false));
    let arrival = Arc::clone(&arrived);
    let fake = FakeDaemon::start(move |request| match request["type"].as_str() {
        Some("send_message") => {
            arrival.store(true, Ordering::SeqCst);
            let _waited = held.lock().unwrap().recv_timeout(Duration::from_secs(10));
            done()
        }
        _ => refused("unsupported", "not in this test"),
    });
    let (composer, _runtime) = connected(&fake, cx);
    let directory = tempfile::tempdir().unwrap();
    let report = directory.path().join("report.pdf");
    let notes = directory.path().join("notes.md");
    std::fs::write(&report, "pdf").unwrap();
    std::fs::write(&notes, "md").unwrap();

    composer.update(cx, |composer, cx| {
        composer.add_attachments([report.clone()], cx);
    });
    cx.run_until_parked();
    composer.update(cx, |composer, cx| {
        composer.send("Here's the report".to_owned(), cx);
    });
    wait_until(cx, |_| arrived.load(Ordering::SeqCst));
    // The report went with the message, which the history shows.
    composer.read_with(cx, |composer, _| {
        assert_eq!(composer.attachments(), Vec::<PathBuf>::new());
    });

    composer.update(cx, |composer, cx| {
        composer.add_attachments([notes.clone()], cx);
    });
    cx.run_until_parked();
    composer.read_with(cx, |composer, _| {
        assert_eq!(composer.attachments(), std::slice::from_ref(&notes));
    });

    release.send(()).unwrap();
    wait_until(cx, |cx| {
        composer.read_with(cx, |composer, cx| !composer.task().read(cx).is_sending())
    });
    composer.read_with(cx, |composer, _| {
        assert_eq!(composer.attachments(), std::slice::from_ref(&notes));
    });
    assert_eq!(
        fake.requests("send_message")[0]["attachments"],
        json!([report])
    );
}

#[gpui::test]
fn an_attachment_added_again_while_its_message_is_on_its_way_stays(cx: &mut TestAppContext) {
    // The daemon holds its answer to the message until the test lets it go.
    let (release, held) = std::sync::mpsc::channel::<()>();
    let held = std::sync::Mutex::new(held);
    let arrived = Arc::new(AtomicBool::new(false));
    let arrival = Arc::clone(&arrived);
    let fake = FakeDaemon::start(move |request| match request["type"].as_str() {
        Some("send_message") => {
            arrival.store(true, Ordering::SeqCst);
            let _waited = held.lock().unwrap().recv_timeout(Duration::from_secs(10));
            done()
        }
        _ => refused("unsupported", "not in this test"),
    });
    let (composer, _runtime) = connected(&fake, cx);
    let directory = tempfile::tempdir().unwrap();
    let report = directory.path().join("report.pdf");
    std::fs::write(&report, "pdf").unwrap();

    composer.update(cx, |composer, cx| {
        composer.add_attachments([report.clone()], cx);
    });
    cx.run_until_parked();
    composer.update(cx, |composer, cx| {
        composer.send("Here's the report".to_owned(), cx);
    });
    wait_until(cx, |_| arrived.load(Ordering::SeqCst));

    // Added again for the next message.
    composer.update(cx, |composer, cx| {
        composer.add_attachments([report.clone()], cx);
    });
    cx.run_until_parked();

    release.send(()).unwrap();
    wait_until(cx, |cx| {
        composer.read_with(cx, |composer, cx| !composer.task().read(cx).is_sending())
    });
    cx.run_until_parked();
    composer.read_with(cx, |composer, _| {
        assert_eq!(composer.attachments(), std::slice::from_ref(&report));
    });
}

/// The text of the draft `app` keeps for [`TASK`].
fn draft_text(app: &Entity<AppState>, cx: &mut TestAppContext) -> Option<String> {
    let owner = DraftFor::Task(TASK.parse::<TaskId>().unwrap());
    app.read_with(cx, |app, _| {
        app.composer_draft(owner)
            .map(|draft| draft.text().to_owned())
    })
}

/// Releases the entities the test dropped: that happens when the app next
/// finishes an update.
fn release_dropped(cx: &mut TestAppContext) {
    cx.update(|_| {});
    cx.run_until_parked();
}

#[gpui::test]
fn a_refused_message_stays_in_the_history_and_comes_back_in_the_draft_once_its_task_closes(
    cx: &mut TestAppContext,
) {
    let (fake, release, arrived) = refusing_when_released();
    let (composer, _runtime) = connected(&fake, cx);
    let task = composer.read_with(cx, |composer, _| composer.task().clone());
    let app = task.read_with(cx, |task, _| task.app().clone());
    let directory = tempfile::tempdir().unwrap();
    let report = directory.path().join("report.pdf");
    std::fs::write(&report, "pdf").unwrap();
    composer.update(cx, |composer, cx| {
        composer.add_attachments([report.clone()], cx);
    });
    cx.run_until_parked();
    type_text(&composer, "Plan my week", cx);
    composer.update(cx, |composer, cx| {
        composer.send("Plan my week".to_owned(), cx);
    });
    // The history shows it at once, so it leaves the composer and its draft.
    composer.read_with(cx, |composer, _| {
        assert_eq!(composer.text(), "");
        assert_eq!(composer.attachments(), Vec::<PathBuf>::new());
    });
    wait_until(cx, |_| arrived.load(Ordering::SeqCst));
    assert_eq!(draft_text(&app, cx), None);

    release.send(()).unwrap();
    wait_until(cx, |cx| task.read_with(cx, |task, _| !task.is_sending()));

    task.read_with(cx, |task, _| {
        let refused = task.timeline().pending().first().unwrap();
        assert_eq!(refused.text, "Plan my week");
        assert_eq!(refused.attachments, std::slice::from_ref(&report));
        assert_eq!(refused.failed.as_deref(), Some("the Task is busy"));
        // It says why where it is, not under the composer.
        assert_eq!(task.error(), None);
    });
    // While the Task is open, the history holds it, not the draft.
    assert_eq!(draft_text(&app, cx), None);

    // The user clicks another Task: its composer and model go.
    drop(composer);
    drop(task);
    release_dropped(cx);

    assert_eq!(draft_text(&app, cx).as_deref(), Some("Plan my week"));
    let id = TASK.parse::<TaskId>().unwrap();
    let reopened = cx.new(|cx| {
        let task = cx.new(|cx| TaskModel::new(id, app.clone(), cx));
        ComposerState::new(task, cx)
    });
    reopened.read_with(cx, |composer, _| {
        assert_eq!(composer.text(), "Plan my week");
        assert_eq!(composer.cursor(), "Plan my week".len());
        assert_eq!(composer.attachments(), std::slice::from_ref(&report));
    });
}

#[gpui::test]
fn a_refused_message_goes_back_into_the_draft_after_what_was_typed_since(cx: &mut TestAppContext) {
    let (fake, release, arrived) = refusing_when_released();
    let (composer, _runtime) = connected(&fake, cx);
    let task = composer.read_with(cx, |composer, _| composer.task().clone());
    let app = task.read_with(cx, |task, _| task.app().clone());
    composer.update(cx, |composer, cx| {
        composer.send("Plan my week".to_owned(), cx);
    });
    wait_until(cx, |_| arrived.load(Ordering::SeqCst));
    type_text(&composer, "And Friday", cx);

    release.send(()).unwrap();
    wait_until(cx, |cx| task.read_with(cx, |task, _| !task.is_sending()));
    cx.run_until_parked();
    // The open field keeps what was typed since as the draft.
    assert_eq!(draft_text(&app, cx).as_deref(), Some("And Friday"));

    drop(composer);
    drop(task);
    release_dropped(cx);

    assert_eq!(
        draft_text(&app, cx).as_deref(),
        Some("And Friday\n\nPlan my week")
    );
}

#[gpui::test]
fn a_message_refused_after_its_task_closed_comes_back_in_its_draft(cx: &mut TestAppContext) {
    let (fake, release, arrived) = refusing_when_released();
    let (composer, _runtime) = connected(&fake, cx);
    let task = composer.read_with(cx, |composer, _| composer.task().clone());
    let app = task.read_with(cx, |task, _| task.app().clone());
    composer.update(cx, |composer, cx| {
        composer.send("Plan my week".to_owned(), cx);
    });
    wait_until(cx, |_| arrived.load(Ordering::SeqCst));

    // The user clicks another Task before the daemon answers.
    drop(composer);
    drop(task);
    release_dropped(cx);
    assert_eq!(draft_text(&app, cx), None);

    release.send(()).unwrap();
    wait_until(cx, |cx| draft_text(&app, cx).is_some());
    assert_eq!(draft_text(&app, cx).as_deref(), Some("Plan my week"));
}

/// A daemon that finds one file named after each query, and holds its answer
/// about `slow` until the sender returned with it is dropped.
fn finder(slow: &'static str) -> (FakeDaemon, Sender<()>) {
    let (release, hold) = gate();
    let fake = FakeDaemon::start(move |request| match request["type"].as_str() {
        Some("find_files") => {
            let query = request["query"].as_str().unwrap_or_default().to_owned();
            if query == slow {
                hold();
            }
            files(&[&format!("{query}.md")])
        }
        _ => refused("unsupported", "not in this test"),
    });
    (fake, release)
}

/// A pick is also in the draft at once, for a Task left right after.
#[gpui::test]
fn an_at_sign_searches_once_typing_pauses_and_a_pick_inserts_the_mention(cx: &mut TestAppContext) {
    let (fake, _release) = finder("");
    let (composer, _runtime) = connected(&fake, cx);

    type_text(&composer, "read @a", cx);
    type_text(&composer, "read @ab", cx);
    type_text(&composer, "read @abc", cx);
    assert!(searching(&composer, cx));
    cx.executor().advance_clock(SEARCH_DELAY);
    wait_until(cx, |cx| !searching(&composer, cx));

    assert_eq!(listed(&composer, cx), Some((vec!["abc.md".to_owned()], 0)));
    assert_eq!(
        fake.requests("find_files"),
        [json!({"type": "find_files", "task": TASK, "query": "abc", "limit": 20})]
    );

    let picked = composer.update(cx, |composer, cx| composer.pick(0, cx));
    assert_eq!(
        picked.map(|edit| edit.text),
        Some("read @abc.md ".to_owned())
    );
    assert_eq!(listed(&composer, cx), None);
    let app = composer.read_with(cx, |composer, cx| composer.task().read(cx).app().clone());
    assert_eq!(draft_text(&app, cx).as_deref(), Some("read @abc.md "));
}

#[gpui::test]
fn enter_picks_nothing_while_the_files_listed_are_for_what_was_typed_before(
    cx: &mut TestAppContext,
) {
    let (fake, _release) = finder("");
    let (composer, _runtime) = connected(&fake, cx);
    type_text(&composer, "@rep", cx);
    cx.executor().advance_clock(SEARCH_DELAY);
    wait_until(cx, |cx| !searching(&composer, cx));

    type_text(&composer, "@report", cx);
    assert!(searching(&composer, cx));
    let picked = composer.update(cx, ComposerState::pick_selected);
    assert_eq!(picked, None);

    cx.executor().advance_clock(SEARCH_DELAY);
    wait_until(cx, |cx| !searching(&composer, cx));
    let picked = composer.update(cx, ComposerState::pick_selected);
    assert_eq!(picked.map(|edit| edit.text), Some("@report.md ".to_owned()));
}

/// The answer about "a" is let go after "@ab" is typed, and given time to
/// arrive.
#[gpui::test]
fn files_found_for_what_was_typed_before_are_dropped(cx: &mut TestAppContext) {
    let (fake, release) = finder("a");
    let (composer, _runtime) = connected(&fake, cx);

    type_text(&composer, "@a", cx);
    cx.executor().advance_clock(SEARCH_DELAY);
    cx.run_until_parked();
    type_text(&composer, "@ab", cx);
    drop(release);
    let released = Instant::now();
    wait_until(cx, |_| released.elapsed() > Duration::from_millis(300));
    assert_eq!(listed(&composer, cx), Some((Vec::new(), 0)));
    assert!(searching(&composer, cx));

    cx.executor().advance_clock(SEARCH_DELAY);
    wait_until(cx, |cx| !searching(&composer, cx));
    assert_eq!(listed(&composer, cx), Some((vec!["ab.md".to_owned()], 0)));
}

#[gpui::test]
fn picking_a_model_asks_the_daemon_once(cx: &mut TestAppContext) {
    let fake = FakeDaemon::start(|request| match request["type"].as_str() {
        Some("set_model") => done(),
        _ => refused("unsupported", "not in this test"),
    });
    let (composer, _runtime) = connected(&fake, cx);
    let task = composer.read_with(cx, |composer, _| composer.task().clone());

    composer.update(cx, |composer, cx| {
        // Already Claude Code's default: nothing to ask.
        composer.set_model(None, cx);
        composer.set_model(Some("opus".to_owned()), cx);
        composer.set_model(Some("opus".to_owned()), cx);
    });
    task.read_with(cx, |task, _| assert!(task.is_changing_model()));
    wait_until(cx, |cx| {
        task.read_with(cx, |task, _| !task.is_changing_model())
    });

    task.read_with(cx, |task, _| assert_eq!(task.error(), None));
    assert_eq!(
        fake.requests("set_model"),
        [json!({"type": "set_model", "task": TASK, "model": "opus"})]
    );
}

#[gpui::test]
fn picking_another_harness_s_model_moves_the_task_there_once(cx: &mut TestAppContext) {
    let fake = FakeDaemon::start(|request| match request["type"].as_str() {
        Some("set_harness" | "set_model") => done(),
        _ => refused("unsupported", "not in this test"),
    });
    let (composer, _runtime) = connected(&fake, cx);
    let task = composer.read_with(cx, |composer, _| composer.task().clone());

    task.update(cx, |task, cx| {
        task.move_to(Harness::Codex, Some("gpt-6".to_owned()), None, cx);
        // A second pick while the first is on its way: nothing more to ask.
        task.move_to(Harness::Codex, Some("gpt-6".to_owned()), None, cx);
    });
    task.read_with(cx, |task, _| assert!(task.is_changing_model()));
    wait_until(cx, |cx| {
        task.read_with(cx, |task, _| !task.is_changing_model())
    });

    task.read_with(cx, |task, _| assert_eq!(task.error(), None));
    assert_eq!(
        fake.requests("set_harness"),
        [json!({"type": "set_harness", "task": TASK, "harness": "codex"})]
    );
    assert_eq!(
        fake.requests("set_model"),
        [json!({"type": "set_model", "task": TASK, "model": "gpt-6"})]
    );
}

#[gpui::test]
fn moving_to_another_harness_at_its_default_level_follows_it(cx: &mut TestAppContext) {
    let fake = FakeDaemon::start(|request| match request["type"].as_str() {
        Some("set_harness" | "set_model" | "set_thinking_level") => done(),
        _ => refused("unsupported", "not in this test"),
    });
    let (composer, _runtime) = connected(&fake, cx);
    let task = composer.read_with(cx, |composer, _| composer.task().clone());

    task.update(cx, |task, cx| {
        task.move_to(Harness::Codex, None, Some(None), cx);
    });
    wait_until(cx, |cx| {
        task.read_with(cx, |task, _| !task.is_changing_model())
    });

    task.read_with(cx, |task, _| assert_eq!(task.error(), None));
    let levels = fake.requests("set_thinking_level");
    assert_eq!(levels.len(), 1);
    assert_eq!(levels[0]["level"], serde_json::Value::Null);
}

#[gpui::test]
fn a_harness_the_daemon_refuses_says_why(cx: &mut TestAppContext) {
    let fake = FakeDaemon::start(|_| refused("failed", "the first message went"));
    let (composer, _runtime) = connected(&fake, cx);
    let task = composer.read_with(cx, |composer, _| composer.task().clone());

    task.update(cx, |task, cx| task.move_to(Harness::Codex, None, None, cx));
    wait_until(cx, |cx| {
        task.read_with(cx, |task, _| !task.is_changing_model())
    });

    task.read_with(cx, |task, _| {
        assert!(
            task.error()
                .is_some_and(|error| error.starts_with("Couldn't change the agent"))
        );
    });
}

#[gpui::test]
fn picking_a_model_and_level_asks_for_the_model_then_the_level(cx: &mut TestAppContext) {
    let fake = FakeDaemon::start(|request| match request["type"].as_str() {
        Some("set_model" | "set_thinking_level") => done(),
        _ => refused("unsupported", "not in this test"),
    });
    let (composer, _runtime) = connected(&fake, cx);
    let task = composer.read_with(cx, |composer, _| composer.task().clone());

    composer.update(cx, |composer, cx| {
        // What the Task already runs on: nothing to ask.
        composer.set_model_and_level(None, None, cx);
        composer.set_model_and_level(Some("opus".to_owned()), Some(ThinkingLevel::Xhigh), cx);
    });
    task.read_with(cx, |task, _| assert!(task.is_changing_model()));
    wait_until(cx, |cx| {
        task.read_with(cx, |task, _| !task.is_changing_model())
    });

    task.read_with(cx, |task, _| assert_eq!(task.error(), None));
    assert_eq!(
        fake.requests("set_model"),
        [json!({"type": "set_model", "task": TASK, "model": "opus"})]
    );
    assert_eq!(
        fake.requests("set_thinking_level"),
        [json!({"type": "set_thinking_level", "task": TASK, "level": "xhigh"})]
    );
    assert!(fake.id_of("set_model") < fake.id_of("set_thinking_level"));
}

#[gpui::test]
fn a_new_level_on_the_same_model_asks_only_for_the_level(cx: &mut TestAppContext) {
    let fake = FakeDaemon::start(|request| match request["type"].as_str() {
        Some("set_thinking_level") => done(),
        _ => refused("unsupported", "not in this test"),
    });
    let (composer, _runtime) = connected(&fake, cx);
    let task = composer.read_with(cx, |composer, _| composer.task().clone());

    composer.update(cx, |composer, cx| {
        composer.set_model_and_level(None, Some(ThinkingLevel::Low), cx);
    });
    wait_until(cx, |cx| {
        task.read_with(cx, |task, _| !task.is_changing_model())
    });

    task.read_with(cx, |task, _| assert_eq!(task.error(), None));
    assert_eq!(fake.requests("set_model"), Vec::<serde_json::Value>::new());
    assert_eq!(
        fake.requests("set_thinking_level"),
        [json!({"type": "set_thinking_level", "task": TASK, "level": "low"})]
    );
}

#[gpui::test]
fn a_level_the_daemon_refuses_says_why(cx: &mut TestAppContext) {
    let fake = FakeDaemon::start(|request| match request["type"].as_str() {
        Some("set_thinking_level") => refused("invalid_request", "no such level"),
        _ => refused("unsupported", "not in this test"),
    });
    let (composer, _runtime) = connected(&fake, cx);
    let task = composer.read_with(cx, |composer, _| composer.task().clone());

    composer.update(cx, |composer, cx| {
        composer.set_model_and_level(None, Some(ThinkingLevel::Max), cx);
    });
    wait_until(cx, |cx| {
        task.read_with(cx, |task, _| !task.is_changing_model())
    });

    task.read_with(cx, |task, _| {
        assert_eq!(
            task.error(),
            Some("Couldn't change the thinking level. Try again. (no such level)")
        );
    });
}

#[gpui::test]
fn a_level_refused_after_the_model_changed_says_the_level_failed(cx: &mut TestAppContext) {
    let fake = FakeDaemon::start(|request| match request["type"].as_str() {
        Some("set_model") => done(),
        Some("set_thinking_level") => refused("invalid_request", "no such level"),
        _ => refused("unsupported", "not in this test"),
    });
    let (composer, _runtime) = connected(&fake, cx);
    let task = composer.read_with(cx, |composer, _| composer.task().clone());

    composer.update(cx, |composer, cx| {
        composer.set_model_and_level(Some("opus".to_owned()), Some(ThinkingLevel::Max), cx);
    });
    wait_until(cx, |cx| {
        task.read_with(cx, |task, _| !task.is_changing_model())
    });

    assert_eq!(fake.requests("set_model").len(), 1);
    task.read_with(cx, |task, _| {
        assert_eq!(
            task.error(),
            Some("Couldn't change the thinking level. Try again. (no such level)")
        );
    });
}

#[gpui::test]
fn a_model_refused_with_a_level_says_the_model_failed_and_asks_no_level(cx: &mut TestAppContext) {
    let fake = FakeDaemon::start(|request| match request["type"].as_str() {
        Some("set_model") => refused("invalid_request", "no such model"),
        Some("set_thinking_level") => done(),
        _ => refused("unsupported", "not in this test"),
    });
    let (composer, _runtime) = connected(&fake, cx);
    let task = composer.read_with(cx, |composer, _| composer.task().clone());

    composer.update(cx, |composer, cx| {
        composer.set_model_and_level(Some("opus".to_owned()), Some(ThinkingLevel::Max), cx);
    });
    wait_until(cx, |cx| {
        task.read_with(cx, |task, _| !task.is_changing_model())
    });

    assert_eq!(fake.requests("set_thinking_level").len(), 0);
    task.read_with(cx, |task, _| {
        assert_eq!(
            task.error(),
            Some("Couldn't change the model. Try again. (no such model)")
        );
    });
}

#[gpui::test]
fn without_a_daemon_the_file_popup_says_why(cx: &mut TestAppContext) {
    let (composer, _runtime) = offline(cx);

    type_text(&composer, "@", cx);
    cx.executor().advance_clock(SEARCH_DELAY);
    cx.run_until_parked();

    composer.read_with(cx, |composer, _| {
        let Some(Suggestions::Files {
            files,
            searching,
            failed,
        }) = composer.popup().map(super::Popup::suggestions)
        else {
            panic!("the file popup is open");
        };
        assert!(files.is_empty() && !searching);
        assert_eq!(
            failed.as_deref(),
            Some(crate::state::app::NOT_CONNECTED.get())
        );
    });
}
