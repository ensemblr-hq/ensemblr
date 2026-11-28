//! A Harness's events as timeline entries, live blocks, states and the
//! summary's usage (phase 5 seeds it; phase 6 refines the kinds and reads
//! all three Harnesses and the fake). Pure: it takes each event by value
//! and moves its strings into what it makes, so a text delta costs no copy
//! but the one into the cut an interrupt would leave.
//!
//! - Streamed blocks (text, thinking, a tool call's input) are live blocks,
//!   numbered across the Session; the complete message that follows is the
//!   entry that ends one. A Subagent's work arrives as complete messages
//!   only, and its entries name the call that launched it.
//! - An `Agent` or `Task` call is a tool call and a `SubagentStarted`; its
//!   background launch says nothing more, and its end is a `SubagentEnded`.
//!   A `TodoWrite` call is a tool call and a `TaskList`.
//! - The state goes `Running` with a turn's `Init`, which also says what the
//!   Harness offers, and `Idle` or `Failed` with its `Result`. Permission
//!   requests, Questions and their withdrawals are the actor's (phase 6, B):
//!   they never come here.
//! - A turn fails with a code (ADR 0115): an answer the Harness wrote in
//!   place of the model's says why (rate limit, billing, sign-in, a dropped
//!   connection, anything else), a refusal stops the model, and a result
//!   that ends in an error says nothing more (Pi's untyped errors). The
//!   failure's entry and state come with the `Result`, a rate limit's reset
//!   from the last rate-limit report. A limit hit after the main thread
//!   called a tool reads as an answer (the 0.2 guide), and a Subagent's stays
//!   in its own entries.
//! - An interrupted turn, or one that failed, seals the text or thinking it
//!   was writing as an entry marked `incomplete`; an interrupted one then
//!   ends with `Failure { Interrupted }` and idles. One whose plan was
//!   submitted (phase 11) ends with `Notice { PlanSubmitted }` instead.

mod usage;

use ensemblr_core::timeline::{
    BackgroundPhase, EntryKind, SessionNotice, SubagentOutcome, TOOL_OUTPUT_MAX, TaskItem,
    TaskStatus, TurnFailure,
};
use ensemblr_harness::{
    AssistantError, AssistantMessage, Background, BackgroundEnded, BackgroundKind,
    BackgroundOutcome, BackgroundTask, ContentBlock, Delta, Event, Init, RateLimit, StreamEvent,
    SystemMessage, TurnResult, UserMessage, starts_subagent,
};
use ensemblr_protocol::{ContextUsage, LiveKind, McpServerInfo, SessionState};
use serde::Deserialize;
use serde_json::Value;

use self::usage::Usage;

/// The tool that writes the agent's task list.
const TODO_WRITE: &str = "TodoWrite";
/// The stop reason of a model that refused.
const REFUSAL: &str = "refusal";
/// The most of one string a stored tool call's input keeps, in bytes.
const TOOL_INPUT_STRING_MAX: usize = 64 * 1024;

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
    /// The turn that ended left the conversation at `point`: where a branch
    /// at the next prompt forks when the Harness names none for it, the
    /// first prompt after a restart.
    Tail { point: String },
    /// How full the context window is now.
    Usage(ContextUsage),
    /// What the Harness says it runs and loaded, at a turn's start. `None`
    /// where it doesn't say.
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
    /// What the text or thinking block being streamed has said so far: the
    /// entry an interrupt or a failure leaves of it.
    cut: String,
    /// The turn was asked to stop.
    interrupted: bool,
    /// The turn's plan was submitted, which stops it (phase 11).
    plan_submitted: bool,
    /// What the turn running came to so far.
    turn: Turn,
    /// What the Harness said about its usage.
    usage: Usage,
}

/// What the block being streamed holds.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Open {
    Text,
    Thinking,
    Tool(String),
}

/// What a turn came to before its result.
#[derive(Debug, Default, Clone, Copy)]
struct Turn {
    /// The main thread called a tool.
    worked: bool,
    /// Why it failed, from the first answer that said.
    failure: Option<TurnFailure>,
    /// It hit a limit after it worked: it ends as an answer.
    answered: bool,
    /// The model refused.
    refused: bool,
}

