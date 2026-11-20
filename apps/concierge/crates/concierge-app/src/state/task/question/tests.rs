//! Claude's Questions on the Task's model: the prompt follows the oldest
//! Questions waiting, keeps the user's answers while they wait, and sends
//! the answers, or the user's refusal, to the daemon once.

use concierge_client::{
    Question, QuestionOption, QuestionPrompt, QuestionResolution, TaskInfo, TaskState, TaskStatus,
    Update,
};
use concierge_core::{AccessLevel, ApprovalMode, TaskId};
use gpui::{AppContext as _, Entity, TestAppContext};
use serde_json::json;
use tokio::runtime::Runtime;

use crate::model::question::{Answers as _, Step};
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

fn shown_request(model: &Entity<TaskModel>, cx: &mut TestAppContext) -> Option<String> {
    model.read_with(cx, |model, _| {
        model.question_form().map(|form| form.request().to_owned())
    })
}

#[gpui::test]
fn the_prompt_follows_the_oldest_questions_and_keeps_answers_while_they_wait(
    cx: &mut TestAppContext,
) {
    let (model, _runtime) = waiting(None, vec![prompt("q1")], cx);
    model.update(cx, |model, cx| {
        model.edit_answers(|form| form.press_number(2), cx);
        model.receive(
            TaskFeed::Update(Update::QuestionAsked {
                prompt: prompt("q2"),
            }),
            cx,
        );
        model.receive(
            TaskFeed::Update(Update::Text {
                delta: "Hm".to_owned(),
            }),
            cx,
        );
    });

    model.read_with(cx, |model, _| {
        let form = model.question_form().unwrap();
        assert_eq!(form.request(), "q1");
        assert_eq!(form.summary(0).as_deref(), Some("Full report"));
    });

    model.update(cx, |model, cx| {
        model.receive(
            TaskFeed::Update(Update::QuestionResolved {
                request: "q1".to_owned(),
                resolution: QuestionResolution::Withdrawn,
            }),
            cx,
        );
    });
    assert_eq!(shown_request(&model, cx).as_deref(), Some("q2"));
    model.read_with(cx, |model, _| {
        assert_eq!(model.question_form().unwrap().summary(0), None);
    });

    model.update(cx, |model, cx| {
        model.receive(
            TaskFeed::Update(Update::QuestionResolved {
                request: "q2".to_owned(),
                resolution: QuestionResolution::Answered,
            }),
            cx,
        );
    });
    assert_eq!(shown_request(&model, cx), None);
}

#[gpui::test]
fn the_answers_go_to_the_daemon_once_after_the_review(cx: &mut TestAppContext) {
    let fake = FakeDaemon::start(|request| match request["type"].as_str() {
        Some("answer_question") => done(),
        _ => refused("unsupported", "not in this test"),
    });
    let (model, _runtime) = waiting(Some(&fake), vec![prompt("q1")], cx);

    model.update(cx, |model, cx| {
        model.edit_answers(|form| form.press_number(2), cx);
        model.edit_answers(
            |form| {
                form.press_number(2);
                form.press_number(3);
                form.set_other(" Receipts ");
                form.open_note();
                form.set_notes("Short, please");
            },
            cx,
        );
        model.confirm_answers(cx);
    });
    model.read_with(cx, |model, _| {
        assert_eq!(model.question_form().unwrap().step(), Step::Review);
        assert!(!model.is_sending_answers());
    });

    model.update(cx, |model, cx| {
        model.confirm_answers(cx);
        model.confirm_answers(cx);
    });
    model.read_with(cx, |model, _| assert!(model.is_sending_answers()));
    // On their way, the answers shown stay those that went.
    let sent = model.read_with(cx, |model, _| model.question_form().unwrap().answer());
    model.update(cx, |model, cx| {
        model.edit_answers(
            |form| {
                form.step_by(-1);
                form.press_number(1);
            },
            cx,
        );
    });
    let shown = model.read_with(cx, |model, _| model.question_form().unwrap().answer());
    assert_eq!(shown, sent);
    wait_until(cx, |_| !fake.requests("answer_question").is_empty());
    cx.run_until_parked();

    assert_eq!(
        fake.requests("answer_question"),
        [json!({
            "type": "answer_question",
            "task": TASK,
            "request": "q1",
            "answer": {
                "answer": "answered",
                "replies": [
                    {"picked": ["Full report"]},
                    {"picked": ["Charts"], "other": "Receipts", "notes": "Short, please"},
                ],
            },
        })]
    );
    // The answer stays pending until the daemon resolves the Questions.
    model.read_with(cx, |model, _| {
        assert!(model.is_sending_answers());
        assert_eq!(model.error(), None);
    });
}

#[gpui::test]
fn declining_tells_the_daemon_the_user_declined(cx: &mut TestAppContext) {
    let fake = FakeDaemon::start(|request| match request["type"].as_str() {
        Some("answer_question") => done(),
        _ => refused("unsupported", "not in this test"),
    });
    let (model, _runtime) = waiting(Some(&fake), vec![prompt("q1")], cx);

    model.update(cx, |model, cx| {
        model.edit_answers(|form| form.press_number(2), cx);
        model.decline_questions(cx);
    });
    // Enter while the decline is on its way moves the prompt nowhere.
    let step = model.read_with(cx, |model, _| model.question_form().unwrap().step());
    model.update(cx, TaskModel::confirm_answers);
    model.read_with(cx, |model, _| {
        assert_eq!(model.question_form().unwrap().step(), step);
    });
    wait_until(cx, |_| !fake.requests("answer_question").is_empty());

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
fn an_answer_the_daemon_refuses_says_why_and_can_be_sent_again(cx: &mut TestAppContext) {
    let fake = FakeDaemon::start(|request| match request["type"].as_str() {
        Some("answer_question") => refused("internal", "The store is full"),
        _ => refused("unsupported", "not in this test"),
    });
    let (model, _runtime) = waiting(Some(&fake), vec![prompt("q1")], cx);

    model.update(cx, TaskModel::send_answers);
    wait_until(cx, |cx| {
        model.read_with(cx, |model, _| !model.is_sending_answers())
    });

    model.read_with(cx, |model, _| {
        assert!(model.answer_failed());
        assert_eq!(model.error(), None);
        assert_eq!(model.question_form().unwrap().request(), "q1");
    });
    model.update(cx, TaskModel::send_answers);
    model.read_with(cx, |model, _| assert!(!model.answer_failed()));
    wait_until(cx, |_| fake.requests("answer_question").len() == 2);
}

#[gpui::test]
fn questions_answered_elsewhere_leave_quietly(cx: &mut TestAppContext) {
    let fake = FakeDaemon::start(|request| match request["type"].as_str() {
        Some("answer_question") => refused("unknown_question", "No such Questions wait"),
        _ => refused("unsupported", "not in this test"),
    });
    let (model, _runtime) = waiting(Some(&fake), vec![prompt("q1"), prompt("q2")], cx);

    model.update(cx, TaskModel::send_answers);
    wait_until(cx, |cx| shown_request(&model, cx).as_deref() == Some("q2"));

    model.read_with(cx, |model, _| {
        assert!(!model.answer_failed());
        assert_eq!(model.error(), None);
    });
}
