//! The lines a session writes to `claude`'s stdin, in the shapes the
//! TypeScript Agent SDK 0.3.293 writes them. A test checks each against a
//! line Claude Code 2.1.292 accepted in a live session, except the title
//! and effort requests, whose shapes are read from that version's handlers
//! and which the live smoke test sends.

use ensemblr_base::ThinkingLevel;
use ensemblr_harness::{PermissionDecision, PermissionRequest, TOOL_GATE_TIMEOUT};
use serde_json::{Map, Value, json};

use crate::control::{GATE_CALLBACK, SKILL_HOOK, skill_command};

/// The tools that run a command in a shell. `Monitor` is checked against the
/// `Bash` rules, so whatever the user allows there covers it too.
const SHELL_TOOLS: [&str; 3] = ["Bash", "Monitor", "PowerShell"];

/// What a `hook_callback` the gate answers asked about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Gated {
    /// A tool call, from `PreToolUse`. With `asks`, an allow still asks.
    Call {
        /// Claude Code must put the call to the session even when the user's
        /// rules allow it.
        asks: bool,
    },
    /// A command that runs while a skill loads.
    SkillCommand,
}

impl Gated {
    /// What `request` asked about in a session whose shell the hooks gate,
    /// per `gated_shell`. Returns the kind its answer is written for.
    pub(crate) fn of(request: &PermissionRequest, gated_shell: bool) -> Self {
        if skill_command(request).is_some() {
            Self::SkillCommand
        } else {
            Self::Call {
                asks: gated_shell && SHELL_TOOLS.contains(&request.tool_name.as_str()),
            }
        }
    }
}

/// A control request the session sends.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Request {
    /// Starts the control protocol before anything else. With `gate`, it
    /// registers the `PreToolUse` hook every tool call asks first
    /// ([`crate::control::GATE_CALLBACK`]). Repeating the request can
    /// refresh background membership on current CLI versions.
    Initialize {
        /// `SpawnSettings::gate_tool_calls`.
        gate: bool,
        /// The shell is gated by the hooks (`ShellGate::Hooks`), so the
        /// skill command hook is registered too. Needs `gate`.
        skill_hook: bool,
        /// The CLI honors a client-owned Stop control for each task.
        per_task_stop: bool,
    },
    /// Stops the turn in progress.
    Interrupt,
    /// Switches the model from the next turn on; `None` goes back to the
    /// default.
    SetModel(Option<String>),
    /// Switches the effort from the next request to the model on. There is
    /// no way back to the default: see [`control_request`].
    SetEffort(ThinkingLevel),
    /// Asks for the session's title, made from this description by the
    /// small model Claude Code titles its own sessions with. Claude Code
    /// 2.1.292 takes `description` as a string and `persist` as an optional
    /// boolean, and turns down anything else.
    GenerateTitle(String),
    /// Stops work Claude Code runs beside the conversation, such as a
    /// Subagent, by the id it started under.
    StopBackground(String),
    /// Moves the foreground command of this tool call to the background.
    MoveToBackground(String),
    /// Reads the output tail for one background shell or Monitor.
    BackgroundOutput(String),
    /// Asks which MCP servers the session loaded, how each is reached,
    /// whether it connected and which tools it offers.
    McpStatus,
    /// Asks for the session's settings, among them the model and effort
    /// its next request goes out with.
    GetSettings,
}

/// What the session remembers about a permission request until the user
/// answers it.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct AskedPermission {
    /// The arguments Claude asked to call the tool with.
    pub(crate) input: Value,
    /// The id of the tool call, echoed in the answer.
    pub(crate) tool_use_id: Option<String>,
}

/// A user message with `text` as its only content.
pub(crate) fn user_message(text: &str) -> String {
    json!({
        "type": "user",
        "session_id": "",
        "message": {"role": "user", "content": [{"type": "text", "text": text}]},
        "parent_tool_use_id": null,
    })
    .to_string()
}

