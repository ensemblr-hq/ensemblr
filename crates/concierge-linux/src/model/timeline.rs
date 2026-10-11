//! One Task's history as the Task view shows it: its messages, tool calls,
//! Outputs and answered Questions, the answer Claude is still writing, and
//! the permission requests and Questions waiting for the user.
//!
//! The daemon sends history entries and live updates; this folds them into
//! what is on screen and nothing more. Every entry arrives once even across
//! a reconnect, because entries already shown are recognised by their id.
//!
//! What a Subagent writes and the tools it calls stay in the flat list of
//! items, each marked with the card it belongs to: the Subagent's call that
//! Claude made, which a nested Subagent's work counts under too.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

use concierge_client::{
    AnsweredQuestion, Author, Entry, EntryId, EntryKind, NoticeRemedy, PermissionPrompt,
    QuestionPrompt, TaskState, TaskStatus, TurnOutcome, Update,
};
use concierge_core::OutputChange;

/// One row of the Task view.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Item {
    /// A message from the user or from Claude.
    Message {
        /// Who wrote it.
        author: Author,
        /// What it says.
        text: String,
        /// The files the user sent with it, as the daemon copied them into
        /// the Task's Scratch.
        attachments: Vec<PathBuf>,
    },
    /// A tool Claude called, with its result once it has one.
    Tool(ToolCall),
    /// A file the Task created or changed.
    Output {
        /// The file.
        path: PathBuf,
        /// Whether the Task made it or changed one that was there.
        change: OutputChange,
    },
    /// Something that happened to the Task itself, in a sentence.
    Notice {
        /// The sentence.
        text: String,
        /// Where the user can deal with it, such as Settings' Network
        /// section for MCP servers that couldn't reach their hosts.
        remedy: Option<NoticeRemedy>,
    },
    /// What a slash command Claude Code runs itself printed, such as
    /// `/mcp`. Not something Claude said.
    CommandOutput {
        /// The command, without the slash, when Claude Code named it.
        command: Option<String>,
        /// What it printed, usually Markdown.
        text: String,
    },
    /// Questions Claude asked and what the user answered. It takes the
    /// place of the `AskUserQuestion` call that asked them.
    Questions(AnsweredQuestions),
}

/// Questions Claude asked, as the history keeps them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct AnsweredQuestions {
    /// Each Question with its answer, in the order Claude asked them.
    pub(crate) questions: Vec<AnsweredQuestion>,
    /// Whether the user declined to answer them.
    pub(crate) declined: bool,
}

/// A tool call and how it ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ToolCall {
    /// Ties the call to its result.
    pub(crate) call: String,
    /// The tool's name.
    pub(crate) tool: String,
    /// Its input, as JSON.
    pub(crate) input: String,
    /// What it returned, once it finished.
    pub(crate) result: Option<ToolResult>,
}

/// The tool Claude asks the user Questions with.
pub(crate) const ASK_USER_QUESTION: &str = "AskUserQuestion";

/// The tool Claude starts a Subagent with.
pub(crate) const SUBAGENT_TOOL: &str = "Agent";

/// Whether `tool` starts a Subagent: `Agent`, or `Task` as Claude Code
/// called it before.
pub(crate) fn is_subagent_tool(tool: &str) -> bool {
    tool == SUBAGENT_TOOL || tool == "Task"
}

/// The input fields that say best what a tool call does, the most telling
/// first.
const SUMMARY_FIELDS: [&str; 8] = [
    "file_path",
    "path",
    "command",
    "pattern",
    "url",
    "query",
    "description",
    "prompt",
];

/// The longest summary of a tool call, in characters.
const SUMMARY_LENGTH: usize = 160;

impl ToolCall {
    /// One line on what the call does: the file, command or query its input
    /// names, or else the start of the input.
    pub(crate) fn summary(&self) -> String {
        let named = serde_json::from_str::<serde_json::Value>(&self.input)
            .ok()
            .and_then(|input| {
                SUMMARY_FIELDS
                    .iter()
                    .find_map(|field| input.get(field)?.as_str().map(str::to_owned))
                    // `AskUserQuestion` reads best as its first Question.
                    .or_else(|| {
                        input.pointer("/questions/0/question")?.as_str().map(str::to_owned)
                    })
            });
        let summary = named.unwrap_or_else(|| self.input.clone());
        let mut line = summary.lines().next().unwrap_or_default().chars();
        let shown: String = line.by_ref().take(SUMMARY_LENGTH).collect();
        if line.next().is_some() {
            format!("{shown}…")
        } else {
            shown
        }
    }
}

