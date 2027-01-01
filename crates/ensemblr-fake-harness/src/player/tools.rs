//! Tool calls, task lists, permission requests and Subagents.

use ensemblr_harness::{
    Background, BackgroundEnded, BackgroundOutcome, BackgroundStarted, ContentBlock, Delta, Event,
    PermissionDecision, PermissionRequest, PermissionRequestId, QuestionRequest, StreamEvent,
    UserContent, UserMessage,
};
use serde_json::{Map, Value, json};

use super::{Agent, Asking, Call, Gated, Player, Turn, issue, nanos};
use crate::prose;
use crate::script::{
    OnTimeout, PermissionWait, Script, Step, Subagent, SubagentOutcome, Todo, TodoStatus, Tool,
    ToolOutput, Words,
};
use crate::{control, exec};

/// The bytes of a tool's input JSON one delta carries, at most.
const INPUT_CHUNK: usize = 16;
/// How long a tool runs when the script doesn't say, in ms: from, to.
const TOOL_MILLIS: (u64, u64) = (200, 1500);
/// The tool that writes a task list.
const TODO_WRITE: &str = "TodoWrite";
/// What `TodoWrite` answers.
const TODOS_WRITTEN: &str = "Todos have been modified successfully.";
/// The tool that starts a Subagent.
const AGENT: &str = "Agent";
/// What an `Agent` call answers at once.
const AGENT_LAUNCHED: &str = "Async agent launched successfully.";
/// Background work that is a Subagent.
const SUBAGENT_KIND: &str = "local_agent";
/// The tool that asks the user Questions: its permission request is
/// Questions, as Claude Code's driver reads it.
const QUESTIONS: &str = "AskUserQuestion";
/// The tool whose command `FakeConfig::exec_bash` runs.
const BASH: &str = "Bash";

impl Player {
    /// A tool call, and its result unless it asks for permission first.
    pub(super) fn tool(&mut self, tool: &Tool, parent: Option<&str>) {
        let id = issue(&mut self.ids.calls, "call-");
        self.tool_use(&id, &tool.name, &tool.input, parent);
        let runs_for = tool.took.map_or_else(
            || self.rng.between(TOOL_MILLIS.0, TOOL_MILLIS.1) * 1_000_000,
            nanos,
        );
        let call = Call {
            id,
            tool: tool.name.clone(),
            output: tool.result.clone(),
            took: runs_for,
            is_error: tool.is_error,
            parent: parent.map(str::to_owned),
            command: (tool.name == BASH)
                .then(|| tool.input.get("command").and_then(Value::as_str))
                .flatten()
                .map(str::to_owned),
            control: self
                .link
                .as_ref()
                .and_then(|_| control::op(&tool.name))
                .map(|op| {
                    Box::new(control::Request {
                        op,
                        args: tool.input.clone(),
                    })
                }),
        };
        match (self.gating, tool.permission) {
            (true, then) => self.gate(call, &tool.input, then),
            (false, Some(wait)) => self.ask(call, &tool.input, wait),
            (false, None) => self.finish(call, true),
        }
    }

    /// Asks the gate about `call` first, as Claude Code's `PreToolUse` hook
    /// does; the turn waits for the answer, however long it takes.
    fn gate(&mut self, call: Call, input: &Value, then: Option<PermissionWait>) {
        let id = PermissionRequestId::new(issue(&mut self.ids.gates, "gate-"));
        let request = self.request(id.clone(), &call, input);
        self.push(Event::ToolGate(request));
        self.asking = Some(Asking {
            id,
            until: u64::MAX,
            on_timeout: OnTimeout::Deny,
            call,
            gate: Some(Gated::Call {
                input: input.clone(),
                then,
            }),
        });
    }

    /// Asks the gate about `command`, which `skill` runs while it loads, as
    /// Claude Code's `PreSkillShellCommand` hook does; an ungated session
    /// runs it unasked.
    pub(super) fn skill_command(&mut self, skill: &str, command: &str) {
        if !self.gating {
            self.skill_command_answered(Some(command), &PermissionDecision::allow());
            return;
        }
        let id = PermissionRequestId::new(issue(&mut self.ids.gates, "gate-"));
        let input = json!({"command": command});
        let call = Call {
            id: issue(&mut self.ids.calls, "skill-shell-"),
            tool: BASH.to_owned(),
            output: ToolOutput::Text(String::new()),
            took: 0,
            is_error: false,
            parent: None,
            command: Some(command.to_owned()),
            control: None,
        };
        let mut request = self.request(id.clone(), &call, &input);
        request.extra = Map::from_iter([
            ("hook_event_name".to_owned(), json!("PreSkillShellCommand")),
            ("command_name".to_owned(), json!(skill)),
        ]);
        self.push(Event::ToolGate(request));
        self.asking = Some(Asking {
            id,
            until: u64::MAX,
            on_timeout: OnTimeout::Deny,
            call,
            gate: Some(Gated::SkillCommand),
        });
    }

