//! A Task shared with other Accounts, on the model: what the daemon says of
//! the sharing and of who types, what the user's typing tells the daemon,
//! and the invitations (ADR 0066).

use concierge_client::{Sharing, TaskState, TaskStatus, Update};
use concierge_core::AccountId;
use gpui::{Entity, TestAppContext};

use super::{attached, connected, info};
use crate::state::fake_daemon::{FakeDaemon, done, refused, wait_until};
use crate::state::task::{TaskFeed, TaskModel};

/// A daemon that takes typing and invitations.
fn daemon() -> FakeDaemon {
    FakeDaemon::start(|request| match request["type"].as_str() {
        Some("set_typing" | "remove_collaborator") => done(),
        Some("invite_collaborator") => match request["email"].as_str() {
            Some("ana@example.com") => refused("sync_server", "That is your own address."),
            _ => done(),
        },
        _ => refused("unsupported", "not in this test"),
    })
}

fn shared() -> Sharing {
    Sharing {
        owner: Some("ana@example.com".to_owned()),
        ..Sharing::default()
    }
}

fn share(model: &Entity<TaskModel>, sharing: Sharing, cx: &mut TestAppContext) {
    model.update(cx, |model, cx| {
        model.receive(TaskFeed::Update(Update::SharingChanged { sharing }), cx);
    });
}

fn typed(model: &Entity<TaskModel>, empty: bool, cx: &mut TestAppContext) {
    model.update(cx, |model, cx| model.composing(empty, cx));
}

fn told(fake: &FakeDaemon) -> Vec<bool> {
    fake.requests("set_typing")
        .iter()
        .map(|request| request["typing"].as_bool().unwrap())
        .collect()
}

#[gpui::test]
fn the_daemons_sharing_and_typing_are_kept_from_the_state_and_its_updates(cx: &mut TestAppContext) {
    let (model, _runtime) = attached(cx);
    model.update(cx, |model, cx| {
        model.receive(
            TaskFeed::Attached {
                history: Vec::new(),
                state: Box::new(TaskState {
                    task: info(TaskStatus::Idle),
                    last_entry: None,
                    answers: Vec::new(),
                    partial: None,
                    prompts: Vec::new(),
                    questions: Vec::new(),
                    options: concierge_client::ClaudeOptions::default(),
                    context_window: None,
                    subagents: Vec::new(),
                    held: Vec::new(),
                    waiting: Vec::new(),
                    sharing: shared(),
                    typing: vec!["bo@example.com".to_owned()],
                }),
            },
            cx,
        );
    });
    model.read_with(cx, |model, _| {
        assert_eq!(model.sharing(), &shared());
        assert_eq!(model.typing(), ["bo@example.com".to_owned()]);
    });

    model.update(cx, |model, cx| {
        model.receive(
            TaskFeed::Update(Update::TypingChanged { typing: Vec::new() }),
            cx,
        );
        model.receive(
            TaskFeed::Update(Update::SharingChanged {
                sharing: Sharing::default(),
            }),
            cx,
        );
    });
    model.read_with(cx, |model, _| {
        assert_eq!(model.typing(), Vec::<String>::new());
        assert!(!model.sharing().is_shared());
    });
}

#[gpui::test]
fn typing_in_a_shared_task_is_told_once_then_taken_back_when_the_text_goes(
    cx: &mut TestAppContext,
) {
    let fake = daemon();
    let (model, _runtime) = connected(&fake, cx);
    share(&model, shared(), cx);

    typed(&model, false, cx);
    typed(&model, false, cx);
    typed(&model, false, cx);
    wait_until(cx, |_| !fake.requests("set_typing").is_empty());
    assert_eq!(told(&fake), [true]);

    typed(&model, true, cx);
    wait_until(cx, |_| fake.requests("set_typing").len() == 2);
    assert_eq!(told(&fake), [true, false]);

    // Nothing is left to take back.
    typed(&model, true, cx);
    cx.run_until_parked();
    assert_eq!(told(&fake), [true, false]);
}

#[gpui::test]
fn sending_the_message_takes_the_typing_back(cx: &mut TestAppContext) {
    let fake = FakeDaemon::start(|request| match request["type"].as_str() {
        Some("set_typing" | "send_message") => done(),
        _ => refused("unsupported", "not in this test"),
    });
    let (model, _runtime) = connected(&fake, cx);
    share(&model, shared(), cx);
    typed(&model, false, cx);
    wait_until(cx, |_| !fake.requests("set_typing").is_empty());

    let sent = model.update(cx, |model, cx| {
        model.send(
            "Hello".to_owned(),
            Vec::new(),
            crate::state::task::Refused::StaysInHistory,
            cx,
        )
    });

    assert!(sent);
    wait_until(cx, |_| fake.requests("set_typing").len() == 2);
    assert_eq!(told(&fake), [true, false]);
}

#[gpui::test]
fn a_task_nobody_shares_or_one_the_user_was_removed_from_tells_nobody(cx: &mut TestAppContext) {
    let fake = daemon();
    let (model, _runtime) = connected(&fake, cx);

    typed(&model, false, cx);
    share(
        &model,
        Sharing {
            removed: true,
            ..shared()
        },
        cx,
    );
    typed(&model, false, cx);
    cx.run_until_parked();

    assert_eq!(fake.requests("set_typing"), Vec::<serde_json::Value>::new());
}

#[gpui::test]
fn an_invitation_that_goes_through_is_announced_and_one_refused_says_why(cx: &mut TestAppContext) {
    let fake = daemon();
    let (model, _runtime) = connected(&fake, cx);
    let invited = std::rc::Rc::new(std::cell::Cell::new(0));
    let counter = std::rc::Rc::clone(&invited);
    let _subscription = cx.update(|cx| {
        cx.subscribe(&model, move |_, _: &crate::state::task::Invited, _| {
            counter.set(counter.get() + 1);
        })
    });

    model.update(cx, |model, cx| model.invite("ana@example.com", cx));
    wait_until(cx, |cx| {
        model.read_with(cx, |model, _| !model.is_inviting())
    });
    model.read_with(cx, |model, _| {
        assert_eq!(model.sharing_error(), Some("That is your own address."));
    });
    assert_eq!(invited.get(), 0);

    model.update(cx, |model, cx| model.invite(" bo@example.com ", cx));
    wait_until(cx, |_| invited.get() == 1);
    model.read_with(cx, |model, _| assert_eq!(model.sharing_error(), None));
    assert_eq!(
        fake.requests("invite_collaborator")
            .last()
            .map(|request| request["email"].clone()),
        Some(serde_json::json!("bo@example.com"))
    );
}

#[gpui::test]
fn removing_a_collaborator_asks_the_daemon_for_that_account(cx: &mut TestAppContext) {
    let fake = daemon();
    let (model, _runtime) = connected(&fake, cx);
    let account = "0190f0e2-6c1e-7b1a-9f00-000000000007"
        .parse::<AccountId>()
        .unwrap();

    model.update(cx, |model, cx| model.remove_collaborator(account, cx));
    wait_until(cx, |_| !fake.requests("remove_collaborator").is_empty());

    assert_eq!(
        fake.requests("remove_collaborator")[0]["account"],
        serde_json::json!(account.to_string())
    );
}
