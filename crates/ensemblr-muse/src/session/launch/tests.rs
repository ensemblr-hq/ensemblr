//! The start-up handshake and proof, against a fake `muse serve` that runs the
//! real relay script, and against the installed CLI with `MUSE_CLI_TESTS=1`.

mod environment;
mod mcp;

use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use ensemblr_harness::{HookRelay, SessionError, SpawnSettings, StartError};
use serde_json::{Value, json};
use tokio::io::{AsyncWriteExt, DuplexStream};
use tokio::process::Command;
use tokio::sync::mpsc;

use super::proof::prove;
use super::{Handshake, Mode, declare_wire_hook, has_project_hooks, spawn, start_process};
use crate::muse::Muse;
use crate::session::MuseBackend;

/// How long a wait gets before the test counts as hung.
const PATIENCE: Duration = Duration::from_secs(30);

/// The id the fake gives its throwaway session.
const PROBE: &str = "probe";

/// The one way a fake `muse` departs from 1.5.5.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Fault {
    None,
    DroppedCommandHook,
    BothHooksDropped,
    MissingWireHook,
    RejectedWithoutWireHook,
    NoAnswer,
    CommandHookDenialIgnored,
    ReplaysTheFirstRejection,
    ReplyField(&'static str, Tamper),
    CompletionField(&'static str, Tamper),
    /// The command hook's input has the field at this JSON pointer tampered
    /// with.
    CommandHookField(&'static str, Tamper),
    /// The wire hook's parameters have the field at this JSON pointer tampered
    /// with.
    WireHookField(&'static str, Tamper),
}

/// What happens to one field a hook reports.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tamper {
    Omitted,
    Wrong,
}

/// Omits or changes the field of `value` at `pointer`.
///
/// Takes the value, the pointer and what to do.
fn tamper(value: &mut Value, pointer: &str, how: Tamper) {
    let (parent, field) = pointer.rsplit_once('/').expect("a pointer");
    let parent = value
        .pointer_mut(parent)
        .and_then(Value::as_object_mut)
        .expect("the field's object");
    assert!(parent.contains_key(field), "no field at {pointer}");
    match how {
        Tamper::Omitted => parent.remove(field),
        Tamper::Wrong => parent.insert(field.to_owned(), json!("wrong")),
    };
}

/// The fake's side of the pipes.
struct Fake {
    fault: Fault,
    requests: mpsc::UnboundedReceiver<String>,
    replies: DuplexStream,
    relay_command: String,
    first: Option<Value>,
}

impl Fake {
    /// Writes one message to the client.
    ///
    /// Takes the message.
    async fn say(&mut self, message: Value) {
        let line = format!("{message}\n");
        self.replies
            .write_all(line.as_bytes())
            .await
            .expect("the client reads");
    }

    /// The next message the client writes, or `None` once it is gone.
    async fn heard(&mut self) -> Option<Value> {
        let line = self.requests.recv().await?;
        Some(serde_json::from_str(&line).expect("JSON"))
    }

    /// Runs the relay as Muse runs a command hook, with the input Muse 1.5.5
    /// gives for a `userShell` command, and says whether it let the call through.
    ///
    /// Takes the command's id and the command.
    async fn command_hook(&self, command_id: &Value, command: &Value) -> bool {
        let id = command_id.as_str().expect("a command id");
        let mut input = json!({"hook_event_name": "PreToolUse", "session_id": PROBE,
            "turn_id": id, "tool_use_id": format!("user_shell_{id}"), "tool_name": "shell",
            "tool_input": {"command": command}, "cwd": "/", "model": "unknown"});
        if let Fault::CommandHookField(pointer, how) = self.fault {
            tamper(&mut input, pointer, how);
        }
        let mut hook = Command::new("/bin/sh")
            .args(["-c", &self.relay_command])
            .stdin(Stdio::piped())
            .stderr(Stdio::null())
            .kill_on_drop(true)
            .spawn()
            .expect("sh");
        let mut stdin = hook.stdin.take().expect("stdin");
        stdin
            .write_all(input.to_string().as_bytes())
            .await
            .expect("hook input");
        drop(stdin);
        hook.wait().await.expect("the hook ends").success()
    }

    /// Asks the wire hook about `command`, as Muse 1.5.5 does for a `userShell`
    /// command, and says whether it let it through.
    ///
    /// Takes the command's id and the command.
    async fn wire_hook(&mut self, command_id: &Value, command: &Value) -> bool {
        let mut params = json!({"sessionId": PROBE, "turnId": command_id, "pluginId": "ensemblr",
            "hookId": "gate", "event": "preToolUse", "timeoutMs": 9999,
            "input": {"session": PROBE, "turn": command_id, "tool": "shell",
                "input": {"command": command}}});
        if let Fault::WireHookField(pointer, how) = self.fault {
            tamper(&mut params, pointer, how);
        }
        self.say(json!({"id": 900, "method": "hook/request", "params": params}))
            .await;
        let reply = self.heard().await;
        reply.is_some_and(|reply| reply["result"]["answer"] != "deny")
    }

    /// Answers one `session/userShell` for `command` as the fault has it.
    ///
    /// Takes the request id, command id and shell command, and sends their reply and completion.
    async fn user_shell(&mut self, id: &Value, command_id: &Value, command: &Value) {
        let mut reply =
            json!({"id": id, "result": {"status": "accepted", "commandId": command_id}});
        if let Fault::ReplyField(pointer, how) = self.fault {
            tamper(&mut reply, pointer, how);
        }
        self.say(reply).await;
        if self.fault == Fault::NoAnswer {
            return;
        }
        if self.fault == Fault::ReplaysTheFirstRejection
            && let Some(first) = self.first.clone()
        {
            self.say(first).await;
            return;
        }
        let dropped = matches!(
            self.fault,
            Fault::DroppedCommandHook | Fault::BothHooksDropped
        );
        let mut allowed = dropped || self.command_hook(command_id, command).await;
        if self.fault == Fault::CommandHookDenialIgnored {
            allowed = true;
        }
        let mut ran = allowed;
        let no_wire = matches!(
            self.fault,
            Fault::BothHooksDropped | Fault::MissingWireHook | Fault::RejectedWithoutWireHook
        );
        if allowed && !no_wire {
            ran = self.wire_hook(command_id, command).await;
        }
        if self.fault == Fault::RejectedWithoutWireHook {
            ran = false;
        }
        let status = if ran { "completed" } else { "rejected" };
        let mut completed = json!({"method": "item/completed", "params": {"sessionId": PROBE,
            "item": {"kind": "userShell", "status": status, "commandId": command_id, "commandText": command}}});
        if let Fault::CompletionField(pointer, how) = self.fault {
            tamper(&mut completed, pointer, how);
        }
        self.first.get_or_insert_with(|| completed.clone());
        self.say(completed).await;
    }

    /// Serves requests until the client is gone.
    async fn serve(mut self) {
        while let Some(message) = self.heard().await {
            let id = message["id"].clone();
            match message["method"].as_str() {
                Some("session/start") => {
                    self.say(json!({"method": "session/branchChanged", "params": {}}))
                        .await;
                    self.say(json!({"method": "session/started",
                        "params": {"session": {"sessionId": PROBE}}}))
                        .await;
                    self.say(json!({"id": id, "result": {"session": {"sessionId": PROBE}}}))
                        .await;
                }
                Some("session/userShell") => {
                    let params = message["params"].clone();
                    self.user_shell(&id, &params["commandId"], &params["commandText"])
                        .await;
                }
                other => panic!("the proof sent {other:?}"),
            }
        }
    }
}

/// Runs the proof against a fake with `fault`.
///
/// Takes the fault and how long each run gets. Returns the outcome and the
/// messages kept for the real session.
async fn proof(fault: Fault, timeout: Duration) -> (Result<(), StartError>, Vec<Value>) {
    let scratch = tempfile::tempdir().expect("scratch");
    let mut relay = HookRelay::open(Some(scratch.path()), "t-").expect("relay");
    let (stdin, requests) = mpsc::unbounded_channel();
    let (replies, stdout) = tokio::io::duplex(64 * 1024);
    let fake = tokio::spawn(
        Fake {
            fault,
            requests,
            replies,
            relay_command: relay.command(),
            first: None,
        }
        .serve(),
    );
    let mut handshake = Handshake::new(stdin.downgrade(), stdout);
    let outcome = tokio::time::timeout(
        PATIENCE,
        prove(&mut handshake, &mut relay, scratch.path(), ":", timeout),
    )
    .await
    .expect("the proof ends");
    fake.abort();
    (outcome, handshake.unread)
}

/// The sentence a refusal shows.
///
/// Takes the outcome and returns the sentence.
fn refusal(outcome: Result<(), StartError>) -> String {
    match outcome {
        Err(StartError::Handshake(SessionError::Refused(reason))) => reason,
        other => panic!("expected a refusal, got {other:?}"),
    }
}

#[tokio::test]
async fn both_hooks_shown_to_stop_the_call_pass_and_only_others_messages_are_kept() {
    let (outcome, unread) = proof(Fault::None, PATIENCE).await;

    outcome.expect("proven");
    assert_eq!(
        unread,
        [json!({"method": "session/branchChanged", "params": {}})]
    );
}

#[tokio::test]
async fn malformed_acceptance_and_completion_refuse_the_start() {
    for how in [Tamper::Omitted, Tamper::Wrong] {
        for fault in [
            Fault::ReplyField("/result/status", how),
            Fault::ReplyField("/result/commandId", how),
            Fault::CompletionField("/params/item/commandText", how),
        ] {
            let (outcome, _) = proof(fault, PATIENCE).await;
            assert!(
                refusal(outcome).contains("can't start"),
                "{fault:?} was accepted"
            );
        }
    }
}

#[tokio::test]
async fn a_hook_that_is_missing_or_ignored_refuses_the_start() {
    for fault in [
        Fault::DroppedCommandHook,
        Fault::BothHooksDropped,
        Fault::MissingWireHook,
        Fault::RejectedWithoutWireHook,
        Fault::CommandHookDenialIgnored,
    ] {
        let (outcome, _) = proof(fault, PATIENCE).await;

        assert!(
            refusal(outcome).contains("can't start"),
            "{fault:?} was accepted"
        );
    }
}

#[tokio::test]
async fn a_command_hook_call_that_isnt_exactly_the_test_commands_refuses_the_start() {
    for pointer in [
        "/hook_event_name",
        "/session_id",
        "/turn_id",
        "/tool_use_id",
        "/tool_name",
        "/tool_input",
        "/tool_input/command",
    ] {
        for how in [Tamper::Omitted, Tamper::Wrong] {
            let fault = Fault::CommandHookField(pointer, how);

            let (outcome, _) = proof(fault, PATIENCE).await;

            assert!(refusal(outcome).contains("another call"), "{fault:?}");
        }
    }
}

#[tokio::test]
async fn a_wire_hook_request_that_isnt_exactly_the_test_commands_refuses_the_start() {
    for pointer in [
        "/pluginId",
        "/hookId",
        "/event",
        "/sessionId",
        "/turnId",
        "/input",
        "/input/session",
        "/input/turn",
        "/input/tool",
        "/input/input",
        "/input/input/command",
    ] {
        for how in [Tamper::Omitted, Tamper::Wrong] {
            let fault = Fault::WireHookField(pointer, how);

            let (outcome, _) = proof(fault, PATIENCE).await;

            assert!(refusal(outcome).contains("another call"), "{fault:?}");
        }
    }
}

#[tokio::test]
async fn a_test_command_that_never_ends_refuses_the_start() {
    let (outcome, _) = proof(Fault::NoAnswer, Duration::from_millis(200)).await;

    assert!(refusal(outcome).contains("in time"));
}

#[tokio::test]
async fn an_older_release_or_a_missing_capability_refuses_the_start() {
    for (version, granted, expected) in [
        ("1.5.4", json!(["userShell"]), "too old"),
        ("unknown", json!(["userShell"]), "too old"),
        ("1.5.5", json!([]), "userShell"),
    ] {
        let (stdin, mut requests) = mpsc::unbounded_channel();
        let (mut replies, stdout) = tokio::io::duplex(4096);
        let answer = json!({"id": 1, "result": {"serverInfo": {"version": version},
            "grantedCapabilities": granted}});
        let fake = tokio::spawn(async move {
            requests.recv().await.expect("initialize");
            replies
                .write_all(format!("{answer}\n").as_bytes())
                .await
                .expect("answer");
            (requests, replies)
        });
        let mut handshake = Handshake::new(stdin.downgrade(), stdout);

        let outcome = handshake.initialize(&["userShell"]).await;

        assert!(refusal(outcome).contains(expected), "{version} {expected}");
        fake.await.expect("fake");
    }
}

#[tokio::test]
async fn an_earlier_runs_rejection_doesnt_count_for_the_next_one() {
    let (outcome, _) = proof(Fault::ReplaysTheFirstRejection, Duration::from_secs(5)).await;

    assert!(refusal(outcome).contains("in time"));
}

#[tokio::test]
async fn a_sign_in_muse_needs_and_lacks_reads_as_signed_out() {
    for (account, signed_in) in [
        (
            json!({"state": "loggedOut", "credentialRequired": true}),
            false,
        ),
        (json!({"state": "loggedOut"}), false),
        (
            json!({"state": "loggedOut", "credentialRequired": false}),
            true,
        ),
        (
            json!({"state": "accountLogin", "credentialRequired": true}),
            true,
        ),
    ] {
        let (stdin, mut requests) = mpsc::unbounded_channel();
        let (mut replies, stdout) = tokio::io::duplex(4096);
        let fake = tokio::spawn(async move {
            for (id, result) in [(1, account), (2, json!({"models": []}))] {
                if requests.recv().await.is_none() {
                    break;
                }
                let line = format!("{}\n", json!({"id": id, "result": result}));
                replies.write_all(line.as_bytes()).await.expect("answer");
            }
            (requests, replies)
        });
        let mut handshake = Handshake::new(stdin.downgrade(), stdout);

        let outcome = handshake.signed_in().await;

        match outcome {
            Ok(()) => assert!(signed_in),
            Err(StartError::NotLoggedIn) => assert!(!signed_in),
            Err(other) => panic!("{other:?}"),
        }
        drop(stdin);
        fake.abort();
    }
}

#[tokio::test]
async fn repository_hooks_are_looked_for_up_to_the_root() {
    let scratch = tempfile::tempdir().expect("scratch");
    let inner = scratch.path().join("repo/sub");
    std::fs::create_dir_all(&inner).expect("folders");
    assert!(!has_project_hooks(&inner).await);

    std::fs::create_dir(scratch.path().join("repo/.muse")).expect("folder");
    std::fs::write(scratch.path().join("repo/.muse/hooks.json"), "{}").expect("hooks");

    assert!(has_project_hooks(&inner).await);
}

/// Settings that keep the installed CLI in `home`, so it reads no sign-in of the
/// user's.
///
/// Takes the scratch home and the working directory.
fn isolated(home: &Path, repository: &Path) -> SpawnSettings {
    let mut settings = SpawnSettings::new(repository);
    settings.environment = [
        ("HOME", home.to_path_buf()),
        ("XDG_CONFIG_HOME", home.join("config")),
    ]
    .map(|(name, value)| (name.into(), Some(value.into_os_string())))
    .into();
    settings
}

/// Points the CLI in `home` at a model on this machine: Muse runs hooks only
/// once it can resolve one. The start-up check calls none.
///
/// Takes the scratch home and the model's address.
fn use_local_model(home: &Path, base_url: &str) {
    let settings = json!({"schema_version": 1, "provider": "meta", "model": "muse-spark-1.3",
        "endpoint_transport": {"base_url": base_url, "auth": "command",
            "bearer_command": ["echo", "fake-local-only"]},
        "model_catalog": [{"provider_id": "meta", "profile_id": "tbh",
            "model_id": "muse-spark-1.3", "context_limit": 200_000, "is_default": true}],
        "telemetry": {"enabled": false}});
    std::fs::create_dir_all(home.join("config/muse")).expect("config");
    std::fs::write(home.join("config/muse/settings.json"), settings.to_string()).expect("settings");
}

/// A scratch home with a repository that has a hook leaving a mark.
///
/// Takes the home and returns the repository and the mark.
fn hooked_repository(home: &Path) -> (PathBuf, PathBuf) {
    let repository = home.join("repository");
    let mark = home.join("repository-hook-ran");
    std::fs::create_dir_all(repository.join(".muse")).expect("repository");
    let hook = json!({"type": "command", "command": format!("touch {}", mark.display())});
    let hooks = json!({"hooks": {"PreToolUse": [{"matcher": "*", "hooks": [hook]}]}});
    std::fs::write(repository.join(".muse/hooks.json"), hooks.to_string()).expect("hooks");
    (repository, mark)
}

/// An address no model answers on, for tests whose turns never reach one.
const NO_MODEL: &str = "http://127.0.0.1:9/v1";

/// Whether the tests that run the installed `muse` are asked for.
fn cli_tests() -> bool {
    std::env::var_os("MUSE_CLI_TESTS").is_some()
}

#[tokio::test]
async fn the_installed_cli_starts_checked_with_the_repositorys_hooks_off() {
    if !cli_tests() {
        return;
    }
    let scratch = tempfile::tempdir().expect("scratch");
    let home = scratch.path().canonicalize().expect("home");
    use_local_model(&home, NO_MODEL);
    let (repository, mark) = hooked_repository(&home);
    let backend = MuseBackend::new(Muse::new("muse".into()), home.join("data"));

    let launched = spawn(&backend, &isolated(&home, &repository), Mode::Session)
        .await
        .expect("a checked process");

    assert_eq!(launched.gate.project_hooks.keys().len(), 1);
    assert!(!mark.exists(), "the repository's hook ran");
}

#[tokio::test]
async fn the_installed_cli_runs_no_command_the_proof_denies() {
    if !cli_tests() {
        return;
    }
    let scratch = tempfile::tempdir().expect("scratch");
    let home = scratch.path().canonicalize().expect("home");
    use_local_model(&home, NO_MODEL);
    let marker = home.join("command-ran");
    let folder = home.join("proof");
    std::fs::create_dir_all(&folder).expect("folder");
    let backend = MuseBackend::new(Muse::new("muse".into()), home.join("data"));
    let settings = isolated(&home, &folder);
    let mut relay = HookRelay::open(Some(&home), "t-").expect("relay");
    let arguments = crate::config::serve_arguments(&settings, &relay.command(), &[]);
    let (_process, stdout, stdin) =
        start_process(&backend, &settings, &home.join("data"), None, &arguments)
            .await
            .expect("muse serve");
    let mut handshake = Handshake::new(stdin, stdout);
    handshake
        .initialize(&["sessionMcp", "userShell"])
        .await
        .expect("initialize");
    declare_wire_hook(&mut handshake).await.expect("declare");
    handshake.signed_in().await.expect("models");

    let command = format!("touch {}", marker.display());
    prove(&mut handshake, &mut relay, &folder, &command, PATIENCE)
        .await
        .expect("proven");

    assert!(!marker.exists(), "a denied command ran");
}

#[tokio::test]
async fn the_installed_cli_without_a_sign_in_reads_as_signed_out() {
    if !cli_tests() {
        return;
    }
    let scratch = tempfile::tempdir().expect("scratch");
    let home = scratch.path().canonicalize().expect("home");
    let backend = MuseBackend::new(Muse::new("muse".into()), home.join("data"));

    let outcome = spawn(&backend, &isolated(&home, &home), Mode::Session).await;

    assert!(
        matches!(outcome, Err(StartError::NotLoggedIn)),
        "{outcome:?}"
    );
}
