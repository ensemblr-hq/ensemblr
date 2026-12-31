use std::os::unix::fs::OpenOptionsExt;
use std::process::Stdio;
use std::time::Duration;

use crate::{HookCall, PermissionDecision, PermissionRequestId};
use serde_json::json;
use tokio::io::AsyncWriteExt;
use tokio::process::{Child, Command};
use tokio::time::timeout;

use super::HookRelay as Relay;
use super::dir::ANSWER;

/// A relay in the temporary directory, as Ensemblr opens one.
fn open() -> Relay {
    Relay::open(None, "gate").unwrap()
}

pub(super) const WAIT: Duration = Duration::from_secs(10);

/// Runs the hook as Codex does: its command line through a login shell's
/// `-c`, the hook's input on stdin.
pub(super) async fn run_hook(relay: &Relay, input: &serde_json::Value) -> Child {
    run_command(&relay.command(), input).await
}

/// Runs `command` through `/bin/sh -c` with `input` on its stdin, and
/// returns it running.
async fn run_command(command: &str, input: &serde_json::Value) -> Child {
    let mut child = Command::new("/bin/sh")
        .arg("-c")
        .arg(command)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    stdin.write_all(input.to_string().as_bytes()).await.unwrap();
    drop(stdin);
    child
}

/// The hook's input for a shell call of `command`.
pub(super) fn bash_call(command: &str) -> serde_json::Value {
    json!({
        "session_id": "thr_1",
        "hook_event_name": "PreToolUse",
        "tool_name": "Bash",
        "tool_use_id": "call_7",
        "tool_input": {"command": command},
    })
}

/// The next call `relay` puts to the gate. Fails the test on any other event,
/// or when none comes.
pub(super) async fn next_request(relay: &mut Relay) -> HookCall {
    timeout(WAIT, relay.next_call()).await.unwrap()
}

/// Another process of the same user writes to the call's FIFO before the
/// session does.
#[tokio::test]
async fn an_allow_without_the_calls_token_blocks_it() {
    let mut relay = open();
    let hook = run_hook(&relay, &bash_call("git push --force")).await;
    let request = next_request(&mut relay).await;
    let fifo = relay.open[&request.id].directory.path().join("a");
    tokio::task::spawn_blocking(move || std::fs::write(fifo, "allow\n"))
        .await
        .unwrap()
        .unwrap();
    let output = timeout(WAIT, hook.wait_with_output())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(output.status.code(), Some(2), "{output:?}");
}

#[tokio::test]
async fn a_hook_call_nobody_answers_is_blocked_at_its_deadline() {
    let mut relay = open();
    let command = relay.command_with(Duration::from_secs(1));
    let hook = run_command(&command, &bash_call("touch x")).await;
    let _unanswered = next_request(&mut relay).await;
    let output = timeout(WAIT, hook.wait_with_output())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(output.status.code(), Some(2), "{output:?}");
}

/// A writer's nonblocking open succeeds only once the script's `cat` has the
/// FIFO open, and held, it leaves that `cat` blocked in its read.
#[tokio::test]
async fn a_hook_call_whose_answer_fifo_is_removed_is_blocked_long_before_its_deadline() {
    let mut relay = open();
    let command = relay.command_with(Duration::from_hours(1));
    let hook = run_command(&command, &bash_call("touch x")).await;
    let _unanswered = next_request(&mut relay).await;
    let fifo = relay
        .open
        .values()
        .next()
        .unwrap()
        .directory
        .path()
        .join(ANSWER);
    let writer = timeout(WAIT, async {
        loop {
            let opened = std::fs::OpenOptions::new()
                .write(true)
                .custom_flags(nix::fcntl::OFlag::O_NONBLOCK.bits())
                .open(&fifo);
            match opened {
                Ok(writer) => break writer,
                Err(_) => tokio::time::sleep(Duration::from_millis(10)).await,
            }
        }
    })
    .await
    .unwrap();
    std::fs::remove_file(&fifo).unwrap();

    let output = timeout(WAIT, hook.wait_with_output())
        .await
        .unwrap()
        .unwrap();
    drop(writer);
    assert_eq!(output.status.code(), Some(2), "{output:?}");
}

#[tokio::test]
async fn a_hook_call_with_no_session_to_judge_it_is_blocked() {
    let relay = open();
    let command = relay.command();
    drop(relay);
    let output = timeout(
        WAIT,
        Command::new("/bin/sh")
            .arg("-c")
            .arg(command)
            .stdin(Stdio::null())
            .output(),
    )
    .await
    .unwrap()
    .unwrap();
    assert_eq!(output.status.code(), Some(2), "{output:?}");
    assert!(
        String::from_utf8_lossy(&output.stderr)
            .contains("This call could not be checked, so it did not run.")
    );
}

#[tokio::test]
async fn an_unreadable_hook_call_is_refused_without_reaching_the_caller() {
    let mut relay = open();
    let mut child = Command::new("/bin/sh")
        .arg("-c")
        .arg(relay.command())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    stdin.write_all(b"not json").await.unwrap();
    drop(stdin);
    let output = timeout(WAIT, child.wait_with_output())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(output.status.code(), Some(2), "{output:?}");
    assert_eq!(
        String::from_utf8_lossy(&output.stderr).trim(),
        "The hook's input couldn't be read."
    );
    assert!(
        timeout(Duration::from_millis(200), relay.next_call())
            .await
            .is_err()
    );
}

#[tokio::test]
async fn only_the_hooks_own_calls_are_answered_by_it() {
    let mut relay = open();
    let theirs = PermissionRequestId::new("7".to_owned());
    assert!(!relay.answer(&theirs, &PermissionDecision::allow()));
}