/// Encodes the session's control `request` with its correlation id
/// `request_id` for stdin, and returns the line.
///
/// The SDK's `PreToolUse` hook omits the matcher so it applies to every tool.
/// Claude Code 2.1.310 accepts a string or an absent matcher. Its timeout
/// is in seconds and exceeds the daemon's tool-gate hold. The gate sets
/// `onFailure: "block"` so an unusable reply refuses the call (ADR 0169).
/// Older CLIs ignore that field. `PreSkillShellCommand` is registered the
/// same way (ADR 0309).
///
/// Claude Code 2.1.292 accepts an optional, nullable model. Omitting it
/// restores the default, as the SDK's `setModel(undefined)` does.
/// That version has no separate effort request. Remote Control uses
/// `apply_flag_settings` and `effortLevel`, so this uses the same fields.
/// The CLI silently ignores unknown levels and treats null as medium.
/// Title generation uses `persist` to keep the title in the transcript
/// and join any generation already in progress for the first message.
///
/// Claude Code 2.1.296 answers the SDK's `stopTask` with an empty success
/// before reporting `stopped`. Its `mcpServerStatus` answers with
/// `{"mcpServers": [...]}` (see `crate::mcp_status`). In 2.1.304,
/// `getSettings` returns merged settings and the `applied` model and
/// effort for the next request (see `crate::tracker`).
///
/// Claude Code 2.1.358 answers `background_tasks` for one `tool_use_id` with
/// `{"backgrounded": bool}`: whether it found that call in the foreground.
/// Without the id it moves every foreground task, as Ctrl+B does.
pub(crate) fn control_request(request_id: &str, request: Request) -> String {
    let body = match request {
        Request::Initialize {
            gate,
            skill_hook,
            per_task_stop,
        } => {
            let mut body = Map::from_iter([("subtype".to_owned(), json!("initialize"))]);
            if gate {
                body.insert("hooks".to_owned(), gate_hooks(skill_hook));
            }
            if per_task_stop {
                body.insert("perTaskStopAffordance".to_owned(), json!(true));
            }
            Value::Object(body)
        }
        Request::Interrupt => json!({"subtype": "interrupt"}),
        Request::SetModel(Some(model)) => json!({"subtype": "set_model", "model": model}),
        Request::SetModel(None) => json!({"subtype": "set_model"}),
        Request::SetEffort(level) => json!({
            "subtype": "apply_flag_settings",
            "settings": {"effortLevel": level.word()},
        }),
        Request::GenerateTitle(description) => json!({
            "subtype": "generate_session_title",
            "description": description,
            "persist": true,
        }),
        Request::BackgroundOutput(id) => json!({"subtype": "get_task_output", "task_id": id}),
        Request::StopBackground(id) => json!({"subtype": "stop_task", "task_id": id}),
        Request::MoveToBackground(call) => {
            json!({"subtype": "background_tasks", "tool_use_id": call})
        }
        Request::McpStatus => json!({"subtype": "mcp_status"}),
        Request::GetSettings => json!({"subtype": "get_settings"}),
    };
    json!({"type": "control_request", "request_id": request_id, "request": body}).to_string()
}

/// The `hooks` the handshake registers: the gate on `PreToolUse`, and with
/// `skill_hook` on `PreSkillShellCommand` too.
fn gate_hooks(skill_hook: bool) -> Value {
    let gate = json!([{
        "hookCallbackIds": [GATE_CALLBACK],
        "timeout": TOOL_GATE_TIMEOUT.as_secs(),
        "onFailure": "block",
    }]);
    let skills = skill_hook.then(|| (SKILL_HOOK.to_owned(), gate.clone()));
    Value::Object(
        [("PreToolUse".to_owned(), gate)]
            .into_iter()
            .chain(skills)
            .collect(),
    )
}

/// The answer to a permission request.
///
/// An allow always carries `updatedInput`: the input Claude asked for unless
/// the user changed it. Older CLIs reject an allow without it.
pub(crate) fn permission_answer(
    request_id: &str,
    decision: PermissionDecision,
    asked: &AskedPermission,
) -> String {
    let mut answer = Map::new();
    match decision {
        PermissionDecision::Allow { updated_input } => {
            answer.insert("behavior".to_owned(), "allow".into());
            let input = updated_input.unwrap_or_else(|| asked.input.clone());
            answer.insert("updatedInput".to_owned(), input);
        }
        PermissionDecision::Deny { message, interrupt } => {
            answer.insert("behavior".to_owned(), "deny".into());
            answer.insert("message".to_owned(), message.into());
            if interrupt {
                answer.insert("interrupt".to_owned(), true.into());
            }
        }
    }
    if let Some(tool_use_id) = &asked.tool_use_id {
        answer.insert("toolUseID".to_owned(), tool_use_id.as_str().into());
    }
    json!({
        "type": "control_response",
        "response": {"subtype": "success", "request_id": request_id, "response": answer},
    })
    .to_string()
}

