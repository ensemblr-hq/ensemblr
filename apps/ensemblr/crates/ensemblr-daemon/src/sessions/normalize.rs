//! A Harness's events as timeline entries, live blocks and states (phase
//! 5 seeds it; phase 6 refines the kinds). Pure: it takes each event by
//! value and moves its strings into what it makes, so a text delta costs
//! no copy here.
//!
//! - Streamed blocks (text, thinking, a tool call's input) are live blocks,
//!   numbered across the Session; the complete message that follows is the
//!   entry that ends one. A Subagent's work arrives as complete messages
//!   only, and its entries name the call that launched it.
//! - An `Agent` or `Task` call is a tool call and a `SubagentStarted`; its
//!   background launch says nothing more, and its end is a `SubagentEnded`.
//!   A `TodoWrite` call is a tool call and a `TaskList`.
//! - The state goes `Running` with a turn's `Init`, `AwaitingApproval` with a
//!   permission request, `Idle` with its `Result`. A rate limit fails the
//!   turn and stays after its `Result`; an interrupted turn ends with a
//!   `Failure { Interrupted }`.

use ensemblr_core::permission::AskReason;
use ensemblr_core::timeline::{
    EntryKind, SubagentOutcome, TOOL_OUTPUT_MAX, TaskItem, TaskStatus, TurnFailure,
};
use ensemblr_harness::{
    AssistantError, AssistantMessage, Background, BackgroundOutcome, ContentBlock, Delta, Event,
    StreamEvent, UserMessage, starts_subagent,
};
use ensemblr_protocol::{ContextUsage, LiveKind, McpServerInfo, PlanUsage, SessionState};
use serde::Deserialize;
use serde_json::Value;

/// The tool that writes the agent's task list.
const TODO_WRITE: &str = "TodoWrite";

/// What one event makes. The actor applies each in order (phase 6 adds
/// the last three; the actor takes permission requests, Questions and
/// their withdrawals itself and never passes them here).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Change {
    /// A live block starts.
    Begin { block: u32, kind: LiveKind },
    /// More of a live block.
    Append { block: u32, text: String },
    /// An entry, ending live block `completes`.
    Entry {
        kind: EntryKind,
        parent_call: Option<String>,
        completes: Option<u32>,
    },
    /// The Session's state.
    State(SessionState),
    /// The Harness kept the user message it replayed: the Session resumes
    /// from now on (`SessionResumable`), and a branch at that prompt forks
    /// at `branch_point`.
    Kept { branch_point: Option<String> },
    /// The summary's usage fields: each `Some` is new. `cost_micros` is
    /// what the turn that ended added.
    #[expect(dead_code, reason = "phase 6 step 0: Builder C makes it")]
    Usage {
        context: Option<ContextUsage>,
        cost_micros: Option<u64>,
        plan: Option<PlanUsage>,
    },
    /// What the Harness says it runs and loaded, at a turn's start. `None`
    /// where it doesn't say.
    #[expect(dead_code, reason = "phase 6 step 0: Builder C makes it")]
    Offered {
        model: Option<String>,
        tools: Option<Vec<String>>,
        mcp_servers: Option<Vec<McpServerInfo>>,
    },
}

/// Turns one Session's events into [`Change`]s.
#[derive(Debug, Default)]
pub(crate) struct Normalizer {
    /// The next block number nothing has taken.
    next_block: u32,
    /// The number of block 0 of the message being streamed.
    base: u32,
    /// The block being streamed, which the next complete block may end.
    current: Option<(u32, Open)>,
    /// The turn was asked to stop.
    interrupted: bool,
    /// The turn hit a rate limit.
    rate_limited: bool,
}

/// What the block being streamed holds.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Open {
    Text,
    Thinking,
    Tool(String),
}

impl Normalizer {
    /// The turn running was asked to stop: its end is a failure.
    pub(crate) const fn interrupting(&mut self) {
        self.interrupted = true;
    }

