//! One Task's history as the Task view shows it: its messages, tool calls,
//! Outputs and answered Questions, the answer Claude is still writing, and
//! the permission requests and Questions waiting for the user.
//!
//! The daemon sends history entries and live updates; this folds them into
//! what is on screen and nothing more. Every entry arrives once even across
//! a reconnect, because entries already shown are recognised by their id.
//!
//! The user's own messages show the moment they're sent, pending at the end
//! of the history until the daemon's copy arrives and takes their place, or
//! until it refuses them (ADR 0052).
//!
//! What a Subagent writes and the tools it calls stay in the flat list of
//! items, each marked with the card it belongs to: the Subagent's call that
//! Claude made, which a nested Subagent's work counts under too.

mod calls;
mod ends;
mod files;
mod pending;

use std::collections::{HashMap, HashSet};
use std::mem;
use std::path::PathBuf;

use concierge_client::{
    AnsweredQuestion, Author, Entry, EntryId, EntryKind, HeldMessage, NoticeRemedy,
    PermissionPrompt, QuestionPrompt, TaskState, TaskStatus, TurnOutcome, Update,
    turn_failed_notice,
};
use concierge_core::{Harness, OutputChange};
use ensemblr_ui::labels;

use crate::model::grants::grants_changed_notice;
use crate::model::harness::default_name;
use crate::model::names;
use crate::model::permission::PermissionLine;
use crate::words::{tr, tr_with};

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
        /// The files the user's message mentions with "@", as the daemon
        /// found them when it was sent.
        mentions: Vec<PathBuf>,
        /// The email address of the other Account that sent it, in a Task
        /// shared with other Accounts; `None` for this Account's own and
        /// for Claude's.
        sender: Option<String>,
    },
    /// A tool Claude called, with its result once it has one.
    Tool(ToolCall),
    /// A file the Task created or changed: an Output, or a Work file.
    Output {
        /// The file.
        path: PathBuf,
        /// Whether the Task made it or changed one that was there.
        change: OutputChange,
        /// Whether it is a Work file, in a hidden folder or one a package
        /// manager fills, which the Outputs panel and the turns' cards
        /// leave out.
        work_file: bool,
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
    /// A permission prompt that ended: why it asked and how it was answered.
    Permission(PermissionLine),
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
    /// Whether it failed or was refused.
    pub(crate) failed: bool,
    /// Whether it never ran: the user refused it, or a rule such as one of
    /// the Access level's did. That is no failure of Claude's.
    pub(crate) refused: bool,
}

impl ToolResult {
    /// Whether the tool ran and failed.
    pub(crate) const fn is_failure(&self) -> bool {
        self.failed && !self.refused
    }
}

/// How a turn ended, when it didn't end the usual way.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum TurnEnd {
    /// The user stopped it.
    Interrupted,
    /// It ended in an error.
    Failed {
        /// What went wrong, as the daemon said it.
        reason: String,
        /// The notice that says so in the history, while the history has
        /// it.
        notice: Option<usize>,
    },
}

/// A message the user sent that the history doesn't have yet: on its way to
/// the daemon, or refused by it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PendingMessage {
    /// Tells it apart from the others pending, for as long as the Task view
    /// lives.
    pub(crate) id: u64,
    /// What it says, trimmed as the daemon keeps it.
    pub(crate) text: String,
    /// The files sent with it, where the user picked them.
    pub(crate) attachments: Vec<PathBuf>,
    /// When it first went out, in milliseconds since the Unix epoch. The
    /// daemon writes its copy no earlier, whichever time it took it.
    posted: u64,
    /// Why the daemon didn't take it, once it didn't.
    pub(crate) failed: Option<String>,
    /// Whether that was because the Task has Folders this Machine hasn't
    /// mapped (ADR 0076): it can go without them.
    pub(crate) unmapped: bool,
}