/// What a tool returned.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ToolResult {
    /// Its output.
    pub(crate) output: String,
    /// Whether it failed or the user refused it.
    pub(crate) failed: bool,
}

/// A Task's history as it is on screen.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Timeline {
    items: Vec<Item>,
    /// When each item last changed, in milliseconds since the Unix epoch:
    /// a tool call when its result came. One per item.
    stamps: Vec<u64>,
    shown: HashSet<EntryId>,
    /// How many messages the user sent.
    asked: usize,
    /// How many of them Claude has finished answering, as far as the turns
    /// that ended since the history was read say. A message sent while
    /// Claude works waits behind the turn it is on.
    answered: usize,
    /// The answer Claude is writing, as far as it got.
    partial: Option<String>,
    prompts: Vec<PermissionPrompt>,
    questions: Vec<QuestionPrompt>,
    /// The tool calls that asked Questions now in the history, whose own
    /// rows and results the Questions stand in for.
    asked_by: HashSet<String>,
    /// The Subagent card each item belongs to, by the item of the call that
    /// started it; `None` for Claude's own. One per item.
    owners: Vec<Option<usize>>,
    /// Where each Subagent's call is, by the call, nested ones included.
    subagent_calls: HashMap<String, usize>,
    /// Each card's items, oldest first, by the card's item.
    steps: HashMap<usize, Vec<usize>>,
    /// When each card's call came, by the card's item: its stamp moves on
    /// when its result comes.
    called: HashMap<usize, u64>,
    /// The Subagents running, by their call, in the order they started.
    running: Vec<String>,
}

impl Timeline {
    /// The history up to `state`, oldest first, and the state the updates
    /// that follow start from. After a reconnect, when updates may have been
    /// missed, the Task view builds a new one from a fresh read.
    pub(crate) fn new(history: Vec<Entry>, state: &TaskState) -> Self {
        let mut timeline = Self::default();
        for entry in history {
            timeline.add(entry);
        }
        timeline.partial.clone_from(&state.partial);
        timeline.prompts.clone_from(&state.prompts);
        timeline.questions.clone_from(&state.questions);
        timeline.running.clone_from(&state.subagents);
        // The history doesn't say where turns end: all but the last message
        // are taken as answered while Claude works.
        timeline.answered = timeline
            .asked
            .saturating_sub(usize::from(is_on_a_turn(&state.task.status)));
        timeline
    }

    /// How many of the user's messages Claude has finished answering: the
    /// turns of the rest are still to finish.
    pub(crate) const fn answered(&self) -> usize {
        self.answered
    }

    /// The rows, oldest first.
    pub(crate) fn items(&self) -> &[Item] {
        &self.items
    }

    /// When the item at `index` last changed, in milliseconds since the
    /// Unix epoch, or 0 for none.
    pub(crate) fn stamp(&self, index: usize) -> u64 {
        self.stamps.get(index).copied().unwrap_or_default()
    }

    /// The Subagent card the item at `index` belongs to, by the card's
    /// item; `None` for Claude's own.
    pub(crate) fn owner(&self, index: usize) -> Option<usize> {
        self.owners.get(index).copied().flatten()
    }

    /// The items of the Subagent card at `card`, oldest first, its nested
    /// Subagents' included.
    pub(crate) fn steps(&self, card: usize) -> &[usize] {
        self.steps.get(&card).map_or(&[], Vec::as_slice)
    }

    /// When the Subagent at `card` was called, in milliseconds since the
    /// Unix epoch.
    pub(crate) fn called(&self, card: usize) -> Option<u64> {
        self.called.get(&card).copied().filter(|at| *at > 0)
    }

    /// The Subagents running, by their call, in the order they started.
    pub(crate) fn running(&self) -> &[String] {
        &self.running
    }

    /// The answer Claude is writing, as far as it got.
    pub(crate) fn partial(&self) -> Option<&str> {
        self.partial.as_deref().filter(|text| !text.is_empty())
    }

    /// The permission requests waiting for an answer, oldest first.
    pub(crate) fn prompts(&self) -> &[PermissionPrompt] {
        &self.prompts
    }

    /// The Questions waiting for an answer, oldest first.
    pub(crate) fn questions(&self) -> &[QuestionPrompt] {
        &self.questions
    }

    /// Whether Claude waits for the user: a permission request or
    /// Questions.
    pub(crate) fn waits_for_user(&self) -> bool {
        !self.prompts.is_empty() || !self.questions.is_empty()
    }