/// The gate's answer to the `hook_callback` `request_id` that asked about
/// `gated`. An allow is `{}`, which leaves the call to Claude Code's own
/// permission flow (its ask rules may still send a `can_use_tool`) and lets a
/// skill's command run; an allow of a call that must ask answers `ask`, which
/// sends the `can_use_tool` past the user's allow rules, a skill's
/// `allowed-tools` and the built-in read-only commands (ADR 0309). A deny
/// refuses with its message as the decision's reason, and with `interrupt`
/// stops the turn (`continue: false`). Returns the line for stdin.
pub(crate) fn gate_answer(request_id: &str, decision: PermissionDecision, gated: Gated) -> String {
    let output = match decision {
        PermissionDecision::Allow { .. } if gated == (Gated::Call { asks: true }) => json!({
            "hookSpecificOutput": {
                "hookEventName": "PreToolUse",
                "permissionDecision": "ask",
            },
        }),
        PermissionDecision::Allow { .. } => json!({}),
        PermissionDecision::Deny { message, interrupt } => json!({
            "continue": !interrupt,
            "hookSpecificOutput": {
                "hookEventName": match gated {
                    Gated::Call { .. } => "PreToolUse",
                    Gated::SkillCommand => SKILL_HOOK,
                },
                "permissionDecision": "deny",
                "permissionDecisionReason": message,
            },
        }),
    };
    json!({
        "type": "control_response",
        "response": {"subtype": "success", "request_id": request_id, "response": output},
    })
    .to_string()
}

/// Turns down a control request from Claude Code.
pub(crate) fn error_answer(request_id: &str, error: &str) -> String {
    json!({
        "type": "control_response",
        "response": {"subtype": "error", "request_id": request_id, "error": error},
    })
    .to_string()
}

#[cfg(test)]
mod tests {
    use ensemblr_base::ThinkingLevel;
    use ensemblr_harness::PermissionDecision;
    use serde_json::Value;

    use super::{
        AskedPermission, Gated, Request, control_request, gate_answer, permission_answer,
        user_message,
    };

    /// Everything a live session with Claude Code 2.1.292 was sent: the
    /// handshake, four prompts, an approved and a refused tool call, two
    /// mode switches and two interrupts.
    const RECORDED: &str = include_str!("../tests/fixtures/session.input.jsonl");

    /// Rebuilds the line `recorded` from its own fields with this module.
    /// Returns it, `None` for a permission mode switch, which the driver no
    /// longer sends.
    fn rebuild(recorded: &Value) -> Option<String> {
        Some(match recorded["type"].as_str().unwrap() {
            "user" => user_message(recorded["message"]["content"][0]["text"].as_str().unwrap()),
            "control_request" => {
                let request = &recorded["request"];
                let request = match request["subtype"].as_str().unwrap() {
                    "initialize" => Request::Initialize {
                        gate: false,
                        skill_hook: false,
                        per_task_stop: false,
                    },
                    "interrupt" => Request::Interrupt,
                    "set_permission_mode" => return None,
                    other => panic!("unexpected request {other}"),
                };
                control_request(recorded["request_id"].as_str().unwrap(), request)
            }
            "control_response" => {
                let response = &recorded["response"];
                let answer = &response["response"];
                let asked = AskedPermission {
                    input: answer["updatedInput"].clone(),
                    tool_use_id: answer["toolUseID"].as_str().map(str::to_owned),
                };
                let decision = match answer["behavior"].as_str().unwrap() {
                    "allow" => PermissionDecision::allow(),
                    _ => PermissionDecision::deny(answer["message"].as_str().unwrap()),
                };
                permission_answer(response["request_id"].as_str().unwrap(), decision, &asked)
            }
            other => panic!("unexpected line type {other}"),
        })
    }

    #[test]
    fn every_line_matches_what_a_live_session_accepted() {
        let mut lines = 0;
        for line in RECORDED.lines() {
            let recorded: Value = serde_json::from_str(line).unwrap();
            let Some(rebuilt) = rebuild(&recorded) else {
                continue;
            };
            let ours: Value = serde_json::from_str(&rebuilt).unwrap();
            assert_eq!(ours, recorded, "{line}");
            lines += 1;
        }
        assert_eq!(lines, 9);
    }

