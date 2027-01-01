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
//! - A turn's first classified failure wins. Older Harness events provide
//!   a fallback, and a Subagent's error stays in its own entries. A limit
//!   hit after the main thread called a tool reads as an answer. A reset
//!   comes from a rejected rate-limit window.
//! - An interrupted turn, or one that failed, seals the text or thinking it
//!   was writing as an entry marked `incomplete`; an interrupted one then
//!   ends with `Failure { Interrupted }` and idles. One whose plan was
//!   submitted (phase 11) ends with `Notice { PlanSubmitted }` instead.

mod failure;
mod notices;
mod usage;

use ensemblr_core::failure::DetailSource;
use ensemblr_core::terminal::Redactor;
use ensemblr_core::timeline::{
    BACKGROUND_OUTPUT_MAX, BackgroundPhase, EntryKind, KeptRun, SessionNotice, SubagentOutcome,
    TOOL_OUTPUT_MAX, TaskItem, TaskStatus, TurnFailure,
};
use ensemblr_harness::{
    AssistantMessage, Background, BackgroundEnded, BackgroundKind, BackgroundOutcome,
    BackgroundOutput, BackgroundTask, CompactionPhase, ContentBlock, Delta, Event, Init,
    StreamEvent, SystemMessage, TurnResult, UserMessage, background_kind, plain_text,
    starts_subagent,
};
use ensemblr_protocol::{ContextUsage, LiveKind, McpServerInfo, SessionState};
use serde::Deserialize;
use serde_json::Value;

use self::failure::{Failed, REFUSAL, Turn, detail};
use self::notices::Notices;
pub(super) use self::notices::quiet_below_root;
use self::usage::Usage;

/// The tool that writes the agent's task list.
const TODO_WRITE: &str = "TodoWrite";
/// The most of one string a stored tool call's input keeps, in bytes.
pub(super) const TOOL_INPUT_STRING_MAX: usize = 64 * 1024;
/// The most of a background task's name, and of its command, its entries
/// keep, in bytes: its tool call, where it has one, keeps more.
const KEPT_WORDS_MAX: usize = 4 * 1024;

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
    notices: Notices,
    redactor: Redactor,
}

/// What the block being streamed holds.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Open {
    Text,
    Thinking,
    Tool(String),
}

impl Normalizer {
    /// The normalizer of a Harness run of a Session whose timeline holds a
    /// Connector down notice from an earlier run when `connectors_said`:
    /// that notice stands for this run's Connectors too.
    pub(crate) fn new(connectors_said: bool) -> Self {
        Self {
            notices: Notices::new(connectors_said),
            ..Self::default()
        }
    }

    /// Sets the Workspace `redactor` used before storing Harness details.
    pub(crate) fn set_redactor(&mut self, redactor: Redactor) {
        self.redactor = redactor;
    }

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
            Event::Init(init) => self.init(init, out),
            Event::Partial(partial) if partial.parent_tool_use_id.is_none() => {
                self.partial(partial.event, out);
            }
            Event::Assistant(message) => self.assistant(message, out),
            Event::User(message) => user(message, out),
            Event::Background(Background::Ended(ended)) => {
                let kept = KeptRun::default();
                out.push(background_end(ended, None, false, kept, &self.redactor));
            }
            Event::CommandOutput(output) => {
                out.push(entry(command_output(output.command, output.text), None));
            }
            Event::System(system) => self.system(&system, out),
            Event::Failure(error) => self.turn.classify(&error, &self.redactor),
            Event::Warning(warning) => self.notices.warning(&warning, &self.redactor, out),
            Event::Compaction(CompactionPhase::Failed { text }) => {
                self.notices
                    .compaction_failed(text.as_deref(), &self.redactor, out);
            }
            Event::RateLimit(report) => self.usage.rate_limit(report),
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

