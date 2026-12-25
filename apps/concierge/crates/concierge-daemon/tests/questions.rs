//! Claude's Questions through `concierge-client`: asked whatever the
//! Approval mode, answered, declined, refused when a reply doesn't fit,
//! withdrawn, and raised as a notification when nobody watches (ADR 0038).

#[allow(
    dead_code,
    reason = "each test binary uses a different part of the support module"
)]
mod support;

use concierge_client::{
    AnsweredQuestion, ClientError, EntryKind, FailureKind, PermissionAnswer, QuestionAnswer,
    QuestionPrompt, QuestionReply, QuestionResolution, TaskStatus, Update,
};
use concierge_core::ApprovalMode;
use concierge_daemon::Need;
use serde_json::{Value, json};
use support::{HANDSHAKE, Harness, eventually, in_auto_mode, turn_finished, updates_until};

/// Reads the message, asks two Questions, reads the answer and ends the
/// turn.
const ASKS: &str = r#"<
> {"type":"system","subtype":"init","session_id":"{{session_id}}"}
> {"type":"control_request","request_id":"perm-1","request":{"subtype":"can_use_tool","tool_name":"AskUserQuestion","input":{"questions":[{"question":"Which format?","header":"Format","multiSelect":false,"options":[{"label":"Table (Recommended)","description":"Rows and columns","preview":"| a | b |"},{"label":"Prose","description":"Paragraphs"}]},{"question":"Which sections?","header":"Sections","multiSelect":true,"options":[{"label":"Intro","description":"Opening"},{"label":"Summary","description":"Closing"}]}]},"tool_use_id":"call-1"}}
<
> {"type":"result","subtype":"success","is_error":false,"result":"done","session_id":"{{session_id}}"}
"#;

/// Reads the message, asks a Question, then takes it back and ends the
/// turn.
const ASKS_AND_WITHDRAWS: &str = r#"<
> {"type":"system","subtype":"init","session_id":"{{session_id}}"}
> {"type":"control_request","request_id":"perm-1","request":{"subtype":"can_use_tool","tool_name":"AskUserQuestion","input":{"questions":[{"question":"Which format?","header":"Format","multiSelect":false,"options":[{"label":"Table","description":"Rows"}]}]},"tool_use_id":"call-1"}}
> {"type":"control_cancel_request","request_id":"perm-1"}
> {"type":"result","subtype":"success","is_error":false,"result":"done","session_id":"{{session_id}}"}
"#;

/// Reads the message, asks a Question, and ends the turn without waiting
/// for the answer.
const ASKS_THEN_ENDS: &str = r#"<
> {"type":"system","subtype":"init","session_id":"{{session_id}}"}
> {"type":"control_request","request_id":"perm-1","request":{"subtype":"can_use_tool","tool_name":"AskUserQuestion","input":{"questions":[{"question":"Which format?","header":"Format","multiSelect":false,"options":[{"label":"Table","description":"Rows"}]}]},"tool_use_id":"call-1"}}
> {"type":"result","subtype":"success","is_error":false,"result":"done","session_id":"{{session_id}}"}
"#;

/// Reads the message, asks to write a file and asks a Question at once,
/// reads both answers and ends the turn.
const ASKS_TO_WRITE_AND_ASKS: &str = r#"<
> {"type":"system","subtype":"init","session_id":"{{session_id}}"}
> {"type":"control_request","request_id":"perm-1","request":{"subtype":"can_use_tool","tool_name":"Write","input":{"file_path":"/home/user/note.txt","content":"hi"},"tool_use_id":"call-1"}}
> {"type":"control_request","request_id":"perm-2","request":{"subtype":"can_use_tool","tool_name":"AskUserQuestion","input":{"questions":[{"question":"Which format?","header":"Format","multiSelect":false,"options":[{"label":"Table","description":"Rows"}]}]},"tool_use_id":"call-2"}}
<
<
> {"type":"result","subtype":"success","is_error":false,"result":"done","session_id":"{{session_id}}"}
"#;

fn asked(updates: &[Update]) -> QuestionPrompt {
    updates
        .iter()
        .find_map(|update| match update {
            Update::QuestionAsked { prompt } => Some(prompt.clone()),
            _ => None,
        })
        .unwrap_or_else(|| panic!("Claude's Questions never reached the client"))
}

fn awaiting_answer(update: &Update) -> bool {
    *update
        == Update::Status {
            status: TaskStatus::AwaitingAnswer,
        }
}