    /// Says in the turn's text what `decision` did with a skill's `command`.
    pub(super) fn skill_command_answered(
        &mut self,
        command: Option<&str>,
        decision: &PermissionDecision,
    ) {
        let command = command.unwrap_or_default();
        let text = match decision {
            PermissionDecision::Allow { .. } => format!("ran {command}"),
            PermissionDecision::Deny { message, .. } => format!("not run: {message}"),
        };
        self.block(&Words::Literal(text), false, None);
    }

    /// The request a call of the main thread or of the Subagent makes.
    fn request(&self, id: PermissionRequestId, call: &Call, input: &Value) -> PermissionRequest {
        let agent_id = call
            .parent
            .as_ref()
            .and(self.agent.as_ref())
            .map(|agent| agent.id.clone());
        PermissionRequest {
            id,
            tool_name: call.tool.clone(),
            input: input.clone(),
            tool_use_id: Some(call.id.clone()),
            display_name: None,
            description: None,
            decision_reason: None,
            blocked_path: None,
            agent_id,
            extra: Map::new(),
        }
    }

    /// The `tool_use` block of call `id`: streamed on the main thread, where
    /// it closes the message, one complete message inside a Subagent.
    fn tool_use(&mut self, id: &str, name: &str, input: &Value, parent: Option<&str>) {
        let json = input.to_string();
        let block = ContentBlock::ToolUse {
            id: id.to_owned(),
            name: name.to_owned(),
            input: input.clone(),
            extra: Map::new(),
        };
        if parent.is_some() {
            for _ in chunks(&json) {
                self.at = self.at.saturating_add(self.interval(1));
            }
            let message = issue(&mut self.ids.messages, "msg-");
            self.assistant(message, block, parent);
            return;
        }
        let index = self.open_block();
        self.partial(StreamEvent::ContentBlockStart {
            index,
            content_block: ContentBlock::ToolUse {
                id: id.to_owned(),
                name: name.to_owned(),
                input: Value::Object(Map::new()),
                extra: Map::new(),
            },
            extra: Map::new(),
        });
        for chunk in chunks(&json) {
            self.at = self.at.saturating_add(self.interval(1));
            self.delta(
                index,
                Delta::InputJson {
                    partial_json: chunk.to_owned(),
                    extra: Map::new(),
                },
            );
        }
        let message = self.message_id();
        self.assistant(message, block, None);
        self.partial(StreamEvent::ContentBlockStop {
            index,
            extra: Map::new(),
        });
        self.close("tool_use");
    }

    /// Asks for permission for `call`, or puts its Questions to the user;
    /// the turn waits for an answer.
    pub(super) fn ask(&mut self, call: Call, input: &Value, wait: PermissionWait) {
        let id = PermissionRequestId::new(issue(&mut self.ids.permissions, "perm-"));
        let questions = (call.tool == QUESTIONS)
            .then(|| QuestionRequest::read(id.clone(), input, Some(call.id.clone())))
            .flatten();
        let event = match questions {
            Some(questions) => Event::Question(questions),
            None => Event::PermissionRequest(self.request(id.clone(), &call, input)),
        };
        self.push(event);
        self.asking = Some(Asking {
            id,
            until: self.at.saturating_add(nanos(wait.wait)),
            on_timeout: wait.on_timeout,
            call,
            gate: None,
        });
    }

    /// The result of `call`: what it returns once it has run, or the
    /// refusal Claude Code writes when it isn't `allowed`.
    pub(super) fn finish(&mut self, call: Call, allowed: bool) {
        // A control call's answer is the server's, as long as it takes.
        if allowed
            && call.control.is_some()
            && let Some(link) = &mut self.link
        {
            link.calling = Some(call);
            return;
        }
        let (text, is_error) = if allowed {
            self.at = self.at.saturating_add(call.took);
            if let (Some(command), true) = (&call.command, self.exec_bash) {
                exec::run(&self.cwd, command, &self.environment)
            } else {
                let text = match call.output {
                    ToolOutput::Text(text) => text,
                    ToolOutput::Lines(count) => prose::lines(&mut self.rng, count),
                };
                (text, call.is_error)
            }
        } else {
            (
                format!("Permission to use {} has been denied.", call.tool),
                true,
            )
        };
        self.answered(call.id, call.parent, text, is_error);
    }

    /// The call `id`'s result is `text`, an error when `is_error`.
    pub(super) fn answered(
        &mut self,
        id: String,
        parent: Option<String>,
        text: String,
        is_error: bool,
    ) {
        let result = Value::String(text.clone());
        self.tool_result(id, text, is_error, parent, result);
    }

