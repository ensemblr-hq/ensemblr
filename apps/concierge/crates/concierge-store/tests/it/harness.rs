//! A Task's Harness changes until its conversation starts, and every
//! Machine agrees on where it ended up (ADR 0088).

#![expect(
    clippy::unwrap_used,
    reason = "helpers outside #[test] functions fail the test by panicking"
)]

use crate::common::{own_after};
use crate::common::{deliver, store, store_at, task, task_id};
use concierge_core::{AccountId, EmailAddress, Harness, Model, SessionId, TaskId, ThinkingLevel};
use concierge_event::{Author, Event, TaskActivity, TaskEvent};
use concierge_store::{SharedEvent, Store, TaskSummary};
use uuid::Uuid;

fn to_codex(task: TaskId) -> Event {
    Event::Task(TaskEvent::HarnessChanged {
        task,
        harness: Harness::Codex,
        model: None,
        level: None,
    })
}

fn to_claude_code_on_opus(task: TaskId) -> Event {
    Event::Task(TaskEvent::HarnessChanged {
        task,
        harness: Harness::ClaudeCode,
        model: Some(Model::new("opus").unwrap()),
        level: Some(ThinkingLevel::High),
    })
}

fn message(task: TaskId) -> Event {
    Event::Activity(TaskActivity::Message {
        task,
        author: Author::User,
        text: "Sort my receipts".to_owned(),
        attachments: Vec::new(),
        mentions: Vec::new(),
        subagent: None,
    })
}

fn summary(store: &Store) -> TaskSummary {
    store.reader().unwrap().task(task_id(1)).unwrap().unwrap()
}

#[test]
fn a_harness_change_before_the_first_message_moves_the_task_and_its_model() {
    let (_dir, mut store, _) = store();
    let on_sonnet = task(1)
        .with_model(Some(Model::new("sonnet").unwrap()))
        .with_thinking_level(Some(ThinkingLevel::Low));
    store
        .append(Event::Task(TaskEvent::Created(on_sonnet)))
        .unwrap();

    store.append(to_codex(task_id(1))).unwrap();

    let codex = summary(&store);
    assert_eq!(codex.task.harness(), Harness::Codex);
    assert_eq!(codex.task.model(), None);
    assert_eq!(codex.task.thinking_level(), None);
    assert!(!codex.conversation_started);

    store.append(to_claude_code_on_opus(task_id(1))).unwrap();

    let back = summary(&store);
    assert_eq!(back.task.harness(), Harness::ClaudeCode);
    assert_eq!(back.task.model().map(Model::as_str), Some("opus"));
    assert_eq!(back.task.thinking_level(), Some(ThinkingLevel::High));
}

#[test]
fn a_task_can_move_to_pi_before_the_first_message() {
    let (_dir, mut store, _) = store();
    let on_sonnet = task(1).with_model(Some(Model::new("sonnet").unwrap()));
    store
        .append(Event::Task(TaskEvent::Created(on_sonnet)))
        .unwrap();

    store
        .append(Event::Task(TaskEvent::HarnessChanged {
            task: task_id(1),
            harness: Harness::Pi,
            model: None,
            level: None,
        }))
        .unwrap();

    let pi = summary(&store);
    assert_eq!(pi.task.harness(), Harness::Pi);
    assert_eq!(pi.task.model(), None);
}

#[test]
fn the_first_message_fixes_the_harness() {
    let (_dir, mut store, _) = store();
    store
        .append(Event::Task(TaskEvent::Created(task(1))))
        .unwrap();
    store.append(message(task_id(1))).unwrap();

    store.append(to_codex(task_id(1))).unwrap();

    let after = summary(&store);
    assert!(after.conversation_started);
    assert_eq!(after.task.harness(), Harness::ClaudeCode);
}

#[test]
fn a_session_the_harness_started_fixes_it_too() {
    let (_dir, mut store, _) = store();
    store
        .append(Event::Task(TaskEvent::Created(
            task(1).with_harness(Harness::Codex),
        )))
        .unwrap();
    store
        .append(Event::Task(TaskEvent::SessionStarted {
            task: task_id(1),
            session: SessionId::from_uuid(Uuid::from_u128(0x900)),
        }))
        .unwrap();

    store.append(to_claude_code_on_opus(task_id(1))).unwrap();

    let after = summary(&store);
    assert!(after.conversation_started);
    assert_eq!(after.task.harness(), Harness::Codex);
}

