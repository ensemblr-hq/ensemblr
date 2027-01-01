//! Why a turn or an agent failed, as the history keeps it beside the sentence
//! it always had (ADR 0327), driven through `concierge-client` with the fake
//! Harnesses.
#![expect(
    clippy::unwrap_used,
    reason = "the helpers outside #[test] functions fail the test on a broken fixture"
)]

use std::fs;

use crate::support::{Fake, HANDSHAKE, Harness, codex_task, updates_until};
use concierge_client::{Client, EntryCause, EntryKind, TurnOutcome, Update};
use concierge_core::{ApprovalMode, FailureCause, TaskId, TurnFailure};
use concierge_event::{Event, TaskActivity};
use concierge_store::Store;

/// What a provider says when it won't renew a sign-in.
const REFUSED: &str = "Login expired · Please run /login";

/// Claude Code says in an answer's place that its sign-in expired, and ends
/// the turn with the same words.
const SIGN_IN_EXPIRED: &str = r#"<
> {"type":"system","subtype":"init","session_id":"{{session_id}}"}
> {"type":"assistant","message":{"id":"m1","model":"<synthetic>","content":[{"type":"text","text":"Login expired · Please run /login"}]},"error":"authentication_failed","session_id":"{{session_id}}","parent_tool_use_id":null}
> {"type":"result","subtype":"success","is_error":true,"api_error_status":401,"result":"Login expired · Please run /login","session_id":"{{session_id}}"}
"#;

/// Claude Code fills its context window, and ends the turn like one that went
/// well.
const CONTEXT_FULL: &str = r#"<
> {"type":"system","subtype":"init","session_id":"{{session_id}}"}
> {"type":"result","subtype":"success","is_error":false,"terminal_reason":"prompt_too_long","result":"Prompt is too long","session_id":"{{session_id}}"}
"#;

/// Claude Code says it failed, in words the `error` in it stands for, and answers
/// all the same.
const GOES_ON: &str = r#"<
> {"type":"system","subtype":"init","session_id":"{{session_id}}"}
> {"type":"assistant","message":{"id":"m1","model":"<synthetic>","content":[{"type":"text","text":"It failed"}]},"error":"{{error}}","session_id":"{{session_id}}","parent_tool_use_id":null}
> {"type":"assistant","message":{"id":"m2","model":"opus","content":[{"type":"text","text":"Here it is."}]},"session_id":"{{session_id}}","parent_tool_use_id":null}
> {"type":"result","subtype":"success","is_error":false,"result":"Here it is.","session_id":"{{session_id}}"}
"#;

/// The history of `task`, oldest first, but for its creation, its title and
/// the user's own message.
async fn told(client: &Client, task: TaskId) -> Vec<EntryKind> {
    let mut entries = client.history(task, None, 100).await.unwrap().entries;
    entries.reverse();
    entries
        .into_iter()
        .map(|entry| entry.kind)
        .skip_while(|kind| !matches!(kind, EntryKind::Message { .. }))
        .skip(1)
        .filter(|kind| !matches!(kind, EntryKind::Renamed { .. }))
        .collect()
}

