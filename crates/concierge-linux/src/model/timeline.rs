//! One Task's history as the Task view shows it: its messages, tool calls
//! and Outputs, the answer Claude is still writing, and the permission
//! requests waiting for the user.
//!
//! The daemon sends history entries and live updates; this folds them into
//! what is on screen and nothing more. Every entry arrives once even across
//! a reconnect, because entries already shown are recognised by their id.

use std::collections::HashSet;
use std::path::PathBuf;

use concierge_client::{
    Author, Entry, EntryId, EntryKind, PermissionPrompt, TaskState, TaskStatus, TurnOutcome, Update,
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
    Notice(String),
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

    /// The answer Claude is writing, as far as it got.
    pub(crate) fn partial(&self) -> Option<&str> {
        self.partial.as_deref().filter(|text| !text.is_empty())
    }

    /// The permission requests waiting for an answer, oldest first.
    pub(crate) fn prompts(&self) -> &[PermissionPrompt] {
        &self.prompts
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
        match entry.kind {
            EntryKind::Message {
                author,
                text,
                attachments,
            } => {
                match author {
                    // Claude's finished message replaces what streamed in.
                    Author::Claude => self.partial = None,
                    Author::User => self.asked += 1,
                }
                self.push(
                    Item::Message {
                        author,
                        text,
                        attachments,
                    },
                    at,
                );
            }
            EntryKind::ToolCall { call, tool, input } => {
                self.push(
                    Item::Tool(ToolCall {
                        call,
                        tool,
                        input,
                        result: None,
                    }),
                    at,
                );
            }
            EntryKind::ToolResult {
                call,
                output,
                failed,
            } => self.finish_tool(call, output, failed, at),
            EntryKind::Output { path, change } => self.push(Item::Output { path, change }, at),
            EntryKind::Created | EntryKind::Renamed { .. } => {}
            EntryKind::ApprovalModeChanged { approval_mode } => {
                self.notice(format!("Approval mode changed to {approval_mode}."), at);
            }
            EntryKind::ModelChanged { model } => {
                let model = model.as_deref().unwrap_or("Claude Code's default");
                self.notice(format!("Model changed to {model}."), at);
            }
            EntryKind::AccessChanged { access, .. } => {
                self.notice(format!("Access level changed to {access}."), at);
            }
            EntryKind::FolderAttached { path } => {
                self.notice(format!("Attached the Folder {}.", path.display()), at);
            }
            EntryKind::FolderDetached { path } => {
                self.notice(format!("Detached the Folder {}.", path.display()), at);
            }
            EntryKind::Archived => self.notice("Archived.".to_owned(), at),
            EntryKind::Unarchived => {
                self.notice("Brought back from the archive.".to_owned(), at);
            }
            EntryKind::Notice { text } => self.notice(text, at),
        }
    }

    fn finish_tool(&mut self, call: String, output: String, failed: bool, at: u64) {
        let result = ToolResult { output, failed };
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
            None => self.push(
                Item::Tool(ToolCall {
                    call,
                    tool: String::new(),
                    input: String::new(),
                    result: Some(result),
                }),
                at,
            ),
        }
    }

    /// Says `text` in the history, as of `at`.
    fn notice(&mut self, text: String, at: u64) {
        self.push(Item::Notice(text), at);
    }

    fn push(&mut self, item: Item, at: u64) {
        self.items.push(item);
        self.stamps.push(at);
    }

    /// The time of the last item, or 0 when there is none.
    fn last_stamp(&self) -> u64 {
        self.stamps.last().copied().unwrap_or_default()
    }
}

/// Whether a Task with `status` is on a turn: working on it, or waiting for
/// the user to answer a permission request in it.
pub(crate) const fn is_on_a_turn(status: &TaskStatus) -> bool {
    matches!(status, TaskStatus::Working | TaskStatus::AwaitingApproval)
}

#[cfg(test)]
mod tests {
    use concierge_client::{
        Author, Entry, EntryId, EntryKind, PermissionPrompt, Resolution, TaskInfo, TaskState,
        TaskStatus, TurnOutcome, Update,
    };
    use concierge_core::{AccessLevel, ApprovalMode, MachineId, OutputChange, TaskId};

    use super::{Item, Timeline, ToolCall, ToolResult};

    const MACHINE: &str = "0190f0e2-6c1e-7b1a-9f00-0000000000aa";
    const TASK: &str = "0190f0e2-6c1e-7b1a-9f00-000000000001";

    fn entry(sequence: u64, kind: EntryKind) -> Entry {
        Entry {
            id: EntryId {
                machine: MACHINE.parse::<MachineId>().unwrap(),
                sequence,
            },
            at: sequence,
            kind,
        }
    }

    fn message(sequence: u64, author: Author, text: &str) -> Entry {
        entry(
            sequence,
            EntryKind::Message {
                author,
                text: text.to_owned(),
                attachments: Vec::new(),
            },
        )
    }

    fn state(partial: Option<&str>, prompts: Vec<PermissionPrompt>) -> TaskState {
        TaskState {
            task: TaskInfo {
                id: TASK.parse::<TaskId>().unwrap(),
                title: None,
                archived: false,
                pinned: None,
                project: None,
                folders: Vec::new(),
                access: AccessLevel::FullAccess,
                grants: Vec::new(),
                approval_mode: ApprovalMode::Ask,
                model: None,
                status: TaskStatus::Idle,
                created: 0,
                last_activity: 0,
                place: 0,
            },
            last_entry: None,
            partial: partial.map(str::to_owned),
            prompts,
            options: concierge_client::ClaudeOptions::default(),
        }
    }

