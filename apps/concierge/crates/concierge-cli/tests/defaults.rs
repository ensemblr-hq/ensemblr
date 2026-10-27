//! `concierge defaults`, and the defaults a new Task starts with, against an
//! in-process daemon running the fake `claude` from phase 2.
//! Its stdin is never a terminal here, so it never asks anything.
#![expect(
    clippy::unwrap_used,
    reason = "the helpers outside #[test] functions fail the test on a broken fixture"
)]

#[allow(
    dead_code,
    reason = "each test binary uses a different part of the support module"
)]
mod support;

use std::process::Output;

use concierge_client::NewTaskDefaults;
use concierge_core::{AccessLevel, ApprovalMode, Grant, TaskId, ThinkingLevel};
use support::{HANDSHAKE, Harness, REPLY, text};

fn defaults(
    access: AccessLevel,
    approval_mode: ApprovalMode,
    grants: &[Grant],
    follow_last_choice: bool,
) -> NewTaskDefaults {
    NewTaskDefaults {
        access,
        approval_mode,
        grants: grants.to_vec(),
        follow_last_choice,
        model: None,
        thinking_level: None,
        harness: None,
        account: Some(concierge_core::AccountChoice::ThisMachineOnly),
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn defaults_shows_what_new_tasks_start_with() {
    let harness = Harness::start(&format!("{HANDSHAKE}{REPLY}"));
    let before = harness.concierge(&["defaults"]).await;
    harness
        .client()
        .await
        .set_new_task_defaults(defaults(
            AccessLevel::HomeAccess,
            ApprovalMode::Auto,
            &[Grant::BrowserControl],
            false,
        ))
        .await
        .unwrap();

    let after = harness.concierge(&["defaults"]).await;

    assert!(before.status.success(), "{before:?}");
    assert_eq!(
        text(&before.stdout),
        "Access level              Full access\n\
         Approval mode             Ask\n\
         Grants                    none\n\
         Model                     Claude Code's default\n\
         Thinking level            Claude Code's default\n\
         Follows your last choice  yes\n"
    );
    assert_eq!(
        text(&after.stdout),
        "Access level              Home access\n\
         Approval mode             Auto\n\
         Grants                    Browser control\n\
         Model                     Claude Code's default\n\
         Thinking level            Claude Code's default\n\
         Follows your last choice  no\n"
    );
    harness.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn never_ask_needs_yes_when_there_is_no_terminal_to_confirm_on() {
    let harness = Harness::start(&format!("{HANDSHAKE}{REPLY}"));

    let refused = harness.concierge(&["defaults", "set", "--never-ask"]).await;
    let stored_after_refusal = harness.client().await.new_task_defaults().await.unwrap();
    let confirmed = harness
        .concierge(&["defaults", "set", "--never-ask", "--yes"])
        .await;

    assert!(!refused.status.success(), "{refused:?}");
    assert!(
        text(&refused.stderr).contains("pass --yes to confirm Never ask"),
        "{refused:?}"
    );
    assert_eq!(
        stored_after_refusal.defaults.approval_mode,
        ApprovalMode::Ask
    );
    assert!(confirmed.status.success(), "{confirmed:?}");
    assert!(
        text(&confirmed.stdout).contains("Approval mode             Never ask\n"),
        "{confirmed:?}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn defaults_set_changes_what_is_named_and_prints_what_was_stored() {
    let harness = Harness::start(&format!("{HANDSHAKE}{REPLY}"));

    let set = harness
        .concierge(&[
            "defaults",
            "set",
            "--access",
            "folder",
            "--auto",
            "--grant",
            "browser-control",
            "--follow-last",
            "off",
        ])
        .await;
    let kept = harness.concierge(&["defaults", "set", "--no-grants"]).await;

    assert!(set.status.success(), "{set:?}");
    assert_eq!(
        text(&set.stdout),
        "Access level              Folder access\n\
         Approval mode             Auto\n\
         Grants                    Browser control\n\
         Model                     Claude Code's default\n\
         Thinking level            Claude Code's default\n\
         Follows your last choice  no\n"
    );
    assert!(kept.status.success(), "{kept:?}");
    assert_eq!(
        text(&kept.stdout),
        "Access level              Folder access\n\
         Approval mode             Auto\n\
         Grants                    none\n\
         Model                     Claude Code's default\n\
         Thinking level            Claude Code's default\n\
         Follows your last choice  no\n"
    );
    assert_eq!(
        harness
            .client()
            .await
            .new_task_defaults()
            .await
            .unwrap()
            .defaults,
        defaults(AccessLevel::FolderAccess, ApprovalMode::Auto, &[], false)
    );
    harness.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn defaults_set_changes_the_model_and_thinking_level_and_default_clears_them() {
    let harness = Harness::start(&format!("{HANDSHAKE}{REPLY}"));

    let set = harness
        .concierge(&["defaults", "set", "--model", "opus", "--thinking", "xhigh"])
        .await;
    let stored = harness.client().await.new_task_defaults().await.unwrap();
    let cleared = harness
        .concierge(&[
            "defaults",
            "set",
            "--model",
            "default",
            "--thinking",
            "default",
        ])
        .await;

    assert!(set.status.success(), "{set:?}");
    assert!(
        text(&set.stdout).contains(
            "Model                     opus\n\
             Thinking level            Extra high\n"
        ),
        "{}",
        text(&set.stdout)
    );
    assert_eq!(stored.defaults.model.as_deref(), Some("opus"));
    assert_eq!(stored.defaults.thinking_level, Some(ThinkingLevel::Xhigh));
    assert!(cleared.status.success(), "{cleared:?}");
    assert!(
        text(&cleared.stdout).contains(
            "Model                     Claude Code's default\n\
             Thinking level            Claude Code's default\n"
        ),
        "{}",
        text(&cleared.stdout)
    );
    harness.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn defaults_set_refuses_a_model_name_that_could_be_a_flag() {
    let harness = Harness::start(&format!("{HANDSHAKE}{REPLY}"));

    let output = harness
        .concierge(&["defaults", "set", "--model=--bare"])
        .await;

    assert!(!output.status.success(), "{output:?}");
    assert!(
        text(&output.stderr).contains("isn't a model name"),
        "{}",
        text(&output.stderr)
    );
    harness.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn defaults_set_with_nothing_named_is_a_usage_error() {
    let harness = Harness::start(&format!("{HANDSHAKE}{REPLY}"));

    let output = harness.concierge(&["defaults", "set"]).await;

    assert!(!output.status.success(), "{output:?}");
    assert_eq!(text(&output.stdout), "");
    assert!(
        text(&output.stderr).contains("name what to change"),
        "{}",
        text(&output.stderr)
    );
    harness.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn defaults_set_refuses_a_grant_its_level_does_not_permit() {
    let harness = Harness::start(&format!("{HANDSHAKE}{REPLY}"));

    let output = harness
        .concierge(&[
            "defaults",
            "set",
            "--access",
            "home",
            "--grant",
            "computer-use",
        ])
        .await;

    assert!(!output.status.success(), "{output:?}");
    assert!(
        text(&output.stderr).contains("Computer use needs Full access"),
        "{}",
        text(&output.stderr)
    );
    harness.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn chat_starts_with_the_default_grants_unless_told_otherwise() {
    let harness = Harness::start(&format!("{HANDSHAKE}{REPLY}"));
    let client = harness.client().await;
    client
        .set_new_task_defaults(defaults(
            AccessLevel::FullAccess,
            ApprovalMode::Ask,
            &[Grant::BrowserControl],
            true,
        ))
        .await
        .unwrap();

    let by_default = harness.concierge(&["chat", "hello"]).await;
    let none = harness.concierge(&["chat", "--no-grants", "hello"]).await;
    let named = harness
        .concierge(&["chat", "--grant", "computer-use", "hello"])
        .await;
    let both = harness
        .concierge(&["chat", "--no-grants", "--grant", "computer-use", "hello"])
        .await;

    let new_task = |output: &Output| -> TaskId {
        text(&output.stderr)
            .lines()
            .find_map(|line| line.strip_prefix("Task "))
            .unwrap()
            .parse()
            .unwrap()
    };
    let tasks = client.list_tasks(true).await.unwrap();
    let grants_of = |task: TaskId| {
        tasks
            .iter()
            .find(|info| info.id == task)
            .unwrap()
            .grants
            .clone()
    };
    assert_eq!(grants_of(new_task(&by_default)), [Grant::BrowserControl]);
    assert_eq!(grants_of(new_task(&none)), Vec::<Grant>::new());
    assert_eq!(grants_of(new_task(&named)), [Grant::ComputerUse]);
    assert!(!both.status.success(), "{both:?}");
    assert!(text(&both.stderr).contains("cannot be used with"));
    harness.stop().await;
}