    /// The user message that carries a tool's result.
    fn tool_result(
        &mut self,
        call: String,
        text: String,
        is_error: bool,
        parent: Option<String>,
        result: Value,
    ) {
        self.push(Event::User(UserMessage {
            message: UserContent {
                content: vec![ContentBlock::ToolResult {
                    tool_use_id: call,
                    content: Value::String(text),
                    is_error,
                    extra: Map::new(),
                }],
                extra: Map::new(),
            },
            parent_tool_use_id: parent,
            session_id: self.session.clone(),
            tool_use_result: Some(result),
            extra: Map::new(),
        }));
    }

    /// A Subagent: its `Agent` call and launch, then, one at a time, its
    /// steps as complete messages, then its end.
    pub(super) fn subagent(&mut self, turn: Turn, subagent: &Subagent) {
        let (Some(at), Some(agent)) = (turn.inner, self.agent.clone()) else {
            self.launch(turn, subagent);
            return;
        };
        if let Some(step) = subagent.steps.get(at) {
            self.turn = Some(Turn {
                inner: Some(at + 1),
                ..turn
            });
            self.play(step, Some(&agent.call));
            return;
        }
        self.push(Event::Background(Background::Ended(BackgroundEnded {
            id: agent.id,
            run_id: None,
            call: Some(agent.call),
            outcome: outcome(subagent.outcome),
            summary: subagent.summary.clone(),
            exit_code: None,
            duration_ms: None,
            output: None,
            extra: Map::new(),
        })));
        self.agent = None;
        self.turn = Some(Turn {
            step: turn.step + 1,
            inner: None,
            ..turn
        });
    }

    /// Calls `Agent`, which starts `subagent` in the background.
    fn launch(&mut self, turn: Turn, subagent: &Subagent) {
        let call = issue(&mut self.ids.calls, "call-");
        let prompt = subagent.prompt.as_ref().unwrap_or(&subagent.description);
        let input = json!({
            "description": subagent.description,
            "prompt": prompt,
            "subagent_type": "general-purpose",
        });
        self.tool_use(&call, AGENT, &input, None);
        let id = issue(&mut self.ids.agents, "a");
        let launched = json!({
            "isAsync": true,
            "status": "async_launched",
            "agentId": id,
            "description": subagent.description,
        });
        self.tool_result(
            call.clone(),
            AGENT_LAUNCHED.to_owned(),
            false,
            None,
            launched,
        );
        self.push(Event::Background(Background::Started(BackgroundStarted {
            id: id.clone(),
            run_id: None,
            call: Some(call.clone()),
            is_backgrounded: Some(true),
            kind: SUBAGENT_KIND.to_owned(),
            description: subagent.description.clone(),
            extra: Map::new(),
        })));
        self.agent = Some(Agent { call, id });
        self.turn = Some(Turn {
            inner: Some(0),
            ..turn
        });
    }
}

/// `json` in pieces of at most [`INPUT_CHUNK`] bytes, cut between
/// characters.
pub(super) fn chunks(json: &str) -> impl Iterator<Item = &str> {
    let mut rest = json;
    std::iter::from_fn(move || {
        if rest.is_empty() {
            return None;
        }
        let mut end = INPUT_CHUNK.min(rest.len());
        while !rest.is_char_boundary(end) {
            end -= 1;
        }
        let (chunk, later) = rest.split_at(end);
        rest = later;
        Some(chunk)
    })
}

/// The `TodoWrite` call a `tasks` step makes.
pub(super) fn todo_write(todos: &[Todo]) -> Tool {
    let todos: Vec<Value> = todos
        .iter()
        .map(|todo| {
            json!({
                "content": todo.content,
                "status": match todo.status {
                    TodoStatus::Pending => "pending",
                    TodoStatus::InProgress => "in_progress",
                    TodoStatus::Completed => "completed",
                },
                "activeForm": todo.active_form,
            })
        })
        .collect();
    Tool {
        name: TODO_WRITE.to_owned(),
        input: json!({ "todos": todos }),
        result: ToolOutput::Text(TODOS_WRITTEN.to_owned()),
        took: None,
        is_error: false,
        permission: None,
    }
}

const fn outcome(outcome: SubagentOutcome) -> BackgroundOutcome {
    match outcome {
        SubagentOutcome::Completed => BackgroundOutcome::Completed,
        SubagentOutcome::Stopped => BackgroundOutcome::Stopped,
        SubagentOutcome::Failed => BackgroundOutcome::Failed,
    }
}

/// Every tool `script` calls, in the order they first appear.
pub(super) fn tools(script: &Script) -> Vec<String> {
    fn named(step: &Step, tools: &mut Vec<String>) {
        let name = match step {
            Step::Tool(tool) => tool.name.as_str(),
            Step::Tasks(_) => TODO_WRITE,
            Step::Subagent(_) => AGENT,
            _ => return,
        };
        if !tools.iter().any(|tool| tool == name) {
            tools.push(name.to_owned());
        }
        if let Step::Subagent(subagent) = step {
            for inner in &subagent.steps {
                named(inner, tools);
            }
        }
    }
    let mut tools = Vec::new();
    for step in script.turns.iter().flatten() {
        named(step, &mut tools);
    }
    tools
}