    #[test]
    fn a_move_names_the_call_it_is_for() {
        let request: Value = serde_json::from_str(&control_request(
            "concierge-7",
            Request::MoveToBackground("toolu_1".to_owned()),
        ))
        .unwrap();

        assert_eq!(
            request["request"],
            serde_json::json!({"subtype": "background_tasks", "tool_use_id": "toolu_1"})
        );
    }

    #[test]
    fn stopping_background_work_names_it_by_its_id() {
        let request: Value = serde_json::from_str(&control_request(
            "concierge-7",
            Request::StopBackground("a5eaf6e7bd04c3215".to_owned()),
        ))
        .unwrap();

        assert_eq!(
            request,
            serde_json::json!({
                "type": "control_request",
                "request_id": "concierge-7",
                "request": {"subtype": "stop_task", "task_id": "a5eaf6e7bd04c3215"},
            })
        );
    }

    #[test]
    fn an_effort_switch_sets_the_effort_level_flag() {
        let request: Value = serde_json::from_str(&control_request(
            "concierge-6",
            Request::SetEffort(ThinkingLevel::Xhigh),
        ))
        .unwrap();

        assert_eq!(
            request,
            serde_json::json!({
                "type": "control_request",
                "request_id": "concierge-6",
                "request": {
                    "subtype": "apply_flag_settings",
                    "settings": {"effortLevel": "xhigh"},
                },
            })
        );
    }

    #[test]
    fn an_allow_with_changed_input_sends_the_change() {
        let asked = AskedPermission {
            input: serde_json::json!({"file_path": "/a"}),
            tool_use_id: None,
        };
        let decision = PermissionDecision::Allow {
            updated_input: Some(serde_json::json!({"file_path": "/b"})),
        };
        let answer: Value =
            serde_json::from_str(&permission_answer("r", decision, &asked)).unwrap();

        assert_eq!(
            answer["response"]["response"]["updatedInput"]["file_path"],
            "/b"
        );
        assert!(answer["response"]["response"].get("toolUseID").is_none());
    }

    #[test]
    fn a_deny_that_interrupts_says_so() {
        let asked = AskedPermission {
            input: Value::Null,
            tool_use_id: Some("toolu_1".to_owned()),
        };
        let decision = PermissionDecision::Deny {
            message: "no".to_owned(),
            interrupt: true,
        };
        let answer: Value =
            serde_json::from_str(&permission_answer("r", decision, &asked)).unwrap();

        assert_eq!(answer["response"]["response"]["interrupt"], true);
        assert_eq!(answer["response"]["response"]["toolUseID"], "toolu_1");
    }

    /// Only a tool-gated initialize includes the hook registration.
    #[test]
    fn a_gated_handshake_registers_the_hook_and_an_ungated_one_is_unchanged() {
        let plain: Value = serde_json::from_str(&control_request(
            "concierge-1",
            Request::Initialize {
                gate: false,
                skill_hook: false,
                per_task_stop: false,
            },
        ))
        .unwrap();
        let gated: Value = serde_json::from_str(&control_request(
            "concierge-1",
            Request::Initialize {
                gate: true,
                skill_hook: false,
                per_task_stop: false,
            },
        ))
        .unwrap();

        assert_eq!(
            plain["request"],
            serde_json::json!({"subtype": "initialize"})
        );
        assert_eq!(
            gated["request"],
            serde_json::json!({
                "subtype": "initialize",
                "hooks": {"PreToolUse": [{
                    "hookCallbackIds": ["ensemblr-gate"],
                    "timeout": 86_400,
                    "onFailure": "block",
                }]},
            })
        );
    }

    /// A supported initialize advertises per-task Stop with or without the tool gate.
    #[test]
    fn initialize_advertises_per_task_stop_only_when_supported() {
        for gate in [false, true] {
            for per_task_stop in [false, true] {
                let frame: Value = serde_json::from_str(&control_request(
                    "init",
                    Request::Initialize {
                        gate,
                        skill_hook: false,
                        per_task_stop,
                    },
                ))
                .unwrap();
                assert_eq!(
                    frame["request"].get("perTaskStopAffordance"),
                    per_task_stop.then_some(&Value::Bool(true))
                );
                assert_eq!(frame["request"].get("hooks").is_some(), gate);
            }
        }
    }

    /// The read control names the requested background task on the wire.
    #[test]
    fn a_background_output_request_targets_one_task() {
        let frame: Value = serde_json::from_str(&control_request(
            "read",
            Request::BackgroundOutput("b123".into()),
        ))
        .unwrap();
        assert_eq!(
            frame["request"],
            serde_json::json!({"subtype":"get_task_output","task_id":"b123"})
        );
        assert_eq!(frame["request_id"], "read");
    }

