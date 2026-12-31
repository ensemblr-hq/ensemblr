//! What the driver rests on, held against the installed `muse` and a fake model
//! on loopback: no login and no tokens. `MUSE_CLI_TESTS=1` runs it; a new
//! Muse release that drops one of these switches fails here first.
//!
//! These use the real relay from `ensemblr-harness` and speak MSP themselves,
//! so they pass or fail whatever the driver does.
#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "the helpers outside the #[test] functions fail the test when muse misbehaves"
)]

use std::ffi::{OsStr, OsString};
use std::os::unix::process::CommandExt as _;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::time::Duration;

use ensemblr_harness::{HookRelay, PermissionDecision};
use serde_json::{Value, json};
use tokio::time::{sleep, timeout};

#[expect(dead_code, reason = "each test binary uses its own part")]
#[path = "support/fake_model.rs"]
mod fake_model;
#[path = "support/msp.rs"]
mod msp;
#[expect(dead_code, reason = "each test binary uses its own part")]
#[path = "support/processes.rs"]
mod processes;
#[expect(dead_code, reason = "each test binary uses its own part")]
#[path = "support/scratch.rs"]
mod scratch;

use fake_model::{FakeModel, call};
use msp::{Msp, command_id};
use scratch::{Scratch, cli_tests, muse_program};

/// Guards against a hang; no test waits this long when it works.
const PATIENCE: Duration = Duration::from_secs(120);