#[test]
fn a_change_that_crossed_the_first_message_changes_nothing_on_either_machine() {
    let (_a_dir, mut a, a_clock) = store_at(1_000);
    let (_b_dir, mut b, b_clock) = store_at(1_000);
    a.append(Event::Task(TaskEvent::Created(task(1)))).unwrap();
    deliver(&a, &mut b);
    // A sends the first message; B, which hasn't heard of it yet, switches
    // to Codex a moment later.
    a_clock.set(2_000);
    a.append(message(task_id(1))).unwrap();
    b_clock.set(3_000);
    b.append(to_codex(task_id(1))).unwrap();
    assert_eq!(summary(&b).task.harness(), Harness::Codex);

    deliver(&a, &mut b);
    deliver(&b, &mut a);

    for store in [&a, &b] {
        let after = summary(store);
        assert!(after.conversation_started);
        assert_eq!(after.task.harness(), Harness::ClaudeCode);
    }
}

#[test]
fn a_change_rebuilt_after_its_task_rebuilds_the_same_way() {
    let (dir, mut store, _) = store();
    store
        .append(Event::Task(TaskEvent::Created(task(1))))
        .unwrap();
    store.append(to_codex(task_id(1))).unwrap();
    store.append(message(task_id(1))).unwrap();
    store.append(to_claude_code_on_opus(task_id(1))).unwrap();
    let before = summary(&store);
    drop(store);

    let mut reopened = Store::open(dir.path().join("concierge.db")).unwrap();
    reopened.rebuild_projections().unwrap();

    let after = summary(&reopened);
    assert_eq!(after, before);
    assert_eq!(after.task.harness(), Harness::Codex);
}

const ADA: u128 = 0xa1;
const BO: u128 = 0xb0;

fn account(n: u128) -> AccountId {
    AccountId::from_uuid(Uuid::from_u128(n))
}

fn email(n: u128) -> EmailAddress {
    EmailAddress::parse(if n == ADA {
        "ada@example.com"
    } else {
        "bo@example.com"
    })
    .unwrap()
}

/// `from`'s events above `after`, as the shared log carries them, owned by
/// `owner`. Returns them.
fn shared_from(from: &Store, owner: u128, after: u64) -> Vec<SharedEvent> {
    own_after(&from, after, usize::MAX, usize::MAX)
        .unwrap()
        .into_iter()
        .map(|event| SharedEvent::new(event, account(owner), email(owner)))
        .collect()
}

#[test]
fn only_the_account_that_started_a_task_changes_its_harness_and_a_collaborator_keeps_its_own_model()
{
    let (_ada_dir, mut ada, _) = store_at(1_000);
    let (_bo_dir, mut bo, _) = store_at(1_000);
    ada.append(Event::Task(TaskEvent::Created(task(1))))
        .unwrap();
    ada.append(Event::Task(TaskEvent::CollaboratorInvited {
        task: task_id(1),
        account: account(BO),
        email: email(BO),
        public_key: None,
    }))
    .unwrap();
    bo.ingest_shared(shared_from(&ada, ADA, 0)).unwrap();
    // Bo's Machine tries to move Ada's Task to Codex.
    bo.append(to_codex(task_id(1))).unwrap();
    ada.ingest_shared(shared_from(&bo, BO, 0)).unwrap();
    assert_eq!(summary(&ada).task.harness(), Harness::ClaudeCode);

    // Ada moves it to Claude Code on Opus; Bo's copy follows the Harness
    // but starts on its default model.
    ada.append(to_codex(task_id(1))).unwrap();
    ada.append(to_claude_code_on_opus(task_id(1))).unwrap();
    bo.ingest_shared(shared_from(&ada, ADA, 2)).unwrap();

    let theirs = summary(&bo);
    assert_eq!(theirs.task.harness(), Harness::ClaudeCode);
    assert_eq!(theirs.task.model(), None);
    assert_eq!(theirs.task.thinking_level(), None);
    assert_eq!(summary(&ada).task.model().map(Model::as_str), Some("opus"));
}
