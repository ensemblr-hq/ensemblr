use std::path::PathBuf;

use concierge_core::{AccountChoice, Harness, TaskId};
use gpui::{AppContext as _, Entity, TestAppContext};
use serde_json::json;
use tempfile::TempDir;
use tokio::runtime::Runtime;

use super::QuickPanelState;
use crate::model::attachments::NO_FOLDERS_QUICK;
use crate::model::draft::DraftFor;
use crate::model::grants::HELD_BACK;
use crate::model::quick::Phase;
use crate::runtime::{self, Io};
use crate::state::app::tests::connected;
use crate::state::app::{AppState, ListFeed, NOT_CONNECTED};
use crate::state::fake_daemon::{FakeDaemon, done, refused, wait_until};

fn panel(cx: &mut TestAppContext) -> (Entity<AppState>, Entity<QuickPanelState>, Runtime) {
    let runtime = runtime::start().unwrap();
    let io = Io::new(runtime.handle().clone());
    let app = cx.new(|_| AppState::new(io));
    let panel = cx.new(|_| QuickPanelState::new(app.clone()));
    (app, panel, runtime)
}

fn chat_id() -> TaskId {
    "0190f0e2-6c1e-7b1a-9f00-000000000001".parse().unwrap()
}

#[gpui::test]
fn a_question_without_the_daemon_keeps_its_text_and_says_why(cx: &mut TestAppContext) {
    let (_app, panel, _runtime) = panel(cx);

    panel.update(cx, |panel, cx| {
        panel.submit("What's on my calendar?", cx);
    });
    cx.run_until_parked();

    panel.read_with(cx, |panel, cx| {
        assert_eq!(panel.phase(), Phase::Idle);
        assert_eq!(panel.question(), Some("What's on my calendar?"));
        assert_eq!(panel.error(cx), Some(NOT_CONNECTED.get()));
        assert!(!panel.is_busy(cx));
    });
}

#[gpui::test]
fn while_a_session_runs_a_first_question_makes_no_chat_and_says_why(cx: &mut TestAppContext) {
    let (app, panel, _runtime) = panel(cx);
    app.update(cx, |app, cx| {
        app.set_computer_use_session(Some(chat_id()), cx);
    });

    panel.update(cx, |panel, cx| {
        panel.submit("What's on my calendar?", cx);
    });
    cx.run_until_parked();

    panel.read_with(cx, |panel, cx| {
        assert_eq!(panel.phase(), Phase::Idle);
        assert_eq!(panel.question(), Some("What's on my calendar?"));
        assert_eq!(panel.error(cx), Some(HELD_BACK.get()));
        assert_eq!(panel.chat_id(cx), None);
    });
    app.read_with(cx, |app, _| assert_eq!(app.error(), None));
}

#[gpui::test]
fn while_another_task_uses_the_computer_a_later_question_stays_unsent(cx: &mut TestAppContext) {
    let (app, panel, _runtime) = panel(cx);
    panel.update(cx, |panel, cx| {
        panel.question = Some("Plan my week".to_owned());
        panel.created(Ok(chat_id()), cx);
    });
    let other = "0190f0e2-6c1e-7b1a-9f00-000000000002".parse().unwrap();
    app.update(cx, |app, cx| app.set_computer_use_session(Some(other), cx));

    panel.update(cx, |panel, cx| panel.submit("And the weekend?", cx));
    cx.run_until_parked();

    panel.read_with(cx, |panel, cx| {
        assert_eq!(panel.error(cx), Some(HELD_BACK.get()));
        assert_eq!(panel.question(), Some("And the weekend?"));
        assert_eq!(panel.phase(), Phase::Answering);
    });
}

#[gpui::test]
fn an_empty_question_asks_nothing(cx: &mut TestAppContext) {
    let (_app, panel, _runtime) = panel(cx);

    panel.update(cx, |panel, cx| panel.submit("   \n", cx));

    panel.read_with(cx, |panel, cx| {
        assert_eq!(panel.phase(), Phase::Idle);
        assert_eq!(panel.question(), None);
        assert_eq!(panel.error(cx), None);
    });
}