fn the_answer_to(harness: &Harness, request: &str) -> Value {
    harness
        .stdin()
        .into_iter()
        .find(|line| line["response"]["request_id"] == request)
        .unwrap_or_else(|| panic!("no answer to {request} in {:?}", harness.stdin()))
}

fn questions_entry(updates: &[Update]) -> EntryKind {
    updates
        .iter()
        .find_map(|update| match update {
            Update::Entry { entry } if matches!(entry.kind, EntryKind::Questions { .. }) => {
                Some(entry.kind.clone())
            }
            _ => None,
        })
        .unwrap_or_else(|| panic!("the answer never went into the Task's history"))
}

#[tokio::test(flavor = "multi_thread")]
async fn questions_wait_for_the_user_even_in_auto_mode_and_claude_gets_the_answers() {
    let (harness, updates) = in_auto_mode(ASKS, awaiting_answer).await;
    let prompt = asked(&updates);
    assert_eq!(prompt.questions.len(), 2);
    let format = &prompt.questions[0];
    assert_eq!(format.header, "Format");
    assert!(format.options[0].recommended);
    assert_eq!(format.options[0].preview.as_deref(), Some("| a | b |"));
    assert!(!format.options[1].recommended);
    assert!(prompt.questions[1].multi_select);

    let client = harness.client().await;
    let task = client.list_tasks(false).await.unwrap()[0].id;
    let mut subscription = client.subscribe_task(task).await.unwrap();
    assert_eq!(
        subscription.state().questions,
        std::slice::from_ref(&prompt)
    );
    let replies = vec![
        QuestionReply {
            picked: vec!["Table (Recommended)".to_owned()],
            other: None,
            notes: Some("Monthly totals".to_owned()),
        },
        QuestionReply {
            picked: vec!["Intro".to_owned()],
            other: Some("Appendix".to_owned()),
            notes: None,
        },
    ];
    client
        .answer_question(task, prompt.request, QuestionAnswer::Answered { replies })
        .await
        .unwrap();
    let updates = updates_until(&mut subscription, turn_finished).await;

    assert!(updates.contains(&Update::QuestionResolved {
        request: "perm-1".to_owned(),
        resolution: QuestionResolution::Answered,
    }));
    let response = &the_answer_to(&harness, "perm-1")["response"]["response"];
    assert_eq!(response["behavior"], "allow");
    assert_eq!(
        response["updatedInput"]["answers"],
        json!({"Which format?": "Table (Recommended)", "Which sections?": "Intro, Appendix"})
    );
    assert_eq!(
        response["updatedInput"]["annotations"],
        json!({"Which format?": {"preview": "| a | b |", "notes": "Monthly totals"}})
    );
    assert_eq!(
        questions_entry(&updates),
        EntryKind::Questions {
            call: Some("call-1".to_owned()),
            questions: vec![
                AnsweredQuestion {
                    header: "Format".to_owned(),
                    question: "Which format?".to_owned(),
                    answer: Some("Table (Recommended)".to_owned()),
                    notes: Some("Monthly totals".to_owned()),
                },
                AnsweredQuestion {
                    header: "Sections".to_owned(),
                    question: "Which sections?".to_owned(),
                    answer: Some("Intro, Appendix".to_owned()),
                    notes: None,
                },
            ],
            declined: false,
        }
    );
    let hits = client.search("appendix", 10).await.unwrap();
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].task, task);
}

#[tokio::test(flavor = "multi_thread")]
async fn declining_tells_claude_the_user_declined_and_history_says_so() {
    let harness = Harness::start(&format!("{HANDSHAKE}{ASKS}"));
    let client = harness.client().await;
    let task = client.create_task(ApprovalMode::Ask).await.unwrap();
    let mut subscription = client.subscribe_task(task.id).await.unwrap();
    client
        .send_message(task.id, "plan the report", Vec::new())
        .await
        .unwrap();
    updates_until(&mut subscription, awaiting_answer).await;

    client
        .answer_question(task.id, "perm-1", QuestionAnswer::Declined)
        .await
        .unwrap();
    let updates = updates_until(&mut subscription, turn_finished).await;

    let response = &the_answer_to(&harness, "perm-1")["response"]["response"];
    assert_eq!(response["behavior"], "deny");
    assert_eq!(response["message"], ensemblr_harness::DECLINED);
    assert!(matches!(
        questions_entry(&updates),
        EntryKind::Questions { declined: true, questions, .. }
            if questions.iter().all(|question| question.answer.is_none())
    ));
    let error = client
        .answer_question(task.id, "perm-1", QuestionAnswer::Declined)
        .await
        .unwrap_err();
    assert!(
        matches!(&error, ClientError::Daemon(failure) if failure.kind == FailureKind::UnknownQuestion),
        "{error:?}"
    );
}