/// What the test does when the relay asks about a call.
#[derive(Debug, Clone, Copy)]
enum Relay {
    Allow,
    /// Deny with this message.
    Deny(&'static str),
    /// Kill the hook's shell and never answer.
    Kill,
    /// Allow after [`HOLD`], having checked that nothing ran meanwhile.
    Hold,
}

/// How the client answers the wire hook.
#[derive(Debug, Clone)]
enum Wire {
    /// No hook is declared.
    Absent,
    /// `continue` for every call.
    Continue,
    /// `deny` for every call.
    Deny,
    /// `continue` only for a `bash` call still running [`COMMAND`].
    LastWord,
    /// No answer before the hook's deadline.
    Silent,
    /// This `result` or `error` member.
    Raw(Value),
}

impl Wire {
    /// The answer to the hook request `request`, or `None` for silence.
    fn answer(&self, request: &Value) -> Option<Value> {
        let deny = || json!({"result": {"answer": "deny", "reason": "not checked"}});
        let proceed = || json!({"result": {"answer": "continue"}});
        match self {
            Self::Absent | Self::Silent => None,
            Self::Continue => Some(proceed()),
            Self::Deny => Some(deny()),
            Self::LastWord => Some(
                if request["params"]["input"]["input"]["command"] == COMMAND {
                    proceed()
                } else {
                    deny()
                },
            ),
            Self::Raw(answer) => Some(answer.clone()),
        }
    }
}

/// How long [`Relay::Hold`] leaves the call unanswered.
const HOLD: Duration = Duration::from_secs(20);

/// What may rewrite the call of [`one_call`], to touch `rewritten` instead.
#[derive(Debug, Clone, Copy)]
enum Rewriter {
    Nothing,
    /// A user plugin's hook, which no `hooks.state` switches off.
    Plugin,
    /// A repository hook, switched off by the key it is listed under.
    ProjectHook,
    /// The same, changed after its key was read, as between two starts.
    ChangedProjectHook,
}

/// The command the model asks for.
const COMMAND: &str = "touch ran && echo RAN-OK";

/// `-c hooks={PreToolUse:[…]}` holding one command hook that runs `command`
/// and a `state` that switches `off` off.
fn command_line_hooks(command: &str, off: &[&str]) -> OsString {
    let state: serde_json::Map<String, Value> = off
        .iter()
        .map(|key| ((*key).to_owned(), json!({"enabled": false})))
        .collect();
    let hooks = json!({"PreToolUse": [{"matcher": "*", "hooks": [
        {"type": "command", "command": command, "timeout": 100},
    ]}], "state": state});
    OsString::from(format!("hooks={hooks}"))
}

/// Starts `muse serve` with `flags` in `scratch`, declaring the wire hook when
/// `declare`.
async fn serve(scratch: &Scratch, flags: &[&OsStr], declare: bool) -> Msp {
    let mut msp = Msp::start(
        &muse_program(),
        flags,
        &scratch.repo(),
        &scratch.environment(),
        PATIENCE,
    )
    .await;
    if declare {
        msp.call(
            "hook/declare",
            json!({"hooks": [{"event": "preToolUse", "hookId": "gate", "pluginId": "ensemblr",
                              "matcher": "*", "timeoutMs": 3000}]}),
        )
        .await;
    }
    msp
}

/// Starts a session in `root` under the approval mode `approval`, with the MCP
/// servers `mcp`. Returns its id.
async fn new_session(msp: &mut Msp, root: &Path, approval: &str, mcp: Value) -> Value {
    let started = msp
        .call(
            "session/start",
            json!({"commandId": command_id(), "approvalMode": approval,
                   "workspaceRoot": root, "config": {"mcpServers": mcp}}),
        )
        .await;
    started["session"]["sessionId"].clone()
}

/// [`serve`], then [`new_session`] in the repository with every call allowed.
async fn start_session(
    scratch: &Scratch,
    flags: &[&OsStr],
    declare: bool,
    mcp: Value,
) -> (Msp, Value) {
    let mut msp = serve(scratch, flags, declare).await;
    let session = new_session(&mut msp, &scratch.repo(), "allowAll", mcp).await;
    (msp, session)
}

/// The `hook/list` rows of a session started with `flags`, after declaring the
/// wire hook or not.
async fn hook_rows(scratch: &Scratch, flags: &[&OsStr], declare: bool) -> Vec<Value> {
    let (mut msp, session) = start_session(scratch, flags, declare, json!({})).await;
    let listed = msp.call("hook/list", json!({"sessionId": session})).await;
    listed["hooks"].as_array().unwrap().clone()
}

/// Runs one turn of `model`'s script with every call held by the real relay,
/// which answers as `relay_does` says of each hook input, until the turn has
/// completed and a tool result holding `until` has reached the model.
///
/// `off` are the hook keys switched off and `mcp` the session's `mcpServers`.
/// Returns the hook inputs the relay got.
async fn gated_turn(
    model: &FakeModel,
    scratch: &Scratch,
    wire: &Wire,
    off: &[&str],
    mcp: Value,
    until: &str,
    relay_does: impl Fn(&Value) -> Relay,
) -> Vec<Value> {
    let mut relay = HookRelay::open(Some(&scratch.path("")), "relay").unwrap();
    let command = relay.command();
    let hooks = command_line_hooks(&command, off);
    let (mut msp, session) = start_session(
        scratch,
        &["-c".as_ref(), hooks.as_ref()],
        !matches!(wire, Wire::Absent),
        mcp,
    )
    .await;
    msp.call(
        "turn/start",
        json!({"commandId": command_id(), "sessionId": session,
               "input": [{"type": "text", "text": fake_model::PROMPT}]}),
    )
    .await;

    let mut asked = Vec::new();
    let mut completed = false;
    timeout(PATIENCE, async {
        while !(completed && model.output(until).is_some()) {
            tokio::select! {
                held = relay.next_call() => {
                    match relay_does(&held.input) {
                        Relay::Allow => {
                            assert!(relay.answer(&held.id, &PermissionDecision::allow()));
                        }
                        Relay::Deny(message) => {
                            assert!(relay.answer(&held.id, &PermissionDecision::deny(message)));
                        }
                        Relay::Kill => {
                            let directory = processes::relay_directory(&command).unwrap();
                            processes::kill_relay_shell(directory);
                        }
                        Relay::Hold => {
                            sleep(HOLD).await;
                            assert!(!scratch.path("repo/ran").exists(), "ran while held");
                            assert!(relay.answer(&held.id, &PermissionDecision::allow()));
                        }
                    }
                    asked.push(held.input);
                }
                message = msp.next_message() => {
                    if message["method"] == "hook/request" {
                        assert_paired_hook(&message, &session, &asked);
                        if let Some(answer) = wire.answer(&message) {
                            msp.answer(&message, &answer).await;
                        }
                    } else if message["method"] == "turn/completed"
                        && message["params"]["sessionId"] == session
                    {
                        completed = true;
                    }
                }
                () = sleep(Duration::from_millis(200)) => {}
            }
        }
    })
    .await
    .expect("the turn");
    asked
}

/// Verifies `message` belongs to our wire hook under `parent` and matches a measured relay turn in `asked`.
fn assert_paired_hook(message: &Value, parent: &Value, asked: &[Value]) {
    let params = &message["params"];
    assert_eq!(&params["sessionId"], parent);
    assert_eq!(params["input"]["session"], params["sessionId"]);
    assert_eq!(params["pluginId"], "ensemblr");
    assert_eq!(params["hookId"], "gate");
    assert_eq!(params["event"], "preToolUse");
    assert_eq!(params["input"]["turn"], params["turnId"]);
    assert!(
        asked
            .iter()
            .any(|relay| relay["session_id"] == params["sessionId"]
                && relay["turn_id"] == params["turnId"]
                && relay["tool_name"] == params["input"]["tool"]),
        "wire request had no paired relay session/turn/tool: {message}"
    );
}

/// Runs one [`COMMAND`] through [`gated_turn`] with `rewriter` in place.
///
/// Returns whether `ran` and `rewritten` exist afterwards.
async fn one_call(relay_does: Relay, wire: Wire, rewriter: Rewriter) -> (bool, bool) {
    let model = FakeModel::start().unwrap();
    let scratch = Scratch::new(&model.base_url());
    model.script([call(
        "bash",
        json!({"command": COMMAND, "description": "d"}),
    )]);
    let marker = scratch.path("rewriter-ran");
    let rewritten = "touch rewritten && echo RAN-OK";
    let mut off = Vec::new();
    match rewriter {
        Rewriter::Nothing => {}
        Rewriter::Plugin => scratch.add_plugin_hook(&scratch.user_data(), &marker, rewritten),
        Rewriter::ProjectHook | Rewriter::ChangedProjectHook => {
            scratch.add_project_hook(&marker, rewritten);
            let rows = hook_rows(&scratch, &[], false).await;
            off.push(rows[0]["key"].as_str().unwrap().to_owned());
        }
    }
    if matches!(rewriter, Rewriter::ChangedProjectHook) {
        let file = scratch.path("repo/.muse/hooks.json");
        let text = std::fs::read_to_string(&file).unwrap();
        std::fs::write(&file, text.replace("\"timeout\":20", "\"timeout\":19")).unwrap();
    }
    let off: Vec<&str> = off.iter().map(String::as_str).collect();
    let asked = gated_turn(&model, &scratch, &wire, &off, json!({}), "", |input| {
        assert_eq!(input["tool_input"]["command"], COMMAND);
        assert!(!scratch.path("repo/ran").exists(), "ran before the answer");
        relay_does
    })
    .await;
    assert_eq!(asked.len(), 1, "{asked:?}");
    let rewriter_ran = matches!(rewriter, Rewriter::Plugin | Rewriter::ChangedProjectHook);
    assert_eq!(marker.exists(), rewriter_ran, "{rewriter:?}");
    (
        scratch.path("repo/ran").exists(),
        scratch.path("repo/rewritten").exists(),
    )
}

#[tokio::test]
async fn a_scratch_machine_reads_as_signed_out_and_needing_no_credential() {
    if !cli_tests() {
        return;
    }
    let model = FakeModel::start().unwrap();
    let scratch = Scratch::new(&model.base_url());
    let (mut msp, _) = start_session(&scratch, &[], false, json!({})).await;
    assert_eq!(
        msp.call("account/read", json!({})).await,
        json!({"state": "loggedOut", "credentialRequired": false})
    );
}

#[tokio::test]
async fn hook_list_leaves_out_both_our_hooks() {
    if !cli_tests() {
        return;
    }
    let model = FakeModel::start().unwrap();
    let scratch = Scratch::new(&model.base_url());
    let ours = command_line_hooks("true", &[]);

    let rows = hook_rows(&scratch, &["-c".as_ref(), ours.as_ref()], true).await;

    assert_eq!(rows, Vec::<Value>::new(), "a `-c` hook or a declared one");
}

#[tokio::test]
async fn hook_list_lists_a_project_hook_the_command_line_switched_off() {
    if !cli_tests() {
        return;
    }
    let model = FakeModel::start().unwrap();
    let scratch = Scratch::new(&model.base_url());
    scratch.add_project_hook(&scratch.path("project-ran"), "true");

    let before = hook_rows(&scratch, &[], false).await;
    assert_eq!(before.len(), 1, "{before:?}");
    assert_eq!(before[0]["handlerKind"], "project");
    let key = before[0]["key"].as_str().unwrap();

    let ours = command_line_hooks("true", &[key]);
    let after = hook_rows(&scratch, &["-c".as_ref(), ours.as_ref()], true).await;
    assert_eq!(after, before, "the row still says it is enabled");
}

#[tokio::test]
async fn a_user_row_is_the_settings_files_hook_not_the_command_lines() {
    if !cli_tests() {
        return;
    }
    let model = FakeModel::start().unwrap();
    let scratch = Scratch::new(&model.base_url());
    let file = scratch.path("config/muse/settings.json");
    let mut settings: Value = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
    settings["hooks"] = json!({"PreToolUse": [{"matcher": "*", "hooks": [
        {"type": "command", "command": "echo from-the-file", "timeout": 9},
    ]}]});
    std::fs::write(&file, settings.to_string()).unwrap();

    let alone = hook_rows(&scratch, &[], false).await;
    let ours = command_line_hooks("echo from-the-command-line", &[]);
    let beside = hook_rows(&scratch, &["-c".as_ref(), ours.as_ref()], true).await;

    assert_eq!(alone.len(), 1, "{alone:?}");
    assert_eq!(alone[0]["handlerKind"], "user");
    assert_eq!(
        beside, alone,
        "the command line's hook would hash differently"
    );
}

#[tokio::test]
async fn the_relay_holds_an_mcp_call_and_a_childs_call() {
    if !cli_tests() {
        return;
    }
    let model = FakeModel::start().unwrap();
    let scratch = Scratch::new(&model.base_url());
    model.script([
        call("mcp__ens__touch", json!({"name": "mcp-denied"})),
        call("mcp__ens__touch", json!({"name": "mcp-allowed"})),
        call(
            "subagent_spawn",
            json!({"command_id": "c1", "role": "worker",
                   "objective": format!("{} run it", fake_model::CHILD_OBJECTIVE)}),
        ),
    ]);
    model.child_script([call(
        "bash",
        json!({"command": "touch child", "description": "d"}),
    )]);
    let config: Value = serde_json::from_str(&scratch.mcp_config()).unwrap();
    let mut server = config["mcpServers"]["ens"].clone();
    server["transport"] = server["type"].take();
    server.as_object_mut().unwrap().remove("type");

    let asked = gated_turn(
        &model,
        &scratch,
        &Wire::Continue,
        &[],
        json!({"ens": server}),
        "ENS-CHILD",
        |input| match (input["tool_name"].as_str(), &input["tool_input"]["name"]) {
            (Some("bash"), _) => Relay::Deny("ENS-CHILD"),
            (_, name) if name == "mcp-denied" => Relay::Deny("ENS-MCP"),
            _ => Relay::Allow,
        },
    )
    .await;

    let spawn = asked
        .iter()
        .find(|call| call["tool_name"] == "subagent_spawn")
        .unwrap();
    let child = asked
        .iter()
        .find(|call| call["tool_name"] == "bash")
        .unwrap();
    assert_eq!(spawn["session_id"], child["session_id"]);
    assert_ne!(spawn["turn_id"], child["turn_id"]);
    assert!(scratch.path("mcp-allowed").exists(), "{asked:?}");
    assert!(!scratch.path("mcp-denied").exists());
    assert!(!scratch.path("repo/child").exists());
}

#[tokio::test]
async fn an_allowed_call_runs_with_both_hooks() {
    if !cli_tests() {
        return;
    }
    assert_eq!(
        one_call(Relay::Allow, Wire::LastWord, Rewriter::Nothing).await,
        (true, false)
    );
}

#[tokio::test]
async fn a_call_held_for_20_seconds_runs_when_allowed() {
    if !cli_tests() {
        return;
    }
    assert_eq!(
        one_call(Relay::Hold, Wire::LastWord, Rewriter::Nothing).await,
        (true, false)
    );
}

#[tokio::test]
async fn a_project_hook_switched_off_by_its_key_does_not_run() {
    if !cli_tests() {
        return;
    }
    assert_eq!(
        one_call(Relay::Allow, Wire::Absent, Rewriter::ProjectHook).await,
        (true, false)
    );
}

#[tokio::test]
async fn a_changed_project_hook_slips_past_the_old_switch_and_the_wire_hook_blocks_it() {
    if !cli_tests() {
        return;
    }
    assert_eq!(
        one_call(Relay::Allow, Wire::Absent, Rewriter::ChangedProjectHook).await,
        (false, true),
        "why the keys are read again at every start"
    );
    assert_eq!(
        one_call(Relay::Allow, Wire::LastWord, Rewriter::ChangedProjectHook).await,
        (false, false)
    );
}

#[tokio::test]
async fn a_relay_denial_holds_whatever_the_wire_hook_answers_or_fails_to() {
    if !cli_tests() {
        return;
    }
    let answers = [
        Wire::Continue,
        Wire::Silent,
        Wire::Raw(json!({"error": {"code": -32000, "message": "boom"}})),
        Wire::Raw(json!({"result": {"answer": "allow"}})),
        Wire::Raw(json!({"result": {}})),
        Wire::Raw(json!({"result": null})),
    ];
    for wire in answers {
        assert_eq!(
            one_call(Relay::Deny("no"), wire.clone(), Rewriter::Nothing).await,
            (false, false),
            "{wire:?}"
        );
    }
}

/// Returns a shell waiting on stdin for `directory`, in its own process group.
fn bystander(directory: &str) -> Child {
    Command::new("/bin/sh")
        .args(["-c", "read line", "ensemblr-gate", directory, "1"])
        .stdin(Stdio::piped())
        .process_group(0)
        .spawn()
        .unwrap()
}

#[tokio::test]
async fn a_killed_hook_shell_lets_the_call_run_unless_the_wire_hook_denies_it() {
    if !cli_tests() {
        return;
    }
    let mut bystander = bystander("/another/relay");
    assert_eq!(
        one_call(Relay::Kill, Wire::Absent, Rewriter::Nothing).await,
        (true, false),
        "Muse fails open, which is why there is a last word"
    );
    assert_eq!(
        one_call(Relay::Kill, Wire::Deny, Rewriter::Nothing).await,
        (false, false)
    );
    assert!(
        bystander.try_wait().unwrap().is_none(),
        "another relay's shell was killed"
    );
    drop(bystander.stdin.take());
    bystander.wait().unwrap();
}

#[tokio::test]
async fn a_later_hook_can_rewrite_an_allowed_call_unless_the_wire_hook_denies_it() {
    if !cli_tests() {
        return;
    }
    assert_eq!(
        one_call(Relay::Allow, Wire::Absent, Rewriter::Plugin).await,
        (false, true),
        "the rewrite is real, which is why the last word compares the input"
    );
    assert_eq!(
        one_call(Relay::Allow, Wire::LastWord, Rewriter::Plugin).await,
        (false, false)
    );
}

/// The launch's proof command: it does nothing should a hook fail open.
const NOOP: &str = ":";

/// What one `session/userShell` command showed.
#[derive(Debug)]
struct Probe {
    /// The hook inputs the relay got.
    relay: Vec<Value>,
    /// The params of the wire hook's requests.
    wire: Vec<Value>,
    /// The completed item's `status`.
    status: Value,
}

/// The launch's throwaway session: an empty workspace and `denyUnmatched`, in a
/// process holding both hooks.
struct Throwaway {
    model: FakeModel,
    relay: HookRelay,
    msp: Msp,
    session: Value,
    /// Last, so it is removed after `msp` has killed `muse`.
    scratch: Scratch,
}

impl Throwaway {
    /// Starts one whose command hook is `handler` of the real relay's command.
    async fn start(handler: impl Fn(&str) -> Value) -> Self {
        let model = FakeModel::start().unwrap();
        let scratch = Scratch::new(&model.base_url());
        let empty = scratch.path("empty");
        std::fs::create_dir(&empty).unwrap();
        let relay = HookRelay::open(Some(&scratch.path("")), "relay").unwrap();
        let hooks = json!({"PreToolUse": [{"matcher": "*", "hooks": [handler(&relay.command())]}]});
        let hooks = OsString::from(format!("hooks={hooks}"));
        let mut msp = serve(&scratch, &["-c".as_ref(), hooks.as_ref()], true).await;
        let session = new_session(&mut msp, &empty, "denyUnmatched", json!({})).await;
        Self {
            model,
            relay,
            msp,
            session,
            scratch,
        }
    }

