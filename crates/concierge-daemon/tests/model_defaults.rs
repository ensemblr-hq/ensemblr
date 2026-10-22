//! The model and thinking level new Tasks start with (ADR 0040), driven
//! through `concierge-client` with the fake `claude` from phase 2. The fake
//! lists models in its handshake the way Claude Code 2.1.292 does, with the
//! effort levels each one supports.

#![expect(
    clippy::unwrap_used,
    reason = "the helpers outside #[test] functions fail the test on a broken fixture"
)]

#[allow(
    dead_code,
    reason = "each test binary uses a different part of the support module"
)]
mod support;

use std::time::Duration;

use concierge_client::{
    AutomationSpec, Client, NewTaskDefaults, TaskInfo, TaskStatus, TriggerSpec, Update,
};
use concierge_core::{AccessLevel, ApprovalMode, ThinkingLevel};
use concierge_daemon::WarmSpareSetup;
use support::{Fake, Harness, REPLY, eventually, turn_finished, updates_until};

/// Answers the handshake with Claude Code's pick, Opus and Haiku, each with
/// the effort levels it supports.
const HANDSHAKE_WITH_MODELS: &str = r#"<
> {"type":"control_response","response":{"subtype":"success","request_id":"{{request_id}}","response":{"models":[{"value":"default","displayName":"Default (recommended)","description":"Opus 5.5","supportedEffortLevels":["low","medium","high"]},{"value":"opus","displayName":"Opus 5.5","description":"For complex work","supportedEffortLevels":["low","medium","high","xhigh","max"]},{"value":"haiku","displayName":"Haiku 4.5","description":"Fastest","supportedEffortLevels":["low","medium"]},{"value":"plain","displayName":"Plain 1","description":"Takes no effort level","supportsEffort":false}]}}}
"#;

fn harness() -> Harness {
    Harness::start(&format!("{HANDSHAKE_WITH_MODELS}{REPLY}"))
}

/// The stored defaults with `model` and `thinking_level` set.
async fn set_model_defaults(
    client: &Client,
    model: Option<&str>,
    thinking_level: Option<ThinkingLevel>,
) {
    let current = client.new_task_defaults().await.unwrap().defaults;
    client
        .set_new_task_defaults(NewTaskDefaults {
            model: model.map(str::to_owned),
            thinking_level,
            ..current
        })
        .await
        .unwrap();
}