    /// Every file the Task created or changed, each once, in the order it
    /// first did.
    pub(crate) fn outputs(&self) -> Vec<&PathBuf> {
        let mut seen = HashSet::new();
        self.items
            .iter()
            .filter_map(|item| match item {
                Item::Output { path, .. } if seen.insert(path) => Some(path),
                _ => None,
            })
            .collect()
    }

    /// Applies one update from the Task's subscription.
    pub(crate) fn apply(&mut self, update: Update) {
        match update {
            Update::Entry { entry } => self.add(entry),
            Update::Text { delta } => self.partial.get_or_insert_default().push_str(&delta),
            Update::PermissionRequested { prompt } => {
                if !self.prompts.iter().any(|p| p.request == prompt.request) {
                    self.prompts.push(prompt);
                }
            }
            Update::PermissionResolved { request, .. } => {
                self.prompts.retain(|prompt| prompt.request != request);
            }
            Update::QuestionAsked { prompt } => {
                if !self.questions.iter().any(|q| q.request == prompt.request) {
                    self.questions.push(prompt);
                }
            }
            Update::QuestionResolved { request, .. } => {
                self.questions.retain(|prompt| prompt.request != request);
            }
            Update::SubagentsChanged { running } => self.running = running,
            Update::Status { status } => {
                if !is_on_a_turn(&status) {
                    self.answered = self.asked;
                }
            }
            Update::TurnFinished { outcome } => {
                self.partial = None;
                self.answered = (self.answered + 1).min(self.asked);
                // A turn's end comes untimed; it takes the time of the item
                // before it.
                let at = self.last_stamp();
                match outcome {
                    TurnOutcome::Completed => {}
                    TurnOutcome::Interrupted => self.notice("Stopped.".to_owned(), at),
                    TurnOutcome::Failed { message } => {
                        self.notice(format!("The turn failed: {message}"), at);
                    }
                }
            }
            // The Task view reads these from the Task itself, and the app
            // closes a deleted Task when the Task list says it's gone;
            // Computer use reaches only an overlay host's subscription.
            Update::TaskChanged { .. }
            | Update::TaskDeleted { .. }
            | Update::OptionsChanged { .. }
            | Update::ContextWindowChanged { .. }
            | Update::ComputerUseConsent { .. }
            | Update::ComputerUseConsentResolved { .. }
            | Update::ComputerUseOverlay { .. } => {}
        }
    }

    fn add(&mut self, entry: Entry) {
        if !self.shown.insert(entry.id) {
            return;
        }
        let at = entry.at;
        let owner = entry.subagent.map(|call| self.card_of(call, at));
        match entry.kind {
            EntryKind::Message {
                author,
                text,
                attachments,
            } => {
                match author {
                    // Claude's finished message replaces what streamed in;
                    // a Subagent's doesn't stream.
                    Author::Claude if owner.is_none() => self.partial = None,
                    Author::Claude => {}
                    Author::User => self.asked += 1,
                }
                self.push_owned(
                    Item::Message {
                        author,
                        text,
                        attachments,
                    },
                    at,
                    owner,
                );
            }
            // Questions already in the history stand in for their call.
            EntryKind::ToolCall { call, .. } | EntryKind::ToolResult { call, .. }
                if self.asked_by.contains(&call) => {}
            EntryKind::ToolCall { call, tool, input } => {
                if is_subagent_tool(&tool) {
                    self.subagent_calls.insert(call.clone(), self.items.len());
                    self.called.insert(self.items.len(), at);
                }
                self.push_owned(
                    Item::Tool(ToolCall {
                        call,
                        tool,
                        input,
                        result: None,
                    }),
                    at,
                    owner,
                );
            }
            EntryKind::ToolResult {
                call,
                output,
                failed,
            } => self.finish_tool(call, ToolResult { output, failed }, at, owner),
            EntryKind::Output { path, change } => self.push(Item::Output { path, change }, at),
            EntryKind::CommandOutput { command, text } => {
                self.push(Item::CommandOutput { command, text }, at);
            }
            EntryKind::Notice { text, remedy } => self.push(Item::Notice { text, remedy }, at),
            EntryKind::Questions {
                call,
                questions,
                declined,
            } => self.add_questions(
                call,
                AnsweredQuestions {
                    questions,
                    declined,
                },
                at,
            ),
            kind => {
                if let Some(text) = notice_text(kind) {
                    self.notice(text, at);
                }
            }
        }
    }