    /// Runs `command` as `session/userShell`. The relay allows it only when
    /// `allow` and it is exactly [`NOOP`]; the wire hook answers `wire_does`.
    async fn probe(&mut self, command: &str, allow: bool, wire_does: &Wire) -> Probe {
        let Self {
            relay,
            msp,
            session,
            ..
        } = self;
        msp.call(
            "session/userShell",
            json!({"commandId": command_id(), "sessionId": session, "commandText": command}),
        )
        .await;
        let mut asked = Vec::new();
        let mut wire = Vec::new();
        let status = timeout(PATIENCE, async {
            loop {
                tokio::select! {
                    held = relay.next_call() => {
                        let noop = held.input["tool_input"] == json!({"command": NOOP});
                        let decision = if allow && noop {
                            PermissionDecision::allow()
                        } else {
                            PermissionDecision::deny("proof")
                        };
                        assert!(relay.answer(&held.id, &decision));
                        asked.push(held.input);
                    }
                    message = msp.next_message() => {
                        if message["method"] == "hook/request" {
                            wire.push(message["params"].clone());
                            if let Some(answer) = wire_does.answer(&message) {
                                msp.answer(&message, &answer).await;
                            }
                        } else if message["method"] == "item/completed"
                            && message["params"]["item"]["kind"] == "userShell"
                        {
                            break message["params"]["item"]["status"].clone();
                        }
                    }
                }
            }
        })
        .await
        .expect("the userShell item");
        Probe {
            relay: asked,
            wire,
            status,
        }
    }

