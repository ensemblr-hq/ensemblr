//! Claude's Questions on the Task's model: their answer, or the user's
//! refusal, goes to the daemon.

use concierge_client::{
    Question, QuestionAnswer, QuestionOption, QuestionPrompt, TaskInfo, TaskState, TaskStatus,
};
use concierge_core::{AccessLevel, ApprovalMode, TaskId};
use gpui::{AppContext as _, Entity, TestAppContext};
use serde_json::json;
use tokio::runtime::Runtime;

use crate::runtime::{self, Io};
use crate::state::app::{AppState, ListFeed};
use crate::state::fake_daemon::{FakeDaemon, done, refused, wait_until};
use crate::state::task::{TaskFeed, TaskModel};

const TASK: &str = "0190f0e2-6c1e-7b1a-9f00-000000000001";

fn option(label: &str) -> QuestionOption {
    QuestionOption {
        label: label.to_owned(),
        description: String::new(),
        preview: None,
        recommended: false,
    }
}

fn prompt(request: &str) -> QuestionPrompt {
    QuestionPrompt {
        request: request.to_owned(),
        questions: vec![
            Question {
                question: "Which format?".to_owned(),
                header: "Format".to_owned(),
                multi_select: false,
                options: vec![option("Summary (Recommended)"), option("Full report")],
            },
            Question {
                question: "Which sections?".to_owned(),
                header: "Sections".to_owned(),
                multi_select: true,
                options: vec![option("Totals"), option("Charts")],
            },
        ],
    }
}

/// A Task model waiting on `questions`, talking to `fake` when there is
/// one and to nobody otherwise.
fn waiting(
    fake: Option<&FakeDaemon>,
    questions: Vec<QuestionPrompt>,
    cx: &mut TestAppContext,
) -> (Entity<TaskModel>, Runtime) {
    let runtime = runtime::start().unwrap();
    let io = Io::new(runtime.handle().clone());
    let app = cx.new(|_| AppState::new(io));
    if let Some(fake) = fake {
        let client = fake.client(&runtime, cx);
        app.update(cx, |app, cx| {
            app.receive(
                ListFeed::Connected {
                    client,
                    tasks: Vec::new(),
                },
                cx,
            );
        });
    }
    let id = TASK.parse::<TaskId>().unwrap();
    let model = cx.new(|cx| TaskModel::new(id, app, cx));
    model.update(cx, |model, cx| {
        model.receive(
            TaskFeed::Attached {
                history: Vec::new(),
                state: Box::new(TaskState {
                    task: TaskInfo {
                        id,
                        title: None,
                        archived: false,
                        pinned: None,
                        project: None,
                        folders: Vec::new(),
                        read_only: Vec::new(),
                        access: AccessLevel::FullAccess,
                        grants: Vec::new(),
                        approval_mode: ApprovalMode::Auto,
                        model: None,
                        thinking_level: None,
                        harness: concierge_core::Harness::ClaudeCode,
                        harness_missing: false,
                        can_change_harness: false,
                        status: TaskStatus::AwaitingAnswer,
                        created: 0,
                        last_activity: 0,
                        place: 0,
                        places: Vec::new(),
                        account: concierge_core::AccountChoice::ThisMachineOnly,
                        can_change_account: false,
                        ensemblr_projects: Vec::new(),
                    },
                    last_entry: None,
                    partial: None,
                    prompts: Vec::new(),
                    questions,
                    options: concierge_client::ClaudeOptions::default(),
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
    (model, runtime)
}

/// The ids of the Questions `model` still waits on.
fn waiting_on(model: &Entity<TaskModel>, cx: &mut TestAppContext) -> Vec<String> {
    model.read_with(cx, |model, _| {
        model
            .timeline()
            .questions()
            .iter()
            .map(|prompt| prompt.request.clone())
            .collect()
    })
}

/// Answers q1 with `answer` and returns whether it arrived.
fn send(model: &Entity<TaskModel>, answer: QuestionAnswer, cx: &mut TestAppContext) -> bool {
    let arrived = std::rc::Rc::new(std::cell::Cell::new(None));
    let report = arrived.clone();
    model.update(cx, |model, cx| {
        let sending = model.answer_questions("q1".to_owned(), answer, cx);
        cx.spawn(async move |_, _| report.set(Some(sending.await)))
            .detach();
    });
    wait_until(cx, |_| arrived.get().is_some());
    arrived.get().expect("waited for it")
}

#[gpui::test]
fn declining_tells_the_daemon_the_user_declined(cx: &mut TestAppContext) {
    let fake = FakeDaemon::start(|request| match request["type"].as_str() {
        Some("answer_question") => done(),
        _ => refused("unsupported", "not in this test"),
    });
    let (model, _runtime) = waiting(Some(&fake), vec![prompt("q1")], cx);

    assert!(send(&model, QuestionAnswer::Declined, cx));

    assert_eq!(
        fake.requests("answer_question"),
        [json!({
            "type": "answer_question",
            "task": TASK,
            "request": "q1",
            "answer": {"answer": "declined"},
        })]
    );
}

#[gpui::test]
fn an_answer_the_daemon_refuses_did_not_arrive_and_can_be_sent_again(cx: &mut TestAppContext) {
    let fake = FakeDaemon::start(|request| match request["type"].as_str() {
        Some("answer_question") => refused("internal", "The store is full"),
        _ => refused("unsupported", "not in this test"),
    });
    let (model, _runtime) = waiting(Some(&fake), vec![prompt("q1")], cx);

    assert!(!send(&model, QuestionAnswer::Declined, cx));
    assert!(!send(&model, QuestionAnswer::Declined, cx));

    assert_eq!(fake.requests("answer_question").len(), 2);
    assert_eq!(waiting_on(&model, cx), ["q1"]);
    model.read_with(cx, |model, _| assert_eq!(model.error(), None));
}

#[gpui::test]
fn questions_answered_elsewhere_leave_quietly(cx: &mut TestAppContext) {
    let fake = FakeDaemon::start(|request| match request["type"].as_str() {
        Some("answer_question") => refused("unknown_question", "No such Questions wait"),
        _ => refused("unsupported", "not in this test"),
    });
    let (model, _runtime) = waiting(Some(&fake), vec![prompt("q1"), prompt("q2")], cx);

    assert!(send(&model, QuestionAnswer::Declined, cx));

    assert_eq!(waiting_on(&model, cx), ["q2"]);
    model.read_with(cx, |model, _| assert_eq!(model.error(), None));
}