/// Sends `task` a message and waits for the answer, so its `claude` has
/// started and reported what it offers.
async fn talk_to(client: &Client, task: &TaskInfo) {
    let mut subscription = client.subscribe_task(task.id).await.unwrap();
    client
        .send_message(task.id, "hi", Vec::new())
        .await
        .unwrap();
    updates_until(&mut subscription, turn_finished).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_new_task_starts_on_the_default_model_and_thinking_level() {
    let harness = harness();
    let client = harness.client().await;
    set_model_defaults(&client, Some("opus"), Some(ThinkingLevel::Max)).await;

    let task = client.create_task(ApprovalMode::Ask).await.unwrap();
    talk_to(&client, &task).await;

    assert_eq!(task.model.as_deref(), Some("opus"));
    assert_eq!(task.thinking_level, Some(ThinkingLevel::Max));
    let arguments = harness.arguments();
    assert!(
        arguments.contains(&"--model=opus".to_owned()),
        "{arguments:?}"
    );
    assert!(
        arguments.contains(&"--effort=max".to_owned()),
        "{arguments:?}"
    );
    let listed = client.list_tasks(false).await.unwrap();
    assert_eq!(listed[0].thinking_level, Some(ThinkingLevel::Max));
}

#[tokio::test(flavor = "multi_thread")]
async fn without_defaults_a_new_task_starts_on_claude_codes_model_and_level() {
    let harness = harness();
    let client = harness.client().await;

    let task = client.create_task(ApprovalMode::Ask).await.unwrap();
    talk_to(&client, &task).await;

    assert_eq!((task.model, task.thinking_level), (None, None));
    let arguments = harness.arguments();
    assert!(
        !arguments
            .iter()
            .any(|argument| argument.starts_with("--model=") || argument.starts_with("--effort=")),
        "{arguments:?}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_claude_that_refuses_the_thinking_level_fails_the_task_saying_why() {
    let harness = Harness::start("stderr error: unknown option '--effort=max'\nexit 1\n");
    let client = harness.client().await;
    set_model_defaults(&client, None, Some(ThinkingLevel::Max)).await;
    let task = client.create_task(ApprovalMode::Ask).await.unwrap();
    let mut subscription = client.subscribe_task(task.id).await.unwrap();

    client
        .send_message(task.id, "hi", Vec::new())
        .await
        .unwrap();
    let updates = updates_until(&mut subscription, |update| {
        matches!(
            update,
            Update::Status {
                status: TaskStatus::Failed { .. }
            }
        )
    })
    .await;

    let Some(Update::Status {
        status: TaskStatus::Failed { message },
    }) = updates.last()
    else {
        unreachable!()
    };
    assert!(
        message.contains("unknown option '--effort=max'"),
        "{message}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn the_default_level_is_narrowed_to_the_closest_one_the_model_offers() {
    let harness = harness();
    let client = harness.client().await;
    let first = client.create_task(ApprovalMode::Ask).await.unwrap();
    talk_to(&client, &first).await;

    set_model_defaults(&client, Some("haiku"), Some(ThinkingLevel::Max)).await;
    let on_haiku = client.create_task(ApprovalMode::Ask).await.unwrap();
    set_model_defaults(&client, None, Some(ThinkingLevel::Max)).await;
    let on_default = client.create_task(ApprovalMode::Ask).await.unwrap();
    talk_to(&client, &on_haiku).await;

    assert_eq!(on_haiku.model.as_deref(), Some("haiku"));
    assert_eq!(on_haiku.thinking_level, Some(ThinkingLevel::Medium));
    assert!(harness.arguments().contains(&"--effort=medium".to_owned()));
    assert_eq!(on_default.model, None);
    assert_eq!(on_default.thinking_level, Some(ThinkingLevel::High));
    // The default itself stays as set.
    let stored = client.new_task_defaults().await.unwrap();
    assert_eq!(stored.defaults.thinking_level, Some(ThinkingLevel::Max));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_model_that_supports_no_effort_starts_without_effort() {
    let harness = harness();
    let client = harness.client().await;
    let first = client.create_task(ApprovalMode::Ask).await.unwrap();
    talk_to(&client, &first).await;

    set_model_defaults(&client, Some("plain"), Some(ThinkingLevel::High)).await;
    let task = client.create_task(ApprovalMode::Ask).await.unwrap();
    talk_to(&client, &task).await;

    assert_eq!(task.model.as_deref(), Some("plain"));
    assert_eq!(task.thinking_level, None);
    let arguments = harness.arguments();
    assert!(
        arguments.contains(&"--model=plain".to_owned()),
        "{arguments:?}"
    );
    assert!(
        !arguments
            .iter()
            .any(|argument| argument.starts_with("--effort=")),
        "{arguments:?}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_default_model_no_longer_offered_gives_claude_codes_default_and_is_kept() {
    let harness = harness();
    let client = harness.client().await;
    let first = client.create_task(ApprovalMode::Ask).await.unwrap();
    talk_to(&client, &first).await;

    set_model_defaults(&client, Some("sonnet"), None).await;
    let task = client.create_task(ApprovalMode::Ask).await.unwrap();
    let stored = client.new_task_defaults().await.unwrap();

    assert_eq!(task.model, None);
    assert_eq!(stored.defaults.model.as_deref(), Some("sonnet"));
    let offered: Vec<&str> = stored
        .models
        .iter()
        .map(|model| model.value.as_str())
        .collect();
    assert_eq!(offered, ["default", "opus", "haiku", "plain"]);
    assert_eq!(
        stored.models[2].thinking_levels,
        Some(vec![ThinkingLevel::Low, ThinkingLevel::Medium])
    );
    assert_eq!(stored.models[3].thinking_levels, Some(Vec::new()));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_default_model_is_kept_while_no_claude_has_said_what_it_offers() {
    let harness = harness();
    let client = harness.client().await;
    set_model_defaults(&client, Some("sonnet"), Some(ThinkingLevel::Low)).await;

    let task = client.create_task(ApprovalMode::Ask).await.unwrap();

    assert_eq!(client.new_task_defaults().await.unwrap().models, []);
    assert_eq!(task.model.as_deref(), Some("sonnet"));
    assert_eq!(task.thinking_level, Some(ThinkingLevel::Low));
}

#[tokio::test(flavor = "multi_thread")]
async fn claude_codes_default_model_is_stored_as_none() {
    let harness = harness();
    let client = harness.client().await;

    set_model_defaults(&client, Some("default"), None).await;

    let stored = client.new_task_defaults().await.unwrap();
    assert_eq!(stored.defaults.model, None);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_model_name_that_could_be_a_flag_is_refused_and_nothing_is_stored() {
    let harness = harness();
    let client = harness.client().await;
    let before = client.new_task_defaults().await.unwrap().defaults;

    let refused = client
        .set_new_task_defaults(NewTaskDefaults {
            model: Some("--bare".to_owned()),
            ..before.clone()
        })
        .await;

    assert!(refused.is_err(), "{refused:?}");
    assert_eq!(client.new_task_defaults().await.unwrap().defaults, before);
}

#[tokio::test(flavor = "multi_thread")]
async fn an_automations_run_starts_on_claude_codes_model_and_level_whatever_the_defaults() {
    let harness = harness();
    let client = harness.client().await;
    set_model_defaults(&client, Some("opus"), Some(ThinkingLevel::Max)).await;
    let automation = client
        .create_automation(AutomationSpec {
            name: "Receipts".to_owned(),
            prompt: "Sort the new receipts".to_owned(),
            project: None,
            folders: Vec::new(),
            read_only: Vec::new(),
            access: AccessLevel::FullAccess,
            grants: Vec::new(),
            approval_mode: ApprovalMode::Ask,
            trigger: TriggerSpec::LoginOrWake,
            machines: None,
        })
        .await
        .unwrap();

    let run = client
        .run_automation_now(automation.id)
        .await
        .unwrap()
        .started()
        .unwrap();

    let tasks = client.list_tasks(false).await.unwrap();
    let task = tasks.iter().find(|task| task.id == run.task).unwrap();
    assert_eq!((task.model.as_deref(), task.thinking_level), (None, None));
}

/// A spare checked often, so the test doesn't wait for the usual ten
/// seconds.
fn spare() -> WarmSpareSetup {
    WarmSpareSetup {
        enabled: true,
        max_age: Duration::from_secs(3600),
        check_every: Duration::from_millis(50),
        unused_after: Duration::from_secs(3600),
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn the_spare_follows_the_default_model_and_level_and_a_chat_on_them_takes_it() {
    let harness = Harness::with(&Fake {
        scenario: &format!("{HANDSHAKE_WITH_MODELS}{REPLY}"),
        warm_spare: Some(spare()),
        ..Fake::default()
    });
    eventually(|| harness.started().len() == 1).await;
    let client = harness.client().await;

    set_model_defaults(&client, Some("opus"), Some(ThinkingLevel::Xhigh)).await;

    // The spare started on Claude Code's defaults makes way for one on
    // Opus at Extra high.
    eventually(|| {
        harness.invocations().last().is_some_and(|invocation| {
            invocation.contains("--model=opus") && invocation.contains("--effort=xhigh")
        })
    })
    .await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    let reserved = harness.scratches();
    let starts = harness.started().len();
    let chat = client
        .create_task_with_defaults(None, Vec::new())
        .await
        .unwrap();

    assert_eq!(reserved, vec![chat.id.to_string()]);
    assert_eq!(chat.model.as_deref(), Some("opus"));
    assert_eq!(chat.thinking_level, Some(ThinkingLevel::Xhigh));
    // The only start since is the next spare, on the same defaults.
    eventually(|| harness.started().len() == starts + 1).await;
    let next = harness.invocations().last().cloned().unwrap();
    assert!(next.contains("--effort=xhigh"), "{next}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_restarted_daemon_fits_the_first_new_tasks_level_from_the_last_list() {
    let mut harness = harness();
    let client = harness.client().await;
    let first = client.create_task(ApprovalMode::Ask).await.unwrap();
    talk_to(&client, &first).await;
    set_model_defaults(&client, None, Some(ThinkingLevel::Max)).await;
    harness.stop().await;

    // No `claude` has started in this daemon, so only the list it kept
    // says Claude Code's own pick stops at High.
    harness.restart();
    let client = harness.client().await;
    let task = client.create_task(ApprovalMode::Ask).await.unwrap();

    assert_eq!(task.thinking_level, Some(ThinkingLevel::High));
    let stored = client.new_task_defaults().await.unwrap();
    assert_eq!(stored.defaults.thinking_level, Some(ThinkingLevel::Max));
    let offered: Vec<&str> = stored
        .models
        .iter()
        .map(|model| model.value.as_str())
        .collect();
    assert_eq!(offered, ["default", "opus", "haiku", "plain"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_restarted_daemons_first_spare_starts_on_a_fitted_level() {
    let mut harness = Harness::with(&Fake {
        scenario: &format!("{HANDSHAKE_WITH_MODELS}{REPLY}"),
        warm_spare: Some(spare()),
        ..Fake::default()
    });
    eventually(|| harness.started().len() == 1).await;
    let client = harness.client().await;
    set_model_defaults(&client, None, Some(ThinkingLevel::Max)).await;
    eventually(|| {
        harness
            .invocations()
            .last()
            .is_some_and(|invocation| invocation.contains("--effort=high"))
    })
    .await;
    let before = harness.invocations().len();
    harness.stop().await;

    harness.restart();

    eventually(|| harness.invocations().len() > before).await;
    let first = harness.invocations()[before].clone();
    assert!(first.contains("--effort=high"), "{first}");
}