#[gpui::test]
fn the_chat_stays_out_of_the_main_window_until_it_pops_out(cx: &mut TestAppContext) {
    let (app, panel, _runtime) = panel(cx);

    panel.update(cx, |panel, cx| {
        panel.question = Some("Plan my week".to_owned());
        panel.phase = Phase::Asking;
        panel.created(Ok(chat_id()), cx);
    });

    app.read_with(cx, |app, _| assert_eq!(app.selected(), None));
    panel.read_with(cx, |panel, cx| {
        assert_eq!(panel.chat_id(cx), Some(chat_id()));
        // No daemon took the question, so the panel says so and keeps
        // showing the Chat.
        assert_eq!(panel.error(cx), Some(NOT_CONNECTED.get()));
        assert_eq!(panel.phase(), Phase::Answering);
    });

    let popped = panel.update(cx, |panel, cx| panel.pop_out(cx));

    assert_eq!(popped, Some(chat_id()));
    app.read_with(cx, |app, _| assert_eq!(app.selected(), Some(chat_id())));
}

#[gpui::test]
fn a_closed_panels_draft_comes_back_in_the_next_panel(cx: &mut TestAppContext) {
    let (app, panel, _runtime) = panel(cx);
    panel.update(cx, |panel, cx| {
        panel.edited("Plan my week", 4, cx);
        panel.add_attachments(vec![PathBuf::from("/tmp/calendar.ics")], cx);
    });
    cx.run_until_parked();
    drop(panel);

    let next = cx.new(|_| QuickPanelState::new(app.clone()));
    let draft = next.update(cx, QuickPanelState::restore);

    assert_eq!(draft.text(), "Plan my week");
    assert_eq!(draft.cursor(), 4);
    next.read_with(cx, |next, _| {
        assert_eq!(next.attachments(), [PathBuf::from("/tmp/calendar.ics")]);
    });
}

#[gpui::test]
fn a_first_question_leaves_the_new_chats_draft_and_comes_back_when_it_cant_go_out(
    cx: &mut TestAppContext,
) {
    let (app, panel, _runtime) = panel(cx);
    let new_chat = |cx: &mut TestAppContext| {
        app.read_with(cx, |app, _| {
            app.composer_draft(DraftFor::NewChat)
                .map(|draft| draft.text().to_owned())
        })
    };
    panel.update(cx, |panel, cx| panel.edited("Plan my week", 12, cx));
    assert_eq!(new_chat(cx).as_deref(), Some("Plan my week"));

    panel.update(cx, |panel, cx| panel.submit("Plan my week", cx));
    assert_eq!(new_chat(cx), None);
    cx.run_until_parked();

    // No daemon made the Chat, so the question is still the draft.
    assert_eq!(new_chat(cx).as_deref(), Some("Plan my week"));
}

#[gpui::test]
fn once_the_chat_exists_the_box_holds_the_chats_draft(cx: &mut TestAppContext) {
    let (app, panel, _runtime) = panel(cx);
    panel.update(cx, |panel, cx| {
        panel.question = Some("Plan my week".to_owned());
        panel.created(Ok(chat_id()), cx);
        panel.edited("And the weekend?", 16, cx);
    });

    app.read_with(cx, |app, _| {
        let draft = app.composer_draft(DraftFor::Task(chat_id())).unwrap();
        assert_eq!(draft.text(), "And the weekend?");
        assert_eq!(app.composer_draft(DraftFor::NewChat), None);
    });
}

#[gpui::test]
fn what_was_typed_while_the_question_was_on_its_way_stays_in_the_box(cx: &mut TestAppContext) {
    let (_app, panel, _runtime) = panel(cx);
    panel.update(cx, |panel, cx| {
        panel.question = Some("Plan my week".to_owned());
        panel.edited("Plan my week\nAnd the weekend?", 29, cx);
        panel.sent(cx);
    });
    panel.read_with(cx, |panel, _| {
        assert_eq!(panel.text, "Plan my week\nAnd the weekend?");
    });

    panel.update(cx, |panel, cx| {
        panel.edited("Plan my week ", 13, cx);
        panel.sent(cx);
    });
    panel.read_with(cx, |panel, _| assert_eq!(panel.text, ""));
}