    /// Adds what `event` makes to `out`.
    pub(crate) fn normalize(&mut self, event: Event, out: &mut Vec<Change>) {
        match event {
            Event::Init(_) => {
                self.rate_limited = false;
                out.push(Change::State(SessionState::Running));
            }
            // A Subagent's own stream: its complete messages follow.
            Event::Partial(partial) if partial.parent_tool_use_id.is_none() => {
                self.partial(partial.event, out);
            }
            Event::Assistant(message) => self.assistant(message, out),
            Event::User(message) => user(message, out),
            Event::Background(Background::Ended(ended)) => out.push(entry(
                EntryKind::SubagentEnded {
                    call: ended.call,
                    outcome: outcome(&ended.outcome),
                    summary: ended.summary,
                },
                None,
            )),
            Event::PermissionRequest(request) => {
                out.push(entry(
                    EntryKind::ApprovalRequested {
                        request: request.id.as_str().to_owned(),
                        tool: request.tool_name,
                        input: request.input,
                        reason: AskReason::ApprovalRequired,
                    },
                    None,
                ));
                out.push(Change::State(SessionState::AwaitingApproval));
            }
            Event::PermissionCancelled(request) => {
                out.push(entry(
                    EntryKind::ApprovalWithdrawn {
                        request: request.to_string(),
                    },
                    None,
                ));
                out.push(Change::State(SessionState::Running));
            }
            Event::Result(_) => self.result(out),
            _ => {}
        }
    }

    fn partial(&mut self, event: StreamEvent, out: &mut Vec<Change>) {
        match event {
            StreamEvent::MessageStart { .. } => {
                self.base = self.next_block;
                self.current = None;
            }
            StreamEvent::ContentBlockStart {
                index,
                content_block,
                ..
            } => {
                let (kind, open) = match content_block {
                    ContentBlock::Text { .. } => (LiveKind::Text, Open::Text),
                    ContentBlock::Thinking { .. } => (LiveKind::Thinking, Open::Thinking),
                    ContentBlock::ToolUse { id, name, .. } => (
                        LiveKind::ToolInput {
                            call: id.clone(),
                            tool: name,
                        },
                        Open::Tool(id),
                    ),
                    _ => return,
                };
                let block = self.block(index);
                self.next_block = self.next_block.max(block.saturating_add(1));
                self.current = Some((block, open));
                out.push(Change::Begin { block, kind });
            }
            StreamEvent::ContentBlockDelta { index, delta, .. } => {
                let text = match delta {
                    Delta::Text { text, .. } => text,
                    Delta::Thinking { thinking, .. } => thinking,
                    Delta::InputJson { partial_json, .. } => partial_json,
                    _ => return,
                };
                if !text.is_empty() {
                    out.push(Change::Append {
                        block: self.block(index),
                        text,
                    });
                }
            }
            _ => {}
        }
    }

    /// Block `index` of the message being streamed.
    fn block(&self, index: usize) -> u32 {
        self.base
            .saturating_add(u32::try_from(index).unwrap_or(u32::MAX))
    }

    fn assistant(&mut self, message: AssistantMessage, out: &mut Vec<Change>) {
        if message.error == Some(AssistantError::RateLimit) {
            self.rate_limited = true;
            self.current = None;
            let failure = TurnFailure::RateLimit { resets_at: None };
            out.push(entry(EntryKind::Failure { failure }, None));
            out.push(Change::State(SessionState::Failed { failure }));
            return;
        }
        let parent = message.parent_tool_use_id;
        for block in message.message.content {
            match block {
                ContentBlock::Text { text, .. } => {
                    let completes = self.completes(parent.as_ref(), &Open::Text);
                    out.push(entry_completing(
                        EntryKind::Text {
                            text,
                            incomplete: false,
                        },
                        parent.as_ref(),
                        completes,
                    ));
                }
                ContentBlock::Thinking { thinking, .. } => {
                    let completes = self.completes(parent.as_ref(), &Open::Thinking);
                    let kind = EntryKind::Thinking {
                        text: thinking,
                        incomplete: false,
                    };
                    out.push(entry_completing(kind, parent.as_ref(), completes));
                }
                ContentBlock::ToolUse {
                    id, name, input, ..
                } => self.tool_use(id, name, input, parent.as_ref(), out),
                _ => {}
            }
        }
    }

    /// The live block a complete block of the main thread like `open` ends.
    fn completes(&mut self, parent: Option<&String>, open: &Open) -> Option<u32> {
        if parent.is_some() {
            return None;
        }
        self.current
            .take_if(|(_, current)| *current == *open)
            .map(|(block, _)| block)
    }