impl PendingMessage {
    /// Whether it is on its way: sent, and neither taken nor refused yet.
    pub(crate) const fn is_on_its_way(&self) -> bool {
        self.failed.is_none()
    }

    /// Whether `text` with `attachments` files, written at `at`, is the
    /// daemon's copy of it. The copy's files are in the Task's Scratch, so
    /// only their number can be compared.
    fn is_copied_as(&self, text: &str, attachments: usize, at: u64) -> bool {
        at >= self.posted && self.text == text && self.attachments.len() == attachments
    }
}

/// A Task's history as it is on screen.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Timeline {
    /// The Harness the Task runs on, which names its default model in the
    /// notices. Claude Code until a read of the Task says otherwise.
    harness: Harness,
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
    /// How the turns that didn't end the usual way ended, by the turn's
    /// first item. The history doesn't keep it, so only turns that ended
    /// since it was read are here.
    ends: HashMap<usize, TurnEnd>,
    /// The user's messages the history doesn't have yet: the one on its way
    /// first, where its copy will be, then the refused ones in the order
    /// they were sent.
    pending: Vec<PendingMessage>,
    /// The id the next pending message gets.
    next_pending: u64,
    /// The messages written here that wait for another Machine's turn in
    /// the Task to end, oldest first (ADR 0077).
    held: Vec<HeldMessage>,
    /// The Machine that runs a turn in the Task, while it is not this one,
    /// and the email address of the Account whose turn it is when that
    /// isn't this Machine's Account.
    elsewhere: Option<(String, Option<String>)>,
    /// Moves on with every change but Claude's answer growing as it streams
    /// in, which changes no row but its own. Every method that changes the
    /// timeline moves it on.
    revision: u64,
}

impl Timeline {
    /// The history up to `state`, oldest first, and the state the updates
    /// that follow start from.
    #[cfg(test)]
    pub(crate) fn new(history: Vec<Entry>, state: &TaskState) -> Self {
        let mut timeline = Self::default();
        timeline.reread(history, state);
        timeline
    }

    /// Starts again from a fresh read of the history, as after a reconnect,
    /// when updates may have been missed. The user's pending messages stay
    /// at its end, but for those it now has a copy of.
    pub(crate) fn reread(&mut self, history: Vec<Entry>, state: &TaskState) {
        let mut timeline = Self {
            pending: mem::take(&mut self.pending),
            next_pending: self.next_pending,
            revision: self.revision + 1,
            harness: state.task.harness,
            ..Self::default()
        };
        for entry in history {
            timeline.add(entry);
        }
        timeline.partial.clone_from(&state.partial);
        timeline.held.clone_from(&state.held);
        timeline.elsewhere = elsewhere_of(&state.task.status);
        timeline.prompts.clone_from(&state.prompts);
        timeline.questions.clone_from(&state.questions);
        timeline.running.clone_from(&state.subagents);
        // The history doesn't say where turns end: all but the last message
        // are taken as answered while Claude works.
        timeline.answered = timeline
            .asked
            .saturating_sub(usize::from(is_on_a_turn(&state.task.status)));
        // A Task that is Failed doesn't say its last turn failed: the daemon
        // also fails one whose `claude` ended between turns.
        *self = timeline;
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

    /// Where the timeline is in its changes: it moves on with every change
    /// but Claude's answer growing as it streams in.
    pub(crate) const fn revision(&self) -> u64 {
        self.revision
    }

    /// Whether the user wrote to the Task after the item at `index`: a
    /// message in the history, or one on its way.
    pub(crate) fn user_wrote_after(&self, index: usize) -> bool {
        !self.pending.is_empty()
            || self.items.iter().skip(index + 1).any(|item| {
                matches!(
                    item,
                    Item::Message {
                        author: Author::User,
                        ..
                    }
                )
            })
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

    /// Applies one update from the Task's subscription.
    pub(crate) fn apply(&mut self, update: Update) {
        let grows = matches!(update, Update::Text { .. }) && self.partial().is_some();
        if !grows {
            self.revision += 1;
        }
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
                self.elsewhere = elsewhere_of(&status);
                if !is_on_a_turn(&status) {
                    self.answered = self.asked;
                }
            }
            Update::TaskChanged { task } => self.elsewhere = elsewhere_of(&task.status),
            Update::HeldChanged { held } => self.held = held,
            Update::TurnFinished { outcome } => self.finish_turn(outcome),
            // The Task view reads these from the Task itself, and the app
            // closes a deleted Task when the Task list says it's gone;
            // Computer use reaches only an overlay host's subscription.
            Update::TaskDeleted { .. }
            | Update::OptionsChanged { .. }
            | Update::ContextWindowChanged { .. }
            | Update::WaitingChanged { .. }
            | Update::ComputerUseConsent { .. }
            | Update::ComputerUseConsentResolved { .. }
            | Update::ComputerUseOverlay { .. }
            | Update::ConnectorsChanged
            | Update::SharingChanged { .. }
            | Update::TypingChanged { .. }
            // The Task list refreshes what another Machine changed.
            | Update::ProjectsChanged
            | Update::AutomationsChanged => {}
        }
    }