#[gpui::test]
fn what_was_typed_while_the_chat_was_made_is_kept_and_moves_to_the_chat(cx: &mut TestAppContext) {
    let (app, panel, _runtime) = panel(cx);
    let draft = |owner, cx: &mut TestAppContext| {
        app.read_with(cx, |app, _| {
            app.composer_draft(owner).map(|d| d.text().to_owned())
        })
    };
    panel.update(cx, |panel, cx| {
        panel.question = Some("Plan my week".to_owned());
        panel.creating = true;
        panel.edited("And the weekend?", 16, cx);
    });
    assert_eq!(
        draft(DraftFor::NewChat, cx).as_deref(),
        Some("And the weekend?")
    );

    panel.update(cx, |panel, cx| panel.created(Ok(chat_id()), cx));

    assert_eq!(draft(DraftFor::NewChat, cx), None);
    assert_eq!(
        draft(DraftFor::Task(chat_id()), cx).as_deref(),
        Some("And the weekend?")
    );
}

/// A panel whose app reached `fake`, with both Harnesses installed and
/// Claude Code the default.
fn connected_panel(
    fake: &FakeDaemon,
    cx: &mut TestAppContext,
) -> (Entity<QuickPanelState>, Runtime) {
    let runtime = runtime::start().unwrap();
    let client = fake.client(&runtime, cx);
    let app = cx.new(|_| AppState::new(Io::new(runtime.handle().clone())));
    app.update(cx, |app, cx| {
        app.receive(
            ListFeed::Connected {
                client,
                tasks: Vec::new(),
            },
            cx,
        );
        app.take_in_harnesses(Harness::ALL.to_vec(), Some(Harness::ClaudeCode), cx);
    });
    let panel = cx.new(|_| QuickPanelState::new(app));
    (panel, runtime)
}

#[gpui::test]
fn the_first_question_makes_its_chat_on_the_harness_picked_for_it(cx: &mut TestAppContext) {
    let fake = FakeDaemon::start(|_| refused("unsupported", "not in this test"));
    let (panel, _runtime) = connected_panel(&fake, cx);
    panel.read_with(cx, |panel, cx| {
        assert_eq!(panel.offered_harnesses(cx), Harness::ALL);
        assert_eq!(panel.harness(cx), Some(Harness::ClaudeCode));
    });

    panel.update(cx, |panel, cx| panel.pick_harness(Harness::Codex, cx));
    panel.read_with(cx, |panel, cx| {
        assert_eq!(panel.harness(cx), Some(Harness::Codex));
    });
    panel.update(cx, |panel, cx| panel.submit("Plan my week", cx));
    wait_until(cx, |cx| panel.read_with(cx, |panel, cx| !panel.is_busy(cx)));

    let started = fake.requests("create_task");
    assert_eq!(started.len(), 1);
    assert_eq!(started[0]["harness"], json!("codex"));
    // The daemon refused the Chat, so the pick stays for the next try.
    panel.read_with(cx, |panel, cx| {
        assert_eq!(panel.harness(cx), Some(Harness::Codex));
    });
}

const WORK: &str = "0190f0e2-6c1e-7b1a-9f00-0000000000a2";
const HOME: &str = "0190f0e2-6c1e-7b1a-9f00-0000000000a1";