impl Normalizer {
    /// The turn running was asked to stop: its end is a failure.
    pub(crate) const fn interrupting(&mut self) {
        self.interrupted = true;
    }

    /// The turn running submitted its plan, and the gate stopped it: its
    /// end is a `PlanSubmitted` notice, never a failure.
    pub(crate) const fn plan_submitted(&mut self) {
        self.plan_submitted = true;
    }

    /// Adds what `event` makes to `out`.
    pub(crate) fn normalize(&mut self, event: Event, out: &mut Vec<Change>) {
        match event {
            Event::Init(init) => {
                out.push(Change::State(SessionState::Running));
                out.push(offered(init));
            }
            // A Subagent's own stream: its complete messages follow.
            Event::Partial(partial) if partial.parent_tool_use_id.is_none() => {
                self.partial(partial.event, out);
            }
            Event::Assistant(message) => self.assistant(message, out),
            Event::User(message) => user(message, out),
            Event::Background(Background::Ended(ended)) => {
                out.push(background_end(ended, None, false));
            }
            Event::CommandOutput(output) => {
                out.push(entry(command_output(output.command, output.text), None));
            }
            Event::System(system) => self.system(&system, out),
            Event::RateLimit(report) => self.rate_limit(&report),
            Event::Result(result) => self.result(&result, out),
            _ => {}
        }
    }

    fn partial(&mut self, event: StreamEvent, out: &mut Vec<Change>) {
        match event {
            StreamEvent::MessageStart { .. } => {
                self.base = self.next_block;
                self.open(None);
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
                self.open(Some((block, open)));
                out.push(Change::Begin { block, kind });
            }
            StreamEvent::ContentBlockDelta { index, delta, .. } => {
                let text = match delta {
                    Delta::Text { text, .. } => text,
                    Delta::Thinking { thinking, .. } => thinking,
                    Delta::InputJson { partial_json, .. } => partial_json,
                    _ => return,
                };
                if text.is_empty() {
                    return;
                }
                let block = self.block(index);
                if matches!(&self.current, Some((open, Open::Text | Open::Thinking)) if *open == block)
                {
                    self.cut.push_str(&text);
                }
                out.push(Change::Append { block, text });
            }
            _ => {}
        }
    }

    /// Block `index` of the message being streamed.
    fn block(&self, index: usize) -> u32 {
        self.base
            .saturating_add(u32::try_from(index).unwrap_or(u32::MAX))
    }

    /// `current` is the block being streamed now.
    fn open(&mut self, current: Option<(u32, Open)>) {
        self.current = current;
        self.cut.clear();
    }

    fn assistant(&mut self, message: AssistantMessage, out: &mut Vec<Change>) {
        let parent = message.parent_tool_use_id.as_ref();
        if parent.is_none() {
            if let Some(context) = self.usage.answered(&message) {
                out.push(Change::Usage(context));
            }
            self.turn.refused |= message.message.stop_reason.as_deref() == Some(REFUSAL);
            if let Some(error) = &message.error
                && self.failed(error)
            {
                // The Harness's own words stand in for an answer: the
                // failure's code says it.
                return;
            }
        }
        for block in message.message.content {
            match block {
                ContentBlock::Text { text, .. } => {
                    let completes = self.completes(parent, &Open::Text);
                    let incomplete = self.interrupted && completes.is_some();
                    let kind = EntryKind::Text { text, incomplete };
                    out.push(entry_completing(kind, parent, completes));
                }
                ContentBlock::Thinking { thinking, .. } => {
                    let completes = self.completes(parent, &Open::Thinking);
                    let incomplete = self.interrupted && completes.is_some();
                    let kind = EntryKind::Thinking {
                        text: thinking,
                        incomplete,
                    };
                    out.push(entry_completing(kind, parent, completes));
                }
                ContentBlock::ToolUse {
                    id, name, input, ..
                } => self.tool_use(id, name, input, parent, out),
                _ => {}
            }
        }
    }