    /// A turn ended: the answer Claude was writing is done, and the turn's
    /// end shows when it wasn't the usual one.
    fn finish_turn(&mut self, outcome: TurnOutcome) {
        self.partial = None;
        let turn = self.turn_of(self.answered);
        self.answered = (self.answered + 1).min(self.asked);
        // A turn's end comes untimed; it takes the time of the item
        // before it.
        let at = self.last_stamp();
        match outcome {
            TurnOutcome::Completed => {}
            TurnOutcome::Interrupted => {
                self.ends.insert(turn, TurnEnd::Interrupted);
                self.notice("Stopped.".to_owned(), at);
            }
            TurnOutcome::Failed { message } => {
                // The daemon records the notice just before; one
                // from a daemon that didn't is said here.
                let text = turn_failed_notice(&message);
                let recorded = matches!(
                    self.items.last(),
                    Some(Item::Notice { text: said, .. }) if *said == text
                );
                let notice = Some(self.items.len() - usize::from(recorded));
                if !recorded {
                    self.notice(text, at);
                }
                self.ends.insert(
                    turn,
                    TurnEnd::Failed {
                        reason: message,
                        notice,
                    },
                );
            }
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
                mentions,
                sender,
            } => {
                match author {
                    // Claude's finished message replaces what streamed in;
                    // a Subagent's doesn't stream.
                    Author::Claude if owner.is_none() => self.partial = None,
                    Author::Claude => {}
                    // The user's takes the place of its pending copy; a
                    // Collaborator's never does, whatever it says.
                    Author::User => {
                        self.asked += 1;
                        if sender.is_none() {
                            self.take_copied(&text, attachments.len(), at);
                        }
                    }
                }
                self.push_owned(
                    Item::Message {
                        author,
                        text,
                        attachments,
                        mentions,
                        sender,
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
                refused,
            } => self.finish_tool(
                call,
                ToolResult {
                    output,
                    failed,
                    refused,
                },
                at,
                owner,
            ),
            EntryKind::Output {
                path,
                change,
                work_file,
            } => self.push(
                Item::Output {
                    path,
                    change,
                    work_file,
                },
                at,
            ),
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
            kind => self.add_system_line(kind, at),
        }
    }

    /// Adds the line the history shows for a change to the Task, or for a
    /// permission prompt that ended; an entry that is neither adds nothing.
    fn add_system_line(&mut self, kind: EntryKind, at: u64) {
        if let EntryKind::PermissionAsked {
            why,
            trigger,
            deleter,
            resolution,
            ..
        } = kind
        {
            let line = PermissionLine::new(why, trigger.as_deref(), deleter.as_deref(), resolution);
            self.push(Item::Permission(line), at);
        } else if let Some(text) = notice_text(kind, self.harness) {
            self.notice(text, at);
        }
    }

    /// Drops the pending message whose copy is the user's message `text`
    /// with `attachments` files, written at `at`: the one on its way first,
    /// else the oldest refused, since a refusal can come after the copy was
    /// written when the connection broke in between.
    fn take_copied(&mut self, text: &str, attachments: usize, at: u64) {
        let copied = |pending: &PendingMessage| pending.is_copied_as(text, attachments, at);
        let found = self
            .pending
            .iter()
            .position(|pending| pending.is_on_its_way() && copied(pending))
            .or_else(|| self.pending.iter().position(copied));
        if let Some(index) = found {
            self.pending.remove(index);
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
fn notice_text(kind: EntryKind, harness: Harness) -> Option<String> {
    let text = match kind {
        EntryKind::ApprovalModeChanged { approval_mode } => tr_with(
            "timeline-notice-approval-mode",
            &[("mode", names::approval_mode(approval_mode).into())],
        ),
        EntryKind::ModelChanged { model } => tr_with(
            "timeline-notice-model",
            &[(
                "model",
                model.unwrap_or_else(|| default_name(harness)).into(),
            )],
        ),
        EntryKind::ThinkingLevelChanged { level } => tr_with(
            "timeline-notice-thinking-level",
            &[(
                "level",
                level
                    .map_or_else(
                        || default_name(harness),
                        |level| labels::thinking_level(level).to_owned(),
                    )
                    .into(),
            )],
        ),
        EntryKind::AccessChanged { access, .. } => tr_with(
            "timeline-notice-access-level",
            &[("access", labels::access_level(access).into())],
        ),
        EntryKind::GrantsChanged {
            switched_on,
            switched_off,
        } => grants_changed_notice(&switched_on, &switched_off),
        EntryKind::FolderAttached {
            path,
            read_only: true,
        } => tr_with(
            "timeline-notice-folder-attached-read-only",
            &[("path", path.display().to_string().into())],
        ),
        EntryKind::FolderAttached {
            path,
            read_only: false,
        } => tr_with(
            "timeline-notice-folder-attached",
            &[("path", path.display().to_string().into())],
        ),
        EntryKind::FolderModeChanged {
            path,
            read_only: true,
        } => tr_with(
            "timeline-notice-folder-made-read-only",
            &[("path", path.display().to_string().into())],
        ),
        EntryKind::FolderModeChanged {
            path,
            read_only: false,
        } => tr_with(
            "timeline-notice-folder-made-read-write",
            &[("path", path.display().to_string().into())],
        ),
        EntryKind::FolderDetached { path } => tr_with(
            "timeline-notice-folder-detached",
            &[("path", path.display().to_string().into())],
        ),
        EntryKind::Archived => tr("timeline-notice-archived").to_owned(),
        EntryKind::Unarchived => tr("timeline-notice-unarchived").to_owned(),
        EntryKind::Created
        | EntryKind::Renamed { .. }
        | EntryKind::Message { .. }
        | EntryKind::ToolCall { .. }
        | EntryKind::ToolResult { .. }
        | EntryKind::Output { .. }
        | EntryKind::CommandOutput { .. }
        | EntryKind::Notice { .. }
        | EntryKind::PermissionAsked { .. }
        | EntryKind::Questions { .. } => return None,
    };
    Some(text)
}

/// The Machine that runs a turn in a Task with `status`, when it isn't this
/// one, and whose message it is working on.
fn elsewhere_of(status: &TaskStatus) -> Option<(String, Option<String>)> {
    match status {
        TaskStatus::Elsewhere { machine, by } => Some((machine.clone(), by.clone())),
        _ => None,
    }
}

/// Whether a Task with `status` is on a turn: working on it, or waiting for
/// the user to answer a permission request or Questions in it.
pub(crate) const fn is_on_a_turn(status: &TaskStatus) -> bool {
    status.is_busy()
}

#[cfg(test)]
mod tests;