    #[test]
    fn the_gate_passes_with_an_empty_answer_and_refuses_with_its_reason() {
        let call = Gated::Call { asks: false };
        let passed: Value =
            serde_json::from_str(&gate_answer("h-1", PermissionDecision::allow(), call)).unwrap();
        let refused: Value = serde_json::from_str(&gate_answer(
            "h-2",
            PermissionDecision::deny("Plan Mode is on."),
            call,
        ))
        .unwrap();

        assert_eq!(
            passed,
            serde_json::json!({
                "type": "control_response",
                "response": {"subtype": "success", "request_id": "h-1", "response": {}},
            })
        );
        assert_eq!(
            refused["response"]["response"],
            serde_json::json!({
                "continue": true,
                "hookSpecificOutput": {
                    "hookEventName": "PreToolUse",
                    "permissionDecision": "deny",
                    "permissionDecisionReason": "Plan Mode is on.",
                },
            })
        );
    }

    /// The hooks a handshake with `skill_hook` registers, by event.
    fn registered(skill_hook: bool) -> Value {
        let request = Request::Initialize {
            gate: true,
            skill_hook,
            per_task_stop: false,
        };
        let frame: Value = serde_json::from_str(&control_request("init", request)).unwrap();
        frame["request"]["hooks"].clone()
    }

    #[test]
    fn a_gated_shell_registers_the_skill_hook_only_when_supported() {
        let hooked = registered(true);

        assert_eq!(registered(false).get("PreSkillShellCommand"), None);
        assert_eq!(hooked["PreSkillShellCommand"], hooked["PreToolUse"]);
        assert_eq!(hooked["PreSkillShellCommand"][0]["onFailure"], "block");
    }

    /// The hook's answer to an allow of what `gated` asked about.
    fn allowed(gated: Gated) -> Value {
        let line = gate_answer("h", PermissionDecision::allow(), gated);
        let answer: Value = serde_json::from_str(&line).unwrap();
        answer["response"]["response"].clone()
    }

    #[test]
    fn an_allowed_call_asks_only_when_it_has_to() {
        assert_eq!(
            allowed(Gated::Call { asks: true }),
            serde_json::json!({"hookSpecificOutput": {
                "hookEventName": "PreToolUse",
                "permissionDecision": "ask",
            }})
        );
        assert_eq!(allowed(Gated::Call { asks: false }), serde_json::json!({}));
        assert_eq!(allowed(Gated::SkillCommand), serde_json::json!({}));
    }

    #[test]
    fn a_refused_skill_command_names_its_own_event() {
        let deny = PermissionDecision::deny("Read only is on.");
        let line = gate_answer("h", deny, Gated::SkillCommand);
        let answer: Value = serde_json::from_str(&line).unwrap();
        let output = &answer["response"]["response"]["hookSpecificOutput"];

        assert_eq!(output["hookEventName"], "PreSkillShellCommand");
        assert_eq!(output["permissionDecision"], "deny");
    }

    /// A gate's question about `tool` from the hook `event`.
    fn question(tool: &str, event: &str) -> ensemblr_harness::PermissionRequest {
        ensemblr_harness::PermissionRequest {
            id: ensemblr_harness::PermissionRequestId::new("h".to_owned()),
            tool_name: tool.to_owned(),
            input: Value::Null,
            tool_use_id: None,
            display_name: None,
            description: None,
            decision_reason: None,
            blocked_path: None,
            agent_id: None,
            extra: serde_json::Map::from_iter([("hook_event_name".to_owned(), event.into())]),
        }
    }

    #[test]
    fn only_a_gated_shells_shell_calls_must_ask() {
        let bash = question("Bash", "PreToolUse");
        for tool in ["Monitor", "PowerShell"] {
            let shell = question(tool, "PreToolUse");
            assert_eq!(Gated::of(&shell, true), Gated::Call { asks: true });
        }
        let read = question("Read", "PreToolUse");
        let skill = question("Bash", "PreSkillShellCommand");

        assert_eq!(Gated::of(&bash, true), Gated::Call { asks: true });
        assert_eq!(Gated::of(&bash, false), Gated::Call { asks: false });
        assert_eq!(Gated::of(&read, true), Gated::Call { asks: false });
        assert_eq!(Gated::of(&skill, true), Gated::SkillCommand);
    }
}