/// Signs the panel's app in to the Accounts `ids`, earliest first.
fn sign_in(panel: &Entity<QuickPanelState>, ids: &[&str], cx: &mut TestAppContext) {
    let app = panel.read_with(cx, |panel, _| panel.app.clone());
    let entries: Vec<_> = ids
        .iter()
        .map(|id| concierge_client::AccountEntry {
            account: id.parse().unwrap(),
            server: format!("https://{id}.example"),
            email: "ada@example.com".to_owned(),
            alias: None,
            machines: Vec::new(),
            problem: None,
            sync: None,
            signed_out_elsewhere: false,
        })
        .collect();
    app.update(cx, |app, cx| app.take_in_accounts(&entries, cx));
}

#[gpui::test]
fn no_account_is_offered_until_the_machine_has_two(cx: &mut TestAppContext) {
    let fake = FakeDaemon::start(|_| refused("unsupported", "not in this test"));
    let (panel, _runtime) = connected_panel(&fake, cx);
    panel.read_with(cx, |panel, cx| {
        assert_eq!(panel.offered_accounts(cx), []);
        assert_eq!(panel.account(cx), AccountChoice::ThisMachineOnly);
    });

    sign_in(&panel, &[WORK], cx);

    panel.read_with(cx, |panel, cx| {
        assert_eq!(panel.offered_accounts(cx), []);
        // The first Account until the daemon names a Default Account.
        assert_eq!(
            panel.account(cx),
            AccountChoice::Account(WORK.parse().unwrap())
        );
    });

    sign_in(&panel, &[WORK, HOME], cx);

    panel.read_with(cx, |panel, cx| {
        assert_eq!(
            panel.offered_accounts(cx),
            [
                AccountChoice::Account(WORK.parse().unwrap()),
                AccountChoice::Account(HOME.parse().unwrap()),
                AccountChoice::ThisMachineOnly
            ]
        );
    });

    // A pick made with two Accounts doesn't outlive the chip.
    panel.update(cx, |panel, cx| {
        panel.pick_account(AccountChoice::ThisMachineOnly, cx);
    });
    sign_in(&panel, &[WORK], cx);
    panel.read_with(cx, |panel, cx| {
        assert_eq!(
            panel.account(cx),
            AccountChoice::Account(WORK.parse().unwrap())
        );
    });
}

#[gpui::test]
fn the_first_question_makes_its_chat_in_the_account_picked_for_it(cx: &mut TestAppContext) {
    let fake = FakeDaemon::start(|_| refused("unsupported", "not in this test"));
    let (panel, _runtime) = connected_panel(&fake, cx);
    sign_in(&panel, &[WORK, HOME], cx);

    panel.update(cx, |panel, cx| {
        panel.pick_account(AccountChoice::ThisMachineOnly, cx);
        panel.submit("Plan my week", cx);
    });
    wait_until(cx, |cx| panel.read_with(cx, |panel, cx| !panel.is_busy(cx)));

    assert_eq!(
        fake.requests("create_task")[0]["account"],
        json!("this-machine")
    );
}

#[gpui::test]
fn without_a_pick_the_chat_starts_on_the_default_harness(cx: &mut TestAppContext) {
    let fake = FakeDaemon::start(|_| refused("unsupported", "not in this test"));
    let (panel, _runtime) = connected_panel(&fake, cx);

    panel.update(cx, |panel, cx| panel.submit("Plan my week", cx));
    wait_until(cx, |cx| panel.read_with(cx, |panel, cx| !panel.is_busy(cx)));

    assert_eq!(
        fake.requests("create_task")[0]["harness"],
        json!("claude-code")
    );
}

#[gpui::test]
fn no_harness_is_offered_once_the_chat_exists(cx: &mut TestAppContext) {
    let fake = FakeDaemon::start(|_| refused("unsupported", "not in this test"));
    let (panel, _runtime) = connected_panel(&fake, cx);

    panel.update(cx, |panel, cx| {
        panel.question = Some("Plan my week".to_owned());
        panel.created(Ok(chat_id()), cx);
    });

    panel.read_with(cx, |panel, cx| {
        assert_eq!(panel.offered_harnesses(cx), []);
    });
}