    /// A main-thread answer reported `error`. Whether it fails the turn;
    /// a limit hit after the turn worked doesn't, and its words stay.
    fn failed(&mut self, error: &AssistantError) -> bool {
        let failure = match error {
            AssistantError::AuthenticationFailed => TurnFailure::NotSignedIn,
            AssistantError::RateLimit => TurnFailure::RateLimit { resets_at: None },
            AssistantError::BillingError => TurnFailure::Billing,
            AssistantError::Disconnected => TurnFailure::Disconnected,
            _ => TurnFailure::Other,
        };
        let limit = matches!(
            failure,
            TurnFailure::RateLimit { .. } | TurnFailure::Billing
        );
        if limit && self.turn.worked {
            self.turn.answered = true;
            return false;
        }
        self.turn.failure.get_or_insert(failure);
        true
    }

    /// The live block a complete block of the main thread like `open` ends.
    fn completes(&mut self, parent: Option<&String>, open: &Open) -> Option<u32> {
        if parent.is_some() {
            return None;
        }
        let (block, _) = self.current.take_if(|(_, current)| *current == *open)?;
        self.cut.clear();
        Some(block)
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
        self.turn.worked |= parent.is_none();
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
        let mut input = input;
        cut_input(&mut input);
        let kind = EntryKind::ToolCall { call, tool, input };
        out.push(entry_completing(kind, parent, completes));
        if let Some(kind) = also {
            out.push(entry(kind, parent.cloned()));
        }
    }

    /// A compaction ended: a notice, and the reading it left.
    fn system(&mut self, system: &SystemMessage, out: &mut Vec<Change>) {
        let Some(compaction) = system.compaction() else {
            return;
        };
        let notice = SessionNotice::Compacted;
        out.push(entry(
            EntryKind::Notice {
                notice,
                detail: None,
            },
            None,
        ));
        if let Some(context) = self.usage.compacted(compaction) {
            out.push(Change::Usage(context));
        }
    }

    fn rate_limit(&mut self, report: &RateLimit) {
        self.usage.rate_limit(report);
    }

    fn result(&mut self, result: &TurnResult, out: &mut Vec<Change>) {
        if let Some(point) = result.branch_point() {
            out.push(Change::Tail {
                point: point.to_owned(),
            });
        }
        if let Some(context) = self.usage.finished(result) {
            out.push(Change::Usage(context));
        }
        let interrupted = std::mem::take(&mut self.interrupted);
        let submitted = std::mem::take(&mut self.plan_submitted);
        let turn = std::mem::take(&mut self.turn);
        let failure = if submitted {
            None
        } else if interrupted {
            Some(TurnFailure::Interrupted)
        } else {
            self.failure(turn, result)
        };
        let cut = std::mem::take(&mut self.cut);
        match self.current.take() {
            Some((block, open @ (Open::Text | Open::Thinking)))
                if failure.is_some() && !cut.is_empty() =>
            {
                let kind = if open == Open::Text {
                    EntryKind::Text {
                        text: cut,
                        incomplete: true,
                    }
                } else {
                    EntryKind::Thinking {
                        text: cut,
                        incomplete: true,
                    }
                };
                out.push(entry_completing(kind, None, Some(block)));
            }
            _ => {}
        }
        let state = if let Some(failure) = failure {
            out.push(entry(
                EntryKind::Failure {
                    failure,
                    detail: None,
                },
                None,
            ));
            if interrupted {
                SessionState::Idle
            } else {
                SessionState::Failed { failure }
            }
        } else {
            if submitted {
                let notice = SessionNotice::PlanSubmitted;
                out.push(entry(
                    EntryKind::Notice {
                        notice,
                        detail: None,
                    },
                    None,
                ));
            }
            SessionState::Idle
        };
        out.push(Change::State(state));
    }

    /// Why a turn that came to `turn` and ended with `result` failed, if
    /// it did. A rate limit resets when the last report said.
    fn failure(&self, turn: Turn, result: &TurnResult) -> Option<TurnFailure> {
        if let Some(failure) = turn.failure {
            return Some(match failure {
                TurnFailure::RateLimit { .. } => TurnFailure::RateLimit {
                    resets_at: self.usage.resets_at(),
                },
                other => other,
            });
        }
        if turn.answered {
            return None;
        }
        if turn.refused || result.stop_reason.as_deref() == Some(REFUSAL) {
            return Some(TurnFailure::Refusal);
        }
        (result.is_error || result.subtype.is_error()).then_some(TurnFailure::Other)
    }
}

