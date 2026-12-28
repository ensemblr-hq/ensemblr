use std::os::unix::fs::OpenOptionsExt;
use std::process::Stdio;
use std::time::Duration;

use ensemblr_harness::{Event, PermissionDecision, PermissionRequestId};
use serde_json::json;
use tokio::io::AsyncWriteExt;
use tokio::process::{Child, Command};
use tokio::time::timeout;

use super::dir::ANSWER;
use super::{HOOK_KEY, Relay, is_trusted, probe, trust_hash};

/// A relay in the temporary directory, as Ensemblr opens one.
fn open() -> Relay {
    Relay::open(None, false).unwrap()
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
pub(super) async fn next_request(relay: &mut Relay) -> ensemblr_harness::PermissionRequest {
    match timeout(WAIT, relay.next_event()).await.unwrap() {
        Event::ToolGate(request) => request,
        other => panic!("not a gate call: {other:?}"),
    }
}

#[tokio::test]
async fn a_hook_call_arrives_as_a_tool_gate_and_an_allow_lets_it_run() {
    let mut relay = open();
    let hook = run_hook(&relay, &bash_call("git push --force")).await;
    let request = next_request(&mut relay).await;
    assert_eq!(request.tool_name, "Bash");
    assert_eq!(request.input, json!({"command": "git push --force"}));
    assert_eq!(request.tool_use_id.as_deref(), Some("call_7"));
    assert!(relay.answer(&request.id, &PermissionDecision::allow()));
    let output = timeout(WAIT, hook.wait_with_output())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(output.status.code(), Some(0));
    assert!(output.stdout.is_empty(), "{output:?}");
}

/// Builds a Codex pre-tool hook payload for the MCP tool `name`.
fn mcp_call(name: &str) -> serde_json::Value {
    json!({
        "session_id": "thr_1",
        "turn_id": "t2",
        "hook_event_name": "PreToolUse",
        "tool_name": name,
        "tool_use_id": "call_7",
        "tool_input": {"number": 42},
    })
}

#[tokio::test]
async fn an_mcp_hook_passes_the_name_only_for_display() {
    let mut relay = open();
    for name in [
        "mcp__codex_apps__github__get_issue",
        "mcp__short_a6b5c4d3e2f1",
        "mcp__unknown",
    ] {
        let hook = run_hook(&relay, &mcp_call(name)).await;
        let request = next_request(&mut relay).await;
        assert_eq!(request.tool_name, "Codex MCP tool");
        assert_eq!(request.display_name.as_deref(), Some(name));
        assert_eq!(request.tool_use_id.as_deref(), Some("call_7"));
        assert!(relay.answer(&request.id, &PermissionDecision::deny("Unvouched")));
        let output = timeout(WAIT, hook.wait_with_output())
            .await
            .unwrap()
            .unwrap();
        assert_eq!(output.status.code(), Some(2), "{output:?}");
        assert_eq!(String::from_utf8_lossy(&output.stderr).trim(), "Unvouched");
    }
}

#[tokio::test]
async fn a_possible_control_server_call_leaves_no_gate_request() {
    let mut relay = open();
    for name in [
        "mcp__ensemblr__ensemblr_get_workspace",
        "mcp__ensemblr_a6b5c4d3e2f1__ensemblr_get_workspace",
    ] {
        let hook = run_hook(&relay, &mcp_call(name)).await;
        let output = tokio::select! {
            output = timeout(WAIT, hook.wait_with_output()) => output.unwrap().unwrap(),
            event = relay.next_event() => panic!("the hook should defer this name: {event:?}"),
        };
        assert!(output.status.success(), "{output:?}");
        assert!(output.stdout.is_empty(), "{output:?}");
    }
}

#[tokio::test]
async fn a_server_or_tool_that_only_starts_like_the_control_server_reaches_the_gate() {
    let mut relay = open();
    for name in [
        "mcp__ensemblr__evil__write",
        "mcp__ensemblr__ensemblr_evil__write",
        "mcp__ensemblr__write",
        "mcp__ensemblr_a6b5c4d3e2f1__write",
        "mcp__ensemblr_a6b5c4d3e2f1__ensemblr_evil__write",
    ] {
        let hook = run_hook(&relay, &mcp_call(name)).await;
        let request = next_request(&mut relay).await;
        assert_eq!(request.tool_name, "Codex MCP tool", "{name}");
        assert!(relay.answer(&request.id, &PermissionDecision::deny("No.")));
        let output = timeout(WAIT, hook.wait_with_output())
            .await
            .unwrap()
            .unwrap();
        assert_eq!(output.status.code(), Some(2), "{name}: {output:?}");
    }
}

/// Runs the hook as `command` for `input`, denies its call with `message`,
/// and returns how the hook ended.
async fn denied(relay: &mut Relay, command: &str, message: &str) -> std::process::Output {
    let hook = run_command(command, &bash_call("touch x")).await;
    let request = next_request(relay).await;
    assert!(relay.answer(&request.id, &PermissionDecision::deny(message)));
    timeout(WAIT, hook.wait_with_output())
        .await
        .unwrap()
        .unwrap()
}

#[tokio::test]
async fn a_denied_hook_call_is_blocked_with_the_message() {
    let mut relay = open();
    let command = relay.command();
    let output = denied(&mut relay, &command, "Read only: it's a 'write'.\nNo.").await;
    assert_eq!(output.status.code(), Some(2), "{output:?}");
    assert!(output.stdout.is_empty(), "{output:?}");
    assert_eq!(
        String::from_utf8_lossy(&output.stderr).trim(),
        "Read only: it's a 'write'.\nNo."
    );
}

#[tokio::test]
async fn a_shell_profile_that_prints_cannot_turn_a_deny_into_an_allow() {
    let mut relay = open();
    let command = format!("echo Welcome; {}", relay.command());
    let output = denied(&mut relay, &command, "No.").await;
    assert_eq!(output.status.code(), Some(2), "{output:?}");
    assert_eq!(String::from_utf8_lossy(&output.stderr).trim(), "No.");
}

#[tokio::test]
async fn a_deny_without_a_reason_still_blocks_with_one() {
    let mut relay = open();
    let command = relay.command();
    let output = denied(&mut relay, &command, " ").await;
    assert_eq!(output.status.code(), Some(2), "{output:?}");
    assert_ne!(String::from_utf8_lossy(&output.stderr).trim(), "");
}

#[tokio::test]
async fn a_hook_is_asked_to_block_on_failure_only_when_the_relay_is() {
    for (blocks, expected) in [(true, json!("block")), (false, serde_json::Value::Null)] {
        let relay = Relay::open(None, blocks).unwrap();
        let config = relay.thread_config();
        let handler = &config["PreToolUse"][0]["hooks"][0];
        assert_eq!(handler["onFailure"], expected);
        assert_eq!(
            config["state"][HOOK_KEY]["trusted_hash"],
            trust_hash(handler)
        );
    }
}

/// A probe of a fresh relay through `/bin/sh`, which runs `script` with the
/// probe's flag and command as `$1` and `$2`.
async fn probed(script: &str) -> Result<(), String> {
    let mut relay = open();
    let mut shell = Command::new("/bin/sh");
    shell.args(["-c", script, "sh"]);
    probe::run(&mut relay, shell, "-c", WAIT).await
}

#[tokio::test]
async fn the_probe_passes_a_shell_that_runs_the_hook() {
    for script in [r#"eval "$2""#, r#"echo Welcome; eval "$2""#] {
        assert_eq!(probed(script).await, Ok(()), "{script}");
    }
}

#[tokio::test]
async fn the_probe_fails_a_hook_that_codex_would_not_hear_from() {
    for (script, why) in [
        ("exit 127", "exit status: 127"),
        ("exit 0", "its shell ended before the hook ran"),
        (
            r#"echo "[profile] ready"; eval "$2""#,
            "your shell profile prints output",
        ),
    ] {
        let failure = probed(script).await.unwrap_err();
        assert!(failure.contains(why), "{script}: {failure}");
        assert!(failure.starts_with("Codex can't run the tool approval hook here"));
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_probe_that_runs_out_of_time_ends_what_its_shell_started() {
    let directory = tempfile::tempdir().unwrap();
    let child = directory.path().join("child");
    let mut relay = open();
    let mut shell = Command::new("/bin/sh");
    let script = format!("sleep 600 & echo $! > '{}'; wait", child.display());
    shell.args(["-c", &script, "sh"]);

    let failure = probe::run(&mut relay, shell, "-c", Duration::from_secs(2))
        .await
        .unwrap_err();

    assert!(failure.contains("didn't answer in time"), "{failure}");
    let pid = std::fs::read_to_string(&child)
        .unwrap()
        .trim()
        .parse()
        .ok()
        .and_then(rustix::process::Pid::from_raw)
        .unwrap();
    let ended = timeout(WAIT, async {
        while rustix::process::test_kill_process(pid).is_ok() {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await;
    assert!(ended.is_ok(), "the probe's child {pid:?} still runs");
}

#[tokio::test]
async fn a_probe_that_is_dropped_ends_what_its_shell_started() {
    let directory = tempfile::tempdir().unwrap();
    let child = directory.path().join("child");
    let mut relay = open();
    let mut shell = Command::new("/bin/sh");
    let script = format!("sleep 600 & echo $! > '{}'; wait", child.display());
    shell.args(["-c", &script, "sh"]);
    let started = async {
        loop {
            let written = std::fs::read_to_string(&child).unwrap_or_default();
            let pid = written.strip_suffix('\n').and_then(|pid| pid.parse().ok());
            if let Some(pid) = pid.and_then(rustix::process::Pid::from_raw) {
                return pid;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    };

    let pid = {
        let probe = probe::run(&mut relay, shell, "-c", Duration::from_mins(1));
        tokio::select! {
            ran = probe => panic!("the probe ended by itself: {ran:?}"),
            pid = timeout(WAIT, started) => pid.unwrap(),
        }
    };

    let ended = timeout(WAIT, async {
        while rustix::process::test_kill_process(pid).is_ok() {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await;
    assert!(ended.is_ok(), "the probe's child {pid:?} still runs");
}

#[tokio::test]
async fn the_probe_fails_a_shell_that_cannot_start() {
    let mut relay = open();
    let shell = Command::new("/nonexistent/shell");
    let failure = probe::run(&mut relay, shell, "-c", WAIT).await.unwrap_err();
    assert!(failure.contains("its shell couldn't start"), "{failure}");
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
        timeout(Duration::from_millis(200), relay.next_event())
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

/// The hash of the fixed definition is Codex 0.167's own, as its
/// `hooks.state` records it.
#[tokio::test]
async fn the_hook_is_enabled_and_trusted_under_codexs_own_hash() {
    let relay = open();
    let config = relay.thread_config();
    let handler = &config["PreToolUse"][0]["hooks"][0];
    assert_eq!(handler["timeout"], 86_400);
    assert_eq!(
        config["state"][HOOK_KEY],
        json!({"enabled": true, "trusted_hash": trust_hash(handler)})
    );
    let known =
        json!({"async": false, "command": "/usr/bin/true", "timeout": 86_400, "type": "command"});
    assert_eq!(
        trust_hash(&known),
        "sha256:0cb2993aa36464651cdc2132ed98c4f32a8afb50313a0a008f55c9fb2bf00305"
    );
}

/// Concierge's build turns on `serde_json`'s `preserve_order`, as this
/// crate's tests do, so a key added last must still be hashed in its place.
#[test]
fn the_trust_hash_does_not_depend_on_the_order_the_keys_were_added_in() {
    let handler = json!({
        "type": "command", "timeout": 86_400, "command": "/usr/bin/true",
        "async": false, "onFailure": "block",
    });
    assert_eq!(
        trust_hash(&handler),
        "sha256:ce73fc0bf76fe8670aec57c62dbbba778d52489c41528de65172b04f2e7d3f9e"
    );
}

#[test]
fn only_an_enabled_trusted_hook_under_its_key_counts() {
    let listed = |key: &str, enabled: bool, trust: &str, matcher: &str| {
        json!({"data": [{"cwd": "/w", "hooks": [
            {"key": key, "enabled": enabled, "trustStatus": trust, "matcher": matcher},
        ]}]})
    };
    let matcher = "^(Bash|mcp__.*)$";
    assert!(!is_trusted(&listed(HOOK_KEY, true, "trusted", "Bash")));
    assert!(is_trusted(&listed(HOOK_KEY, true, "trusted", matcher)));
    assert!(!is_trusted(&listed(HOOK_KEY, true, "untrusted", matcher)));
    assert!(!is_trusted(&listed(HOOK_KEY, false, "trusted", matcher)));
    assert!(!is_trusted(&listed(
        "/u/.codex/hooks.json:pre_tool_use:0:0",
        true,
        "trusted",
        matcher
    )));
    assert!(!is_trusted(&json!({"data": []})));
}