    fn prompt(request: &str) -> PermissionPrompt {
        PermissionPrompt {
            request: request.to_owned(),
            tool: "Write".to_owned(),
            display_name: None,
            description: Some("Write notes.md".to_owned()),
            input: "{}".to_owned(),
            reason: None,
            blocked_path: None,
        }
    }

    #[test]
    fn streaming_text_shows_until_claudes_message_lands() {
        let mut timeline =
            Timeline::new(vec![message(1, Author::User, "hi")], &state(None, vec![]));

        timeline.apply(Update::Text {
            delta: "Hel".to_owned(),
        });
        timeline.apply(Update::Text {
            delta: "lo".to_owned(),
        });
        assert_eq!(timeline.partial(), Some("Hello"));

        timeline.apply(Update::Entry {
            entry: message(2, Author::Claude, "Hello"),
        });
        assert_eq!(timeline.partial(), None);
        assert_eq!(timeline.items().len(), 2);
    }

    #[test]
    fn an_entry_already_shown_is_not_shown_twice() {
        let mut timeline =
            Timeline::new(vec![message(1, Author::User, "hi")], &state(None, vec![]));

        timeline.apply(Update::Entry {
            entry: message(1, Author::User, "hi"),
        });

        assert_eq!(timeline.items().len(), 1);
    }

    #[test]
    fn a_tool_result_completes_its_call() {
        let mut timeline = Timeline::default();
        timeline.apply(Update::Entry {
            entry: entry(
                1,
                EntryKind::ToolCall {
                    call: "c1".to_owned(),
                    tool: "Write".to_owned(),
                    input: "{}".to_owned(),
                },
            ),
        });
        timeline.apply(Update::Entry {
            entry: entry(
                2,
                EntryKind::ToolResult {
                    call: "c1".to_owned(),
                    output: "ok".to_owned(),
                    failed: false,
                },
            ),
        });

        assert_eq!(
            timeline.items(),
            [Item::Tool(ToolCall {
                call: "c1".to_owned(),
                tool: "Write".to_owned(),
                input: "{}".to_owned(),
                result: Some(ToolResult {
                    output: "ok".to_owned(),
                    failed: false,
                }),
            })]
        );
    }

    #[test]
    fn a_tool_call_is_summed_up_by_the_file_or_command_it_names() {
        let tool = |input: &str| ToolCall {
            call: "c1".to_owned(),
            tool: "Bash".to_owned(),
            input: input.to_owned(),
            result: None,
        };

        assert_eq!(
            tool(r#"{"command": "ls -la\npwd", "description": "List"}"#).summary(),
            "ls -la"
        );
        assert_eq!(
            tool(r#"{"file_path": "/tmp/a.md", "content": "x"}"#).summary(),
            "/tmp/a.md"
        );
        assert_eq!(tool("not json").summary(), "not json");
        assert_eq!(tool(&"x".repeat(200)).summary().chars().count(), 161);
    }

    #[test]
    fn a_resolved_permission_request_leaves_the_waiting_ones() {
        let mut timeline = Timeline::new(Vec::new(), &state(None, vec![prompt("r1")]));
        timeline.apply(Update::PermissionRequested {
            prompt: prompt("r2"),
        });

        timeline.apply(Update::PermissionResolved {
            request: "r1".to_owned(),
            resolution: Resolution::Allowed,
        });

        let waiting: Vec<&str> = timeline
            .prompts()
            .iter()
            .map(|prompt| prompt.request.as_str())
            .collect();
        assert_eq!(waiting, ["r2"]);
    }

    #[test]
    fn outputs_list_each_file_once() {
        let mut timeline = Timeline::default();
        for (sequence, path) in [(1, "a.md"), (2, "b.md"), (3, "a.md")] {
            timeline.apply(Update::Entry {
                entry: entry(
                    sequence,
                    EntryKind::Output {
                        path: path.into(),
                        change: OutputChange::Created,
                    },
                ),
            });
        }

        let outputs: Vec<String> = timeline
            .outputs()
            .iter()
            .map(|path| path.display().to_string())
            .collect();
        assert_eq!(outputs, ["a.md", "b.md"]);
    }

    #[test]
    fn an_interrupted_turn_drops_its_partial_answer_and_says_so() {
        let mut timeline = Timeline::new(Vec::new(), &state(Some("Half"), vec![]));

        timeline.apply(Update::TurnFinished {
            outcome: TurnOutcome::Interrupted,
        });

        assert_eq!(timeline.partial(), None);
        assert_eq!(timeline.items(), [Item::Notice("Stopped.".to_owned())]);
    }

    #[test]
    fn a_task_joined_mid_answer_shows_what_claude_wrote_so_far() {
        let timeline = Timeline::new(
            vec![message(1, Author::User, "hi")],
            &state(Some("Hel"), vec![prompt("r1")]),
        );

        assert_eq!(timeline.items().len(), 1);
        assert_eq!(timeline.partial(), Some("Hel"));
        assert_eq!(timeline.prompts().len(), 1);
    }
}