/// Reads the message, calls `AskUserQuestion` and asks, reads the answer,
/// gets the call's result as an error and ends the turn.
const ASKS_AND_IS_DECLINED: &str = r#"<
> {"type":"system","subtype":"init","session_id":"{{session_id}}"}
> {"type":"assistant","message":{"role":"assistant","content":[{"type":"tool_use","id":"call-1","name":"AskUserQuestion","input":{"questions":[{"question":"Which format?","header":"Format","multiSelect":false,"options":[{"label":"Table","description":"Rows"}]}]}}]},"session_id":"{{session_id}}","parent_tool_use_id":null}
> {"type":"control_request","request_id":"perm-1","request":{"subtype":"can_use_tool","tool_name":"AskUserQuestion","input":{"questions":[{"question":"Which format?","header":"Format","multiSelect":false,"options":[{"label":"Table","description":"Rows"}]}]},"tool_use_id":"call-1"}}
<
> {"type":"user","message":{"role":"user","content":[{"type":"tool_result","tool_use_id":"call-1","content":"The user declined to answer.","is_error":true}]},"session_id":"{{session_id}}","parent_tool_use_id":null}
> {"type":"result","subtype":"success","is_error":false,"result":"done","session_id":"{{session_id}}"}
"#;

#[tokio::test(flavor = "multi_thread")]
async fn a_declined_questions_call_records_as_refused_not_as_a_failure() {
    let harness = Harness::start(&format!("{HANDSHAKE}{ASKS_AND_IS_DECLINED}"));
    let client = harness.client().await;
    let task = client.create_task(ApprovalMode::Ask).await.unwrap();
    let mut subscription = client.subscribe_task(task.id).await.unwrap();
    client
        .send_message(task.id, "plan the report", Vec::new())
        .await
        .unwrap();
    updates_until(&mut subscription, awaiting_answer).await;

    client
        .answer_question(task.id, "perm-1", QuestionAnswer::Declined)
        .await
        .unwrap();
    updates_until(&mut subscription, turn_finished).await;

    let history = client.history(task.id, None, 100).await.unwrap().entries;
    let result = history.iter().find_map(|entry| match &entry.kind {
        EntryKind::ToolResult {
            call,
            failed,
            refused,
            ..
        } if call == "call-1" => Some((*failed, *refused)),
        _ => None,
    });
    assert_eq!(result, Some((true, true)), "{history:?}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_reply_that_doesnt_fit_is_refused_and_the_questions_keep_waiting() {
    let (harness, _) = in_auto_mode(ASKS, awaiting_answer).await;
    let client = harness.client().await;
    let task = client.list_tasks(false).await.unwrap()[0].id;

    let both = QuestionReply {
        picked: vec!["Prose".to_owned()],
        other: Some("Slides".to_owned()),
        notes: None,
    };
    let answer = QuestionAnswer::Answered {
        replies: vec![both, QuestionReply::default()],
    };
    let error = client
        .answer_question(task, "perm-1", answer)
        .await
        .unwrap_err();

    assert!(
        matches!(&error, ClientError::Daemon(failure) if failure.kind == FailureKind::InvalidRequest),
        "{error:?}"
    );
    let (_, subscription) = client.attach(task).await.unwrap();
    assert_eq!(subscription.state().questions.len(), 1);
    assert_eq!(subscription.state().task.status, TaskStatus::AwaitingAnswer);
}

/// Refusing an oversized opening snapshot withdraws its watch before the next Question.
#[tokio::test(flavor = "multi_thread")]
async fn refused_watch_still_notifies() {
    let gate = support::Gate::new();
    let delta = json!({"type":"stream_event","event":{"type":"content_block_delta","index":0,
        "delta":{"type":"text_delta","text":"x".repeat(1024 * 1024)}},
        "session_id":"{{session_id}}","parent_tool_use_id":null});
    let streaming = format!("> {delta}\n").repeat(17);
    let asking = ASKS.lines().skip(2).collect::<Vec<_>>().join("\n");
    let harness = Harness::start(&format!(
        "{HANDSHAKE}<\n> {{\"type\":\"system\",\"subtype\":\"init\",\"session_id\":\"{{{{session_id}}}}\"}}\n{streaming}{}{asking}\n",
        gate.wait()
    ));
    let client = harness.client().await;
    let task = client.create_task(ApprovalMode::Auto).await.unwrap();
    let mut watching = client.subscribe_task(task.id).await.unwrap();
    client
        .send_message(task.id, "stream", Vec::new())
        .await
        .unwrap();
    let bytes = std::cell::Cell::new(0);
    updates_until(&mut watching, |update| {
        if let Update::Text { delta } = update {
            bytes.set(bytes.get() + delta.len());
        }
        bytes.get() >= 17 * 1024 * 1024
    })
    .await;
    drop(watching);
    let refused = client.subscribe_task(task.id).await;
    assert!(
        matches!(refused, Err(ClientError::Daemon(failure)) if failure.kind == FailureKind::Internal)
    );
    assert!(harness.notices.notices().is_empty());
    gate.open();
    eventually(|| {
        harness
            .notices
            .notices()
            .iter()
            .any(|notice| notice.task == task.id && notice.need == Need::Answer)
    })
    .await;
    assert!(client.list_tasks(false).await.is_ok());
}

#[tokio::test(flavor = "multi_thread")]
async fn questions_nobody_watches_raise_a_notification_and_wait() {
    let harness = Harness::start(&format!("{HANDSHAKE}{ASKS}"));
    let client = harness.client().await;
    let task = client.create_task(ApprovalMode::Auto).await.unwrap();

    client
        .send_message(task.id, "plan the report", Vec::new())
        .await
        .unwrap();
    eventually(|| !harness.notices.notices().is_empty()).await;

    let notices = harness.notices.notices();
    assert_eq!(notices.len(), 1);
    assert_eq!(notices[0].task, task.id);
    assert_eq!(notices[0].need, Need::Answer);
    assert_eq!(notices[0].action, "Which format? (and 1 more)");
    let (_, mut subscription) = client.attach(task.id).await.unwrap();
    assert_eq!(subscription.state().questions.len(), 1);
    client
        .answer_question(task.id, "perm-1", QuestionAnswer::Declined)
        .await
        .unwrap();
    updates_until(&mut subscription, turn_finished).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn questions_claude_takes_back_stop_waiting() {
    let (_harness, updates) = in_auto_mode(ASKS_AND_WITHDRAWS, turn_finished).await;

    assert!(updates.contains(&Update::QuestionResolved {
        request: "perm-1".to_owned(),
        resolution: QuestionResolution::Withdrawn,
    }));
    assert!(
        !updates
            .iter()
            .any(|update| matches!(update, Update::Entry { entry } if matches!(entry.kind, EntryKind::Questions { .. })))
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn questions_still_waiting_when_the_turn_ends_are_withdrawn() {
    let (harness, updates) = in_auto_mode(ASKS_THEN_ENDS, turn_finished).await;

    assert!(updates.contains(&Update::QuestionResolved {
        request: "perm-1".to_owned(),
        resolution: QuestionResolution::Withdrawn,
    }));
    let client = harness.client().await;
    let task = client.list_tasks(false).await.unwrap()[0].id;
    let (_, subscription) = client.attach(task).await.unwrap();
    assert_eq!(subscription.state().questions, []);
    assert_eq!(subscription.state().task.status, TaskStatus::Idle);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_permission_prompt_comes_before_questions_and_each_settles_the_status() {
    let harness = Harness::start(&format!("{HANDSHAKE}{ASKS_TO_WRITE_AND_ASKS}"));
    let client = harness.client().await;
    let task = client.create_task(ApprovalMode::Ask).await.unwrap();
    let mut subscription = client.subscribe_task(task.id).await.unwrap();
    client
        .send_message(task.id, "write and ask", Vec::new())
        .await
        .unwrap();
    updates_until(&mut subscription, |update| {
        matches!(update, Update::QuestionAsked { .. })
    })
    .await;
    let (_, attached) = client.attach(task.id).await.unwrap();
    assert_eq!(attached.state().task.status, TaskStatus::AwaitingApproval);

    client
        .answer_permission(task.id, "perm-1", PermissionAnswer::Allow)
        .await
        .unwrap();
    updates_until(&mut subscription, awaiting_answer).await;
    client
        .answer_question(task.id, "perm-2", QuestionAnswer::Declined)
        .await
        .unwrap();
    let updates = updates_until(&mut subscription, turn_finished).await;

    assert!(updates.contains(&Update::Status {
        status: TaskStatus::Working,
    }));
    assert_eq!(
        the_answer_to(&harness, "perm-2")["response"]["response"]["behavior"],
        "deny"
    );
}