    /// Puts answered Questions where the call that asked them is, or at the
    /// end when it isn't shown, and keeps that call's result out.
    fn add_questions(&mut self, call: Option<String>, questions: AnsweredQuestions, at: u64) {
        let item = Item::Questions(questions);
        let Some(call) = call else {
            self.push(item, at);
            return;
        };
        let asked = self
            .items
            .iter()
            .position(|item| matches!(item, Item::Tool(tool) if tool.call == call));
        self.asked_by.insert(call);
        match asked {
            Some(index) => {
                if let Some(slot) = self.items.get_mut(index) {
                    *slot = item;
                }
                if let Some(stamp) = self.stamps.get_mut(index) {
                    *stamp = at;
                }
            }
            None => self.push(item, at),
        }
    }

    fn finish_tool(&mut self, call: String, result: ToolResult, at: u64, owner: Option<usize>) {
        let pending = self.items.iter().rposition(
            |item| matches!(item, Item::Tool(tool) if tool.call == call && tool.result.is_none()),
        );
        match pending {
            Some(index) => {
                if let Some(Item::Tool(tool)) = self.items.get_mut(index) {
                    tool.result = Some(result);
                }
                if let Some(stamp) = self.stamps.get_mut(index) {
                    *stamp = at;
                }
            }
            // A result whose call is on a page nobody read: show it alone.
            None => self.push_owned(
                Item::Tool(ToolCall {
                    call,
                    tool: String::new(),
                    input: String::new(),
                    result: Some(result),
                }),
                at,
                owner,
            ),
        }
    }

    /// The card an entry of the Subagent `call` belongs to: the card of the
    /// outermost Subagent that started it. A Subagent whose call is on a
    /// page nobody read gets a card of its own here, as of `at`.
    fn card_of(&mut self, call: String, at: u64) -> usize {
        if let Some(&index) = self.subagent_calls.get(&call) {
            return self.owner(index).unwrap_or(index);
        }
        let index = self.items.len();
        self.subagent_calls.insert(call.clone(), index);
        self.called.insert(index, at);
        self.push(
            Item::Tool(ToolCall {
                call,
                tool: SUBAGENT_TOOL.to_owned(),
                input: String::new(),
                result: None,
            }),
            at,
        );
        index
    }

    /// Says `text` in the history, as of `at`.
    fn notice(&mut self, text: String, at: u64) {
        self.push(Item::Notice { text, remedy: None }, at);
    }

    fn push(&mut self, item: Item, at: u64) {
        self.push_owned(item, at, None);
    }

    /// Adds `item` as of `at`, part of the Subagent card at `owner`.
    fn push_owned(&mut self, item: Item, at: u64, owner: Option<usize>) {
        if let Some(card) = owner {
            self.steps.entry(card).or_default().push(self.items.len());
        }
        self.items.push(item);
        self.stamps.push(at);
        self.owners.push(owner);
    }

    /// The time of the last item, or 0 when there is none.
    fn last_stamp(&self) -> u64 {
        self.stamps.last().copied().unwrap_or_default()
    }
}

/// The line the history shows for a change to the Task, such as its model
/// or Access level; `None` for an entry that isn't one, or shows nothing.
fn notice_text(kind: EntryKind) -> Option<String> {
    let text = match kind {
        EntryKind::ApprovalModeChanged { approval_mode } => {
            format!("Approval mode changed to {approval_mode}.")
        }
        EntryKind::ModelChanged { model } => {
            let model = model.as_deref().unwrap_or("Claude Code's default");
            format!("Model changed to {model}.")
        }
        EntryKind::ThinkingLevelChanged { level } => {
            let level = level.map_or_else(
                || "Claude Code's default".to_owned(),
                |level| level.to_string(),
            );
            format!("Thinking level changed to {level}.")
        }
        EntryKind::AccessChanged { access, .. } => format!("Access level changed to {access}."),
        EntryKind::FolderAttached { path } => format!("Attached the Folder {}.", path.display()),
        EntryKind::FolderDetached { path } => format!("Detached the Folder {}.", path.display()),
        EntryKind::Archived => "Archived.".to_owned(),
        EntryKind::Unarchived => "Brought back from the archive.".to_owned(),
        EntryKind::Created
        | EntryKind::Renamed { .. }
        | EntryKind::Message { .. }
        | EntryKind::ToolCall { .. }
        | EntryKind::ToolResult { .. }
        | EntryKind::Output { .. }
        | EntryKind::CommandOutput { .. }
        | EntryKind::Notice { .. }
        | EntryKind::Questions { .. } => return None,
    };
    Some(text)
}

/// Whether a Task with `status` is on a turn: working on it, or waiting for
/// the user to answer a permission request or Questions in it.
pub(crate) const fn is_on_a_turn(status: &TaskStatus) -> bool {
    status.is_busy()
}

#[cfg(test)]
mod tests;