/// Sends `task` a message and returns once the turn has failed.
async fn fail(client: &Client, task: TaskId) {
    let mut subscription = client.subscribe_task(task).await.unwrap();
    client
        .send_message(task, "hello", Vec::new())
        .await
        .unwrap();
    updates_until(&mut subscription, |update| {
        matches!(
            update,
            Update::TurnFinished {
                outcome: TurnOutcome::Failed { .. }
            }
        )
    })
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_lost_sign_in_is_kept_with_what_was_said_and_said_once() {
    let mut harness = Harness::start(&format!("{HANDSHAKE}{SIGN_IN_EXPIRED}"));
    let client = harness.client().await;
    let task = client.create_task(ApprovalMode::Auto).await.unwrap().id;

    fail(&client, task).await;

    let expected = [EntryKind::Notice {
        text: format!("The turn failed: {REFUSED}"),
        remedy: None,
        cause: Some(EntryCause {
            cause: FailureCause::said(TurnFailure::NotSignedIn, REFUSED).with_status(Some(401)),
            here: true,
        }),
    }];
    assert_eq!(told(&client, task).await, expected);

    harness.stop().await;
    harness.restart();
    assert_eq!(told(&harness.client().await, task).await, expected);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_turn_that_only_its_driver_knows_failed_is_kept_as_failed() {
    let harness = Harness::start(&format!("{HANDSHAKE}{CONTEXT_FULL}"));
    let client = harness.client().await;
    let task = client.create_task(ApprovalMode::Auto).await.unwrap().id;

    fail(&client, task).await;

    assert_eq!(
        told(&client, task).await,
        [EntryKind::Notice {
            text: "The turn failed: Prompt is too long".to_owned(),
            remedy: None,
            cause: Some(EntryCause {
                cause: FailureCause::said(TurnFailure::ContextFull, "Prompt is too long"),
                here: true,
            }),
        }]
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn what_went_wrong_before_an_answer_is_said_in_its_place_and_fails_nothing() {
    for error in ["rate_limit", "invalid_request"] {
        goes_on_after(error).await;
    }
}

/// Checks that Claude Code saying `error` and then answering is an answered turn,
/// with what it said first.
async fn goes_on_after(error: &str) {
    let goes_on = GOES_ON.replace("{{error}}", error);
    let harness = Harness::start(&format!("{HANDSHAKE}{goes_on}"));
    let client = harness.client().await;
    let task = client.create_task(ApprovalMode::Auto).await.unwrap().id;
    let mut subscription = client.subscribe_task(task).await.unwrap();

    client
        .send_message(task, "hello", Vec::new())
        .await
        .unwrap();
    updates_until(&mut subscription, |update| {
        matches!(
            update,
            Update::TurnFinished {
                outcome: TurnOutcome::Completed
            }
        )
    })
    .await;

    let said: Vec<String> = told(&client, task)
        .await
        .into_iter()
        .map(|kind| match kind {
            EntryKind::Message { text, .. } => text,
            other => format!("{other:?}"),
        })
        .collect();
    assert_eq!(said, ["It failed", "Here it is."], "{error}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_harness_nobody_is_signed_in_to_fails_the_turn_as_not_signed_in() {
    let harness = Harness::with(&Fake {
        scenario: HANDSHAKE,
        codex: true,
        ..Fake::default()
    });
    fs::write(harness.directory.path().join("codex-logged-out"), "").unwrap();
    let client = harness.client().await;
    let task = codex_task(&client).await.id;

    fail(&client, task).await;

    let history = told(&client, task).await;
    assert!(
        matches!(
            history.as_slice(),
            [EntryKind::Notice { text, cause: Some(EntryCause { cause, here: true }), .. }]
                if text.contains("codex login") && cause.failure == TurnFailure::NotSignedIn
        ),
        "{history:?}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_failed_turn_from_before_causes_were_kept_is_a_general_one() {
    let mut harness = Harness::start(HANDSHAKE);
    let task = harness
        .client()
        .await
        .create_task(ApprovalMode::Auto)
        .await
        .unwrap()
        .id;
    harness.stop().await;
    let notice = |text: &str| TaskActivity::Notice {
        task,
        text: text.to_owned(),
        remedy: None,
        cause: None,
    };
    {
        let mut store = Store::open(harness.data().join("concierge.db")).unwrap();
        for text in ["The turn failed: out of luck", "Your Mac slept."] {
            store.append(Event::from(notice(text))).unwrap();
        }
    }

    harness.restart();
    let entries = harness
        .client()
        .await
        .history(task, None, 100)
        .await
        .unwrap()
        .entries;
    let causes: Vec<Option<FailureCause>> = entries
        .into_iter()
        .rev()
        .filter_map(|entry| match entry.kind {
            EntryKind::Notice { cause, .. } => Some(cause.map(|cause| cause.cause)),
            _ => None,
        })
        .collect();

    assert_eq!(
        causes,
        [
            Some(FailureCause::said(TurnFailure::Other, "out of luck")),
            None
        ]
    );
}