    /// Adds timeline and context changes from an assistant `message` to `out`.
    fn assistant(&mut self, message: AssistantMessage, out: &mut Vec<Change>) {
        let parent = message.parent_tool_use_id.as_ref();
        if parent.is_none() {
            if let Some(context) = self.usage.answered(&message) {
                out.push(Change::Usage(context));
            }
            self.turn.refused |= message.message.stop_reason.as_deref() == Some(REFUSAL);
            if let Some(error) = &message.error {
                self.turn
                    .legacy(error, &message.message.content, &self.redactor);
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

    /// Starts a turn from `init`, adding its state, offers and Connector notices to `out`.
    fn init(&mut self, init: Init, out: &mut Vec<Change>) {
        out.push(Change::State(SessionState::Running));
        self.notices
            .connectors(&init.mcp_servers, &self.redactor, out);
        out.push(offered(init, &self.redactor));
    }

    /// Ends the turn from `result`, adding its final entries and state to `out`.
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
        let reset = self.usage.take_reset();
        self.notices.finish_turn();
        let (failure, late_text) = if submitted {
            (None, None)
        } else if interrupted {
            (Some((TurnFailure::Interrupted, None)), None)
        } else {
            turn.finish(result, reset, &self.redactor)
        };
        if let Some(text) = late_text {
            let completes = self.completes(None, &Open::Text);
            let kind = EntryKind::Text {
                text,
                incomplete: false,
            };
            out.push(entry_completing(kind, None, completes));
        }
        self.seal_cut(failure.is_some(), out);
        let change = finished_state(failure, interrupted, submitted, out);
        out.push(change);
    }

    /// Seals the open text or thinking into `out` if the turn has `failed`.
    fn seal_cut(&mut self, failed: bool, out: &mut Vec<Change>) {
        let cut = std::mem::take(&mut self.cut);
        match self.current.take() {
            Some((block, open @ (Open::Text | Open::Thinking))) if failed && !cut.is_empty() => {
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
    }
}

/// Adds a failure or plan notice to `out` and returns the turn's final state.
fn finished_state(
    failed: Option<Failed>,
    interrupted: bool,
    submitted: bool,
    out: &mut Vec<Change>,
) -> Change {
    let state = if let Some((failure, detail)) = failed {
        out.push(entry(EntryKind::Failure { failure, detail }, None));
        if interrupted {
            SessionState::Idle
        } else {
            SessionState::Failed { failure }
        }
    } else {
        if submitted {
            out.push(entry(
                EntryKind::Notice {
                    notice: SessionNotice::PlanSubmitted,
                    detail: None,
                },
                None,
            ));
        }
        SessionState::Idle
    };
    Change::State(state)
}

/// What a turn's `Init` says the Harness runs and loaded. An empty list is
/// one the Harness doesn't say, but a Harness that lists its tools lists
/// its MCP servers too, none included.
/// Connector errors are bounded and masked with the Workspace `redactor`.
fn offered(init: Init, redactor: &Redactor) -> Change {
    let says_servers = !init.tools.is_empty() || !init.mcp_servers.is_empty();
    let mcp_servers = init.mcp_servers.into_iter().map(|server| {
        let error = server.extra.get("error").and_then(Value::as_str);
        McpServerInfo {
            error: detail(redactor, DetailSource::Harness, error, None).map(|detail| detail.text),
            ..McpServerInfo::named(server.name, server.status)
        }
    });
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

/// A tool result's text, an image block read as its note ("[an image,
/// image/png]"), cut to [`TOOL_OUTPUT_MAX`] bytes on a character boundary,
/// and whether it was cut.
fn output(content: Value) -> (String, bool) {
    let mut text = match content {
        Value::String(text) => text,
        Value::Null => String::new(),
        Value::Array(blocks) => blocks
            .iter()
            .filter_map(|block| match block.get("type").and_then(Value::as_str) {
                Some("image") => Some(ensemblr_harness::image_note(
                    block
                        .pointer("/source/media_type")
                        .and_then(Value::as_str)
                        .unwrap_or("image"),
                )),
                _ => block.get("text").and_then(Value::as_str).map(str::to_owned),
            })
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

/// Cuts `text` to at most `max` bytes on a character boundary. Returns
/// whether it cut anything.
pub(super) fn cut_text(text: &mut String, max: usize) -> bool {
    if text.len() <= max {
        return false;
    }
    text.truncate(text.floor_char_boundary(max));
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

/// Creates the lifecycle entry for `ended`, using the known task and Subagent
/// correlation, with what is `kept` of a task that is no Subagent, whose name
/// and report have each secret `redactor` knows masked. A report that only
/// repeats the task's name or its command is dropped.
pub(super) fn background_end(
    ended: BackgroundEnded,
    row: Option<&ensemblr_protocol::BackgroundTaskView>,
    subagent: bool,
    kept: KeptRun,
    redactor: &Redactor,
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
        (kind, _) => {
            let name = task.and_then(BackgroundTask::title).unwrap_or_default();
            let description = kept_words(name, redactor);
            let said = masked(ended.summary.trim(), redactor);
            let repeats = said == description
                || kept
                    .command
                    .as_deref()
                    .is_some_and(|command| command.trim() == said);
            let mut summary = if repeats { String::new() } else { said };
            cut_text(&mut summary, BACKGROUND_OUTPUT_MAX);
            EntryKind::Background {
                id: ended.id,
                description,
                kind: kind.unwrap_or_else(|| BackgroundKind::Other("unknown".to_owned())),
                run: row.map(|row| row.run.clone()),
                phase: BackgroundPhase::Ended {
                    outcome: ended.outcome,
                    summary,
                    kept: Some(Box::new(kept)),
                },
            }
        }
    };
    entry(entry_kind, None)
}

/// What an entry keeps of a finished task's `output`: the last
/// [`BACKGROUND_OUTPUT_MAX`] bytes of its plain text, each secret `redactor`
/// knows masked. `None` when it printed something and none of it was left to
/// keep.
///
/// An output whose Harness cut it without saying how much there was has a
/// total no larger than its text, and so has what is kept of it.
pub(super) fn kept_output(
    output: &BackgroundOutput,
    redactor: &Redactor,
) -> Option<BackgroundOutput> {
    let text = plain_text(&output.text);
    let text = if output.truncated {
        crate::integrations::redact_tail(redactor, &text)
    } else {
        masked(&text, redactor)
    };
    let unsized_cut = output.truncated && output.total_bytes <= output.text.len() as u64;
    let start = text.ceil_char_boundary(text.len().saturating_sub(BACKGROUND_OUTPUT_MAX));
    let text = text.get(start..).unwrap_or_default().to_owned();
    (!text.is_empty() || output.total_bytes == 0).then_some(BackgroundOutput {
        total_bytes: if unsized_cut {
            text.len() as u64
        } else {
            output.total_bytes
        },
        text,
        truncated: output.truncated || start > 0,
    })
}

/// `text` with each secret `redactor` knows masked.
fn masked(text: &str, redactor: &Redactor) -> String {
    crate::integrations::redact_with(redactor, text).0
}

/// A background task's name or command `words` as its entries keep it: the
/// start, marked with `…` when it was cut, with each secret `redactor` knows
/// masked.
pub(super) fn kept_words(words: &str, redactor: &Redactor) -> String {
    let mut kept = masked(words.trim(), redactor);
    if cut_text(&mut kept, KEPT_WORDS_MAX) {
        kept.push('…');
    }
    kept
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