/// What a turn's `Init` says the Harness runs and loaded. An empty list is
/// one the Harness doesn't say, but a Harness that lists its tools lists
/// its MCP servers too, none included.
fn offered(init: Init) -> Change {
    let says_servers = !init.tools.is_empty() || !init.mcp_servers.is_empty();
    let mcp_servers = init
        .mcp_servers
        .into_iter()
        .map(|server| McpServerInfo::named(server.name, server.status));
    Change::Offered {
        model: (!init.model.is_empty()).then_some(init.model),
        mcp_servers: says_servers.then(|| mcp_servers.collect()),
        tools: (!init.tools.is_empty()).then_some(init.tools),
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
    let cut = cut_text(&mut text, TOOL_OUTPUT_MAX);
    (text, cut)
}

/// Cuts every string in a tool call's input past [`TOOL_INPUT_STRING_MAX`]
/// bytes and marks it with `…`, so a `Write` of a big generated file can't
/// make its entry, and the page or view that holds it, too big for a
/// frame. The rest of the input, its paths and short fields, stays whole.
// shortcut: bounds each string, not their sum; bound the total if inputs
// with hundreds of long strings show up.
fn cut_input(input: &mut Value) {
    match input {
        Value::String(text) => {
            if cut_text(text, TOOL_INPUT_STRING_MAX) {
                text.push('…');
            }
        }
        Value::Array(items) => items.iter_mut().for_each(cut_input),
        Value::Object(fields) => fields.values_mut().for_each(cut_input),
        Value::Null | Value::Bool(_) | Value::Number(_) => {}
    }
}

/// Cuts `text` to at most `max` bytes on a character boundary; whether it
/// cut anything.
fn cut_text(text: &mut String, max: usize) -> bool {
    if text.len() <= max {
        return false;
    }
    let end = (0..=max)
        .rev()
        .find(|&end| text.is_char_boundary(end))
        .unwrap_or(0);
    text.truncate(end);
    true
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

/// Maps a Harness's task type to the protocol's background kind.
pub(super) fn background_kind(raw: &str) -> BackgroundKind {
    match raw {
        "local_agent" | "subagent" => BackgroundKind::Subagent,
        "local_bash" | "shell" => BackgroundKind::Shell,
        "local_monitor" | "monitor" | "monitor_mcp" | "monitor_ws" => BackgroundKind::Monitor,
        "local_workflow" | "workflow" => BackgroundKind::Workflow,
        "mcp_task" => BackgroundKind::McpTask,
        other => BackgroundKind::Other(other.to_owned()),
    }
}

/// Creates the lifecycle entry for `ended`, using the known task and Subagent correlation.
pub(super) fn background_end(
    ended: BackgroundEnded,
    row: Option<&ensemblr_protocol::BackgroundTaskView>,
    subagent: bool,
) -> Change {
    let task = row.map(|row| &row.task);
    let kind = task
        .map(|task| task.kind.clone())
        .or_else(|| subagent.then_some(BackgroundKind::Subagent))
        .or_else(|| {
            ended
                .extra
                .get("task_type")
                .and_then(Value::as_str)
                .map(background_kind)
        });
    let call = ended
        .call
        .or_else(|| task.and_then(|task| task.call.clone()));
    let entry_kind = match (kind, call) {
        (Some(BackgroundKind::Subagent), Some(call)) => EntryKind::SubagentEnded {
            call,
            outcome: outcome(&ended.outcome),
            summary: ended.summary,
        },
        (kind, _) => EntryKind::Background {
            id: ended.id,
            description: task
                .and_then(BackgroundTask::title)
                .unwrap_or_default()
                .to_owned(),
            kind: kind.unwrap_or_else(|| BackgroundKind::Other("unknown".to_owned())),
            run: row.map(|row| row.run.clone()),
            phase: BackgroundPhase::Ended {
                outcome: ended.outcome,
                summary: ended.summary,
            },
        },
    };
    entry(entry_kind, None)
}

/// Makes an entry for `command` and its Markdown, with the same byte cap as tool output.
pub(super) fn command_output(command: Option<String>, mut markdown: String) -> EntryKind {
    cut_text(&mut markdown, TOOL_OUTPUT_MAX);
    EntryKind::CommandOutput { command, markdown }
}

/// Maps the Harness's `outcome` to the legacy Subagent timeline values.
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