    fn tool_use(
        &mut self,
        call: String,
        tool: String,
        input: Value,
        parent: Option<&String>,
        out: &mut Vec<Change>,
    ) {
        let completes = self.completes(parent, &Open::Tool(call.clone()));
        let also = if starts_subagent(&tool) {
            let description = input.get("description").and_then(Value::as_str);
            Some(EntryKind::SubagentStarted {
                call: call.clone(),
                description: description.unwrap_or_default().to_owned(),
            })
        } else if tool == TODO_WRITE {
            tasks(&input).map(|items| EntryKind::TaskList { items })
        } else {
            None
        };
        let kind = EntryKind::ToolCall { call, tool, input };
        out.push(entry_completing(kind, parent, completes));
        if let Some(kind) = also {
            out.push(entry(kind, parent.cloned()));
        }
    }

    fn result(&mut self, out: &mut Vec<Change>) {
        self.current = None;
        if std::mem::take(&mut self.interrupted) {
            let failure = TurnFailure::Interrupted;
            out.push(entry(EntryKind::Failure { failure }, None));
        }
        if !std::mem::take(&mut self.rate_limited) {
            out.push(Change::State(SessionState::Idle));
        }
    }
}

/// A user message's tool results. The prompt's replay is recorded when it
/// is sent, so it says only that the Harness kept it; a Subagent's launch
/// says nothing yet.
fn user(message: UserMessage, out: &mut Vec<Change>) {
    if message.is_replay() {
        if message.was_kept() {
            let branch_point = message.branch_point().map(str::to_owned);
            out.push(Change::Kept { branch_point });
        }
        return;
    }
    if message.launched_in_background() {
        return;
    }
    let parent = message.parent_tool_use_id;
    for block in message.message.content {
        if let ContentBlock::ToolResult {
            tool_use_id,
            content,
            is_error,
            ..
        } = block
        {
            let (output, truncated) = output(content);
            let kind = EntryKind::ToolResult {
                call: tool_use_id,
                output,
                is_error,
                truncated,
            };
            out.push(entry(kind, parent.clone()));
        }
    }
}

/// A tool result's text, cut to [`TOOL_OUTPUT_MAX`] bytes on a character
/// boundary, and whether it was cut.
fn output(content: Value) -> (String, bool) {
    let mut text = match content {
        Value::String(text) => text,
        Value::Null => String::new(),
        Value::Array(blocks) => blocks
            .iter()
            .filter_map(|block| block.get("text").and_then(Value::as_str))
            .collect::<Vec<_>>()
            .join("\n"),
        other => other.to_string(),
    };
    if text.len() <= TOOL_OUTPUT_MAX {
        return (text, false);
    }
    let end = (0..=TOOL_OUTPUT_MAX)
        .rev()
        .find(|&end| text.is_char_boundary(end))
        .unwrap_or(0);
    text.truncate(end);
    (text, true)
}

/// A `TodoWrite` input's tasks, if they read.
fn tasks(input: &Value) -> Option<Vec<TaskItem>> {
    #[derive(Deserialize)]
    struct Todo {
        content: String,
        status: TaskStatus,
        #[serde(rename = "activeForm")]
        active_form: String,
    }
    let todos = Vec::<Todo>::deserialize(input.get("todos")?).ok()?;
    let items = todos.into_iter().map(|todo| TaskItem {
        content: todo.content,
        status: todo.status,
        active_form: todo.active_form,
    });
    Some(items.collect())
}

const fn outcome(outcome: &BackgroundOutcome) -> SubagentOutcome {
    match outcome {
        BackgroundOutcome::Completed => SubagentOutcome::Completed,
        BackgroundOutcome::Stopped => SubagentOutcome::Stopped,
        BackgroundOutcome::Failed | BackgroundOutcome::Other(_) => SubagentOutcome::Failed,
    }
}

fn entry(kind: EntryKind, parent_call: Option<String>) -> Change {
    Change::Entry {
        kind,
        parent_call,
        completes: None,
    }
}

fn entry_completing(kind: EntryKind, parent: Option<&String>, completes: Option<u32>) -> Change {
    Change::Entry {
        kind,
        parent_call: parent.cloned(),
        completes,
    }
}

#[cfg(test)]
mod tests;