#[gpui::test]
fn nothing_pops_out_before_there_is_a_chat(cx: &mut TestAppContext) {
    let (app, panel, _runtime) = panel(cx);

    let popped = panel.update(cx, |panel, cx| panel.pop_out(cx));

    assert_eq!(popped, None);
    app.read_with(cx, |app, _| assert_eq!(app.selected(), None));
}

/// A file of its own to attach, in a directory kept for the test.
fn a_file(name: &str) -> (TempDir, PathBuf) {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join(name);
    std::fs::write(&path, name).unwrap();
    (directory, path)
}

#[gpui::test]
fn attachments_alone_ask_and_stay_when_the_question_cant_go_out(cx: &mut TestAppContext) {
    let (_app, panel, _runtime) = panel(cx);
    let (_directory, report) = a_file("report.pdf");
    panel.update(cx, |panel, cx| {
        panel.add_attachments(vec![report.clone()], cx);
    });
    cx.run_until_parked();

    panel.update(cx, |panel, cx| panel.submit("", cx));
    cx.run_until_parked();

    panel.read_with(cx, |panel, cx| {
        assert_eq!(panel.question(), Some(""));
        assert_eq!(panel.error(cx), Some(NOT_CONNECTED.get()));
        assert_eq!(panel.attachments(), std::slice::from_ref(&report));
    });
}

#[gpui::test]
fn a_question_takes_its_attachments_and_they_clear_once_it_is_in_the_chat(cx: &mut TestAppContext) {
    let fake = FakeDaemon::start(|request| match request["type"].as_str() {
        Some("send_message") => done(),
        _ => refused("unsupported", "not in this test"),
    });
    let (app, _runtime) = connected(&fake, cx);
    let panel = cx.new(|_| QuickPanelState::new(app.clone()));
    let (_directory, report) = a_file("report.pdf");
    panel.update(cx, |panel, cx| {
        panel.created(Ok(chat_id()), cx);
        panel.add_attachments(vec![report.clone()], cx);
    });
    cx.run_until_parked();

    panel.update(cx, |panel, cx| panel.submit("Summarise this", cx));
    wait_until(cx, |cx| {
        panel.read_with(cx, |panel, _| panel.attachments().is_empty())
    });

    assert_eq!(
        fake.requests("send_message"),
        [json!({
            "type": "send_message",
            "task": chat_id().to_string(),
            "text": "Summarise this",
            "attachments": [report],
        "without_unmapped": false,
        })]
    );
}

#[gpui::test]
fn a_question_waits_for_a_picture_still_being_pasted(cx: &mut TestAppContext) {
    let (_app, panel, _runtime) = panel(cx);
    let picture = PathBuf::from("/tmp/pasted.png");

    panel.update(cx, |panel, cx| {
        let pasting = gpui::Task::ready(Some(Ok(vec![picture.clone()])));
        panel.take_in_paste(pasting, cx);
        panel.submit("What is this?", cx);
    });
    panel.read_with(cx, |panel, _| assert_eq!(panel.question(), None));

    cx.run_until_parked();
    panel.update(cx, |panel, cx| {
        assert_eq!(panel.attachments(), std::slice::from_ref(&picture));
        panel.submit("What is this?", cx);
    });
    panel.read_with(cx, |panel, _| {
        assert_eq!(panel.question(), Some("What is this?"));
    });
}

#[gpui::test]
fn a_dropped_folder_is_turned_away_with_the_panels_own_words_and_the_files_stay(
    cx: &mut TestAppContext,
) {
    let (_app, panel, _runtime) = panel(cx);
    let (directory, report) = a_file("report.pdf");

    panel.update(cx, |panel, cx| {
        panel.add_attachments(vec![report.clone(), directory.path().to_path_buf()], cx);
    });
    cx.run_until_parked();

    panel.read_with(cx, |panel, _| {
        assert_eq!(panel.attachments(), std::slice::from_ref(&report));
        assert_eq!(panel.attachment_problem(), Some(NO_FOLDERS_QUICK.get()));
    });
    assert!(!NO_FOLDERS_QUICK.get().contains("under the composer"));
}