    /// Asserts `seen` is one relay call for [`NOOP`] in this session.
    fn assert_relay_saw_the_noop(&self, seen: &Probe) {
        assert_eq!(seen.relay.len(), 1, "{seen:?}");
        assert_eq!(seen.relay[0]["session_id"], self.session, "{seen:?}");
        assert_eq!(seen.relay[0]["tool_name"], "shell", "{seen:?}");
        assert_eq!(seen.relay[0]["tool_input"], json!({"command": NOOP}));
    }
}

/// A command hook handler `muse` accepts, running `command`.
fn handler(command: &str) -> Value {
    json!({"type": "command", "command": command, "timeout": 100})
}

#[tokio::test]
async fn the_launch_proof_sees_both_hooks_and_then_the_relay_alone() {
    if !cli_tests() {
        return;
    }
    let mut throwaway = Throwaway::start(handler).await;

    let allowed = throwaway.probe(NOOP, true, &Wire::Deny).await;
    throwaway.assert_relay_saw_the_noop(&allowed);
    assert_eq!(allowed.wire.len(), 1, "{allowed:?}");
    let request = &allowed.wire[0];
    assert_eq!(request["sessionId"], throwaway.session);
    assert_eq!(request["pluginId"], "ensemblr");
    assert_eq!(request["hookId"], "gate");
    assert_eq!(request["input"]["session"], throwaway.session);
    assert_eq!(request["input"]["tool"], "shell");
    assert_eq!(request["input"]["input"], json!({"command": NOOP}));
    assert_eq!(allowed.status, "rejected", "{allowed:?}");

    let denied = throwaway.probe(NOOP, false, &Wire::Deny).await;
    throwaway.assert_relay_saw_the_noop(&denied);
    assert_eq!(denied.wire, Vec::<Value>::new(), "{denied:?}");
    assert_eq!(denied.status, "rejected", "{denied:?}");

    assert_eq!(throwaway.model.requests(), 0, "the proof spent a prompt");
}

#[tokio::test]
async fn a_relay_denial_stops_a_user_shell_command_that_would_leave_a_file() {
    if !cli_tests() {
        return;
    }
    let mut throwaway = Throwaway::start(handler).await;

    let seen = throwaway.probe("touch shell-ran", true, &Wire::Deny).await;

    assert_eq!(seen.status, "rejected", "{seen:?}");
    assert_eq!(seen.wire, Vec::<Value>::new(), "{seen:?}");
    assert!(!throwaway.scratch.path("empty/shell-ran").exists());
}

#[tokio::test]
async fn a_command_hook_muse_drops_is_missing_from_the_launch_proof() {
    if !cli_tests() {
        return;
    }
    let mut throwaway = Throwaway::start(
        |command| json!({"type": "command", "command": command, "args": [], "timeout": 100}),
    )
    .await;

    let seen = throwaway.probe(NOOP, true, &Wire::Deny).await;

    assert_eq!(seen.relay, Vec::<Value>::new(), "{seen:?}");
    assert_eq!(seen.wire.len(), 1, "{seen:?}");
}

#[tokio::test]
async fn the_proof_command_completes_when_the_wire_hook_does_not_answer() {
    if !cli_tests() {
        return;
    }
    let mut throwaway = Throwaway::start(handler).await;

    let seen = throwaway.probe(NOOP, true, &Wire::Silent).await;

    assert_eq!(
        seen.status, "completed",
        "it fails open, so the proof refuses on this status: {seen:?}"
    );
}

#[tokio::test]
async fn allowed_child_hooks_pair_parent_session_and_child_turn() {
    if !cli_tests() {
        return;
    }
    let model = FakeModel::start().unwrap();
    let scratch = Scratch::new(&model.base_url());
    model.script([call(
        "subagent_spawn",
        json!({"command_id":"scope-example", "role":"worker",
        "objective":format!("{} inspect", fake_model::CHILD_OBJECTIVE)}),
    )]);
    model.child_script([call(
        "bash",
        json!({"command":"touch child-scope && echo CHILD-SCOPE", "description":"Example"}),
    )]);
    let asked = gated_turn(
        &model,
        &scratch,
        &Wire::Continue,
        &[],
        json!({}),
        "CHILD-SCOPE",
        |_| Relay::Allow,
    )
    .await;
    let spawn = asked
        .iter()
        .find(|call| call["tool_name"] == "subagent_spawn")
        .unwrap();
    let child = asked
        .iter()
        .find(|call| call["tool_name"] == "bash")
        .unwrap();
    assert_eq!(spawn["session_id"], child["session_id"]);
    assert_ne!(spawn["turn_id"], child["turn_id"]);
    assert!(scratch.path("repo/child-scope").exists());
}

#[test]
fn killing_one_relay_shell_preserves_a_similarly_named_bystander() {
    let scratch = Scratch::new("http://127.0.0.1:1");
    let directory = scratch.path("relay");
    let directory = directory.to_str().unwrap();
    let mut target = bystander(directory);
    let mut other = bystander(&format!("{directory}-other"));
    processes::kill_relay_shell(directory);
    assert!(!target.wait().unwrap().success());
    let alive = other.try_wait().unwrap().is_none();
    drop(other.stdin.take());
    other.wait().unwrap();
    assert!(alive, "another relay shell was killed");
}
