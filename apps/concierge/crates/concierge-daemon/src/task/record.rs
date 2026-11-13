//! Translations between what `claude` says, what the store keeps and what
//! clients see.

use std::iter::Peekable;
use std::path::PathBuf;
use std::str::Chars;

use concierge_core::{Access, AccountChoice, Folder, Grant, Grants, Name, TaskId};
use concierge_event::{Event, EventId, Hlc, NoticeRemedy, Recorded, TaskActivity, TaskEvent};
use concierge_protocol::{
    Author, Entry, EntryId, EntryKind, Failure, FailureKind, HistoryCursor, HistoryPage,
    PermissionPrompt, TaskInfo, TaskStatus,
};
use concierge_store::{Cursor, HistoryPage as StorePage, TaskSummary};
use ensemblr_harness::{AssistantMessage, CommandOutput, ContentBlock, UserMessage};
use serde_json::Value;

use super::outputs::Roots;
use crate::sync::files::Located;

pub(crate) mod access;
pub(crate) mod account;
pub(crate) mod permissions;
pub(crate) mod questions;
pub(crate) mod senders;

pub(crate) use senders::Senders;

/// The most characters of a title made from a first message, or taken
/// from Claude Code.
const TITLE_LENGTH: usize = 60;

/// The most characters a title the user chooses may have.
const CHOSEN_TITLE_LENGTH: usize = 200;

/// The most bytes of one text field of an entry a client gets. Escaped
/// for JSON, an entry stays well under the frame limit.
const FIELD_LIMIT: usize = 1024 * 1024;

/// The most bytes of encoded entries in a page of history. A page holds
/// at least one entry, whatever its size.
pub(crate) const PAGE_BUDGET: usize = 8 * 1024 * 1024;

/// What the store keeps of a local slash command's output, cleaned of
/// terminal escapes: nothing when it printed nothing.
pub(crate) fn command_output(task: TaskId, output: &CommandOutput) -> Option<TaskActivity> {
    let text = sanitize(&output.text);
    if text.trim().is_empty() {
        return None;
    }
    Some(TaskActivity::CommandOutput {
        task,
        command: output
            .command
            .as_deref()
            .map(sanitize)
            .filter(|command| !command.trim().is_empty()),
        text,
    })
}

/// What the store keeps of a complete assistant message, Claude's or a
/// Subagent's: its text and its tool calls, a Subagent's tied to the call
/// that started it. Thinking stays out of history.
pub(crate) fn assistant_activities(task: TaskId, message: &AssistantMessage) -> Vec<TaskActivity> {
    let subagent = &message.parent_tool_use_id;
    message
        .message
        .content
        .iter()
        .filter_map(|block| match block {
            ContentBlock::Text { text, .. } if !text.trim().is_empty() => {
                Some(TaskActivity::Message {
                    task,
                    author: concierge_event::Author::Claude,
                    text: text.clone(),
                    attachments: Vec::new(),
                    mentions: Vec::new(),
                    subagent: subagent.clone(),
                })
            }
            ContentBlock::ToolUse {
                id, name, input, ..
            } => Some(TaskActivity::ToolCalled {
                task,
                call: id.clone(),
                tool: name.clone(),
                input: input.to_string(),
                subagent: subagent.clone(),
            }),
            _ => None,
        })
        .collect()
}

/// What the store keeps of a user message Claude Code adds, for Claude or
/// a Subagent: the results of tool calls, a Subagent's tied to the call
/// that started it. Its own notes, such as that a turn was interrupted,
/// stay out.
pub(crate) fn user_activities(task: TaskId, message: &UserMessage) -> Vec<TaskActivity> {
    message
        .message
        .content
        .iter()
        .filter_map(|block| match block {
            ContentBlock::ToolResult {
                tool_use_id,
                content,
                is_error,
                ..
            } => Some(TaskActivity::ToolFinished {
                task,
                call: tool_use_id.clone(),
                output: tool_output(content),
                failed: *is_error,
                // One the user refused, Claude Code can't tell from one
                // that failed; the actor marks those.
                refused: block.is_refusal(),
                subagent: message.parent_tool_use_id.clone(),
            }),
            _ => None,
        })
        .collect()
}

/// A tool result's content as text: a string as it is, a list of blocks as
/// their text joined by blank lines, an image block as its note ("[an
/// image, image/png]"), anything else as JSON.
fn tool_output(content: &Value) -> String {
    match content {
        Value::String(text) => text.clone(),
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
            .join("\n\n"),
        Value::Null => String::new(),
        other => other.to_string(),
    }
}

/// A permission request's input as clients see it: its JSON, cut at
/// [`FIELD_LIMIT`] bytes like an entry's text.
fn prompt_input(input: &Value) -> String {
    capped(&input.to_string())
}

/// One line on what a permission request wants, for a notification.
pub(crate) fn prompt_summary(prompt: &PermissionPrompt) -> String {
    let tool = prompt.display_name.as_deref().unwrap_or(&prompt.tool);
    match prompt
        .description
        .as_deref()
        .or(prompt.blocked_path.as_deref())
    {
        Some(detail) if !detail.is_empty() => format!("{tool}: {detail}"),
        _ => tool.to_owned(),
    }
}

/// `text` without terminal escape sequences or control characters other
/// than newlines and tabs, so it can't repaint or move a terminal.
pub(crate) fn sanitize(text: &str) -> String {
    let mut clean = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(character) = chars.next() {
        match character {
            '\u{1b}' => skip_escape(&mut chars),
            '\n' | '\t' => clean.push(character),
            control if control.is_control() => {}
            other => clean.push(other),
        }
    }
    clean
}

/// Skips the rest of an escape sequence whose ESC was just read.
fn skip_escape(chars: &mut Peekable<Chars<'_>>) {
    match chars.next() {
        // CSI: parameters, then one final character from @ to ~.
        Some('[') => {
            let _final = chars.find(|next| ('@'..='~').contains(next));
        }
        // OSC: up to BEL or ESC \.
        Some(']') => {
            while let Some(next) = chars.next() {
                let string_end = next == '\u{1b}' && chars.next_if_eq(&'\\').is_some();
                if next == '\u{7}' || string_end {
                    break;
                }
            }
        }
        _ => {}
    }
}

/// A title from `message`, the first message or the title Claude Code
/// made: its first line that has text, cut at [`TITLE_LENGTH`] characters,
/// without escape sequences or control characters.
pub(crate) fn title_from(message: &str) -> Option<Name> {
    let line = message
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty())?;
    let title = if line.chars().count() > TITLE_LENGTH {
        let cut: String = line.chars().take(TITLE_LENGTH - 1).collect();
        format!("{}…", cut.trim_end())
    } else {
        line.to_owned()
    };
    Name::new(sanitize(&title)).ok()
}

/// A title the user chose for a Task, on one line: escape sequences and
/// control characters removed, and each run of whitespace one space.
pub(crate) fn chosen_title(title: &str) -> Result<Name, Failure> {
    let title = sanitize(title)
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    if title.chars().count() > CHOSEN_TITLE_LENGTH {
        return Err(Failure::new(
            FailureKind::InvalidRequest,
            format!("A title can't be longer than {CHOSEN_TITLE_LENGTH} characters."),
        ));
    }
    Name::new(title)
        .map_err(|_| Failure::new(FailureKind::InvalidRequest, "A title can't be blank."))
}

/// A history entry as clients see it, or `None` for an event clients have
/// no view of yet. Long text is cut at [`FIELD_LIMIT`] bytes. `before` is
/// the Task's Access just before an Access change, which tells Grants
/// switched on or off from a new Access level ([`access::entry_kind`]).
/// `roots` tell the Task's Work files from its Outputs (ADR 0057).
pub(crate) fn entry(recorded: &Recorded, before: Option<Access>, roots: &Roots) -> Option<Entry> {
    Some(Entry {
        id: entry_id(recorded.id),
        at: recorded.at.wall_millis(),
        kind: entry_kind(&recorded.event, before, roots)?,
        subagent: subagent_of(&recorded.event),
    })
}

/// The id clients know `recorded` by, or `None` for an event clients have
/// no view of yet.
pub(crate) fn shown_id(recorded: &Recorded) -> Option<EntryId> {
    entry_kind(&recorded.event, None, &Roots::default()).map(|_| entry_id(recorded.id))
}

/// A page of history as clients see it. It stops before the entry that
/// would take it past `budget` bytes, and then its cursor points at the
/// last entry it kept, so the next page goes on from there. `accesses`
/// holds the Task's Access just before each of the page's Access changes,
/// in the page's order, as [`access::accesses_before`] reads it.
pub(crate) fn page(
    page: &StorePage,
    accesses: &[Option<Access>],
    budget: usize,
    roots: &Roots,
    senders: &Senders,
) -> HistoryPage {
    let mut entries = Vec::new();
    let mut used = 0;
    let mut kept: Option<&Recorded> = None;
    for (index, recorded) in page.entries.iter().enumerate() {
        let before = accesses.get(index).copied().flatten();
        if let Some(entry) = entry(recorded, before, roots) {
            let entry = senders.name(entry, recorded);
            let size = serde_json::to_vec(&entry).map_or(0, |encoded| encoded.len());
            if let Some(last) = kept
                && !entries.is_empty()
                && used + size > budget
            {
                return HistoryPage {
                    entries,
                    older: Some(cursor_token(Cursor {
                        at: last.at,
                        id: last.id,
                    })),
                };
            }
            used += size;
            entries.push(entry);
        }
        kept = Some(recorded);
    }
    HistoryPage {
        entries,
        older: page.older.map(cursor_token),
    }
}

/// `text`, cut on a character boundary at [`FIELD_LIMIT`] bytes with a
/// note of how much is missing.
fn capped(text: &str) -> String {
    if text.len() <= FIELD_LIMIT {
        return text.to_owned();
    }
    let end = text
        .char_indices()
        .map(|(index, _)| index)
        .take_while(|&index| index <= FIELD_LIMIT)
        .last()
        .unwrap_or(0);
    let kept = text.get(..end).unwrap_or_default();
    format!("{kept}\n[… {} more bytes]", text.len() - end)
}

pub(crate) const fn entry_id(id: EventId) -> EntryId {
    EntryId {
        machine: id.machine,
        sequence: id.sequence,
    }
}

/// The Subagent `event` is part of, by the call that started it.
fn subagent_of(event: &Event) -> Option<String> {
    match event {
        Event::Activity(
            TaskActivity::Message { subagent, .. }
            | TaskActivity::ToolCalled { subagent, .. }
            | TaskActivity::ToolFinished { subagent, .. }
            | TaskActivity::PermissionAsked { subagent, .. },
        ) => subagent.clone(),
        _ => None,
    }
}

fn entry_kind(event: &Event, before: Option<Access>, roots: &Roots) -> Option<EntryKind> {
    match event {
        Event::Activity(activity) => activity_kind(activity, roots),
        Event::Task(event) => task_event_kind(event, before),
        _ => None,
    }
}

fn activity_kind(activity: &TaskActivity, roots: &Roots) -> Option<EntryKind> {
    Some(match activity {
        TaskActivity::Message {
            author,
            text,
            attachments,
            mentions,
            ..
        } => EntryKind::Message {
            author: match author {
                concierge_event::Author::User => Author::User,
                concierge_event::Author::Claude => Author::Claude,
            },
            text: capped(text),
            attachments: attachments.clone(),
            mentions: mentions.clone(),
            sender: None,
        },
        TaskActivity::ToolCalled {
            call, tool, input, ..
        } => EntryKind::ToolCall {
            call: call.clone(),
            tool: tool.clone(),
            input: capped(input),
        },
        TaskActivity::ToolFinished {
            call,
            output,
            failed,
            refused,
            ..
        } => EntryKind::ToolResult {
            call: call.clone(),
            output: capped(output),
            failed: *failed,
            refused: *refused,
        },
        TaskActivity::OutputRecorded { output, .. } => {
            // Recorded on any Machine, at that Machine's path; shown at
            // where this one has it, when it does (ADR 0076).
            let path = match roots.locate(output.path()) {
                Located::Here(path) => path,
                Located::Elsewhere => output.path().to_owned(),
            };
            EntryKind::Output {
                work_file: roots.is_work_file(&path),
                path,
                change: output.change(),
            }
        }
        TaskActivity::Notice { text, remedy, .. } => EntryKind::Notice {
            text: text.clone(),
            remedy: remedy.as_ref().map(|remedy| match remedy {
                NoticeRemedy::NetworkSettings { refused } => {
                    concierge_protocol::NoticeRemedy::NetworkSettings {
                        refused: refused.clone(),
                    }
                }
                NoticeRemedy::Connectors { connectors } => {
                    concierge_protocol::NoticeRemedy::Connectors {
                        connectors: connectors.clone(),
                    }
                }
                NoticeRemedy::Continue => concierge_protocol::NoticeRemedy::Continue,
            }),
        },
        TaskActivity::CommandOutput { command, text, .. } => EntryKind::CommandOutput {
            command: command.clone(),
            text: capped(text),
        },
        TaskActivity::QuestionsAnswered {
            call,
            questions,
            declined,
            ..
        } => questions::entry_kind(call.as_ref(), questions, *declined),
        TaskActivity::PermissionAsked {
            call,
            tool,
            reason,
            trigger,
            deleter,
            outcome,
            ..
        } => permissions::entry_kind(
            call.as_ref(),
            tool,
            *reason,
            trigger.as_ref(),
            deleter.as_ref(),
            *outcome,
        ),
        _ => return None,
    })
}

fn task_event_kind(event: &TaskEvent, before: Option<Access>) -> Option<EntryKind> {
    Some(match event {
        TaskEvent::Created(_) => EntryKind::Created,
        TaskEvent::Renamed { title, .. } => EntryKind::Renamed {
            title: title.to_string(),
        },
        TaskEvent::FolderAttached { folder, mode, .. } => EntryKind::FolderAttached {
            path: folder.path().to_owned(),
            read_only: mode.is_read_only(),
        },
        TaskEvent::FolderModeChanged { folder, mode, .. } => EntryKind::FolderModeChanged {
            path: folder.path().to_owned(),
            read_only: mode.is_read_only(),
        },
        TaskEvent::FolderDetached { folder, .. } => EntryKind::FolderDetached {
            path: folder.path().to_owned(),
        },
        TaskEvent::AccessChanged { access, .. } => access::entry_kind(*access, before),
        TaskEvent::ApprovalModeChanged { approval_mode, .. } => EntryKind::ApprovalModeChanged {
            approval_mode: *approval_mode,
        },
        TaskEvent::ModelChanged { model, .. } => EntryKind::ModelChanged {
            model: model.as_ref().map(ToString::to_string),
        },
        TaskEvent::ThinkingLevelChanged { level, .. } => {
            EntryKind::ThinkingLevelChanged { level: *level }
        }
        TaskEvent::Archived { .. } => EntryKind::Archived,
        TaskEvent::Unarchived { .. } => EntryKind::Unarchived,
        _ => return None,
    })
}

/// The Grants of a Task, as clients see them.
pub(crate) fn grant_list(grants: Grants) -> Vec<Grant> {
    grants.iter().collect()
}

/// The paths of `folders`, as clients see them.
pub(crate) fn folder_paths(folders: &[Folder]) -> Vec<PathBuf> {
    folders
        .iter()
        .map(|folder| folder.path().to_owned())
        .collect()
}

/// A Task from the store, with its live status, as clients see it.
/// `harness_missing` is whether this Machine lacks the Task's Harness;
/// `account` is where it lives ([`account::task_account`]).
pub(crate) fn task_info(
    summary: &TaskSummary,
    status: TaskStatus,
    harness_missing: bool,
    account: AccountChoice,
) -> TaskInfo {
    let can_change = can_change_harness(
        summary.conversation_started,
        summary.shared_with_this_account,
    );
    TaskInfo {
        id: summary.task.id(),
        title: summary.title.as_ref().map(ToString::to_string),
        archived: summary.archived,
        pinned: summary.pinned,
        place: summary.place,
        project: summary.task.project(),
        folders: folder_paths(summary.task.own_folders()),
        read_only: folder_paths(summary.task.read_only_marks()),
        places: Vec::new(),
        access: summary.task.access().level(),
        grants: grant_list(summary.task.access().grants()),
        approval_mode: summary.task.approval_mode(),
        model: summary.task.model().map(ToString::to_string),
        thinking_level: summary.task.thinking_level(),
        harness: summary.task.harness(),
        harness_missing,
        can_change_harness: can_change,
        account,
        can_change_account: account::can_change_account(
            can_change,
            summary.task.project().is_some(),
        ),
        status,
        created: summary.created.wall_millis(),
        last_activity: summary.last_activity.wall_millis(),
        ensemblr_projects: crate::ensemblr::link_infos(summary.task.own_ensemblr_projects()),
    }
}

/// Whether `event` starts its Task's conversation, which fixes its
/// Harness (ADR 0088): a message from the user, or a session its Harness
/// started.
pub(crate) const fn starts_conversation(event: &Event) -> bool {
    matches!(
        event,
        Event::Activity(TaskActivity::Message {
            author: concierge_event::Author::User,
            ..
        }) | Event::Task(TaskEvent::SessionStarted { .. })
    )
}

/// Whether a Task can still move to another Harness: its conversation
/// hasn't started, and this Account started it (ADR 0088).
pub(crate) const fn can_change_harness(
    conversation_started: bool,
    shared_with_this_account: bool,
) -> bool {
    !conversation_started && !shared_with_this_account
}

/// A store cursor as the opaque token clients pass back.
pub(crate) fn cursor_token(cursor: Cursor) -> HistoryCursor {
    HistoryCursor::new(format!(
        "{}.{}.{}.{}",
        cursor.at.wall_millis(),
        cursor.at.counter(),
        cursor.id.machine,
        cursor.id.sequence
    ))
}

/// The store cursor in a token, or `None` if the daemon didn't make it.
pub(crate) fn parse_cursor(token: &HistoryCursor) -> Option<Cursor> {
    let mut parts = token.as_str().split('.');
    let wall = parts.next()?.parse().ok()?;
    let counter = parts.next()?.parse().ok()?;
    let machine = parts.next()?.parse().ok()?;
    let sequence = parts.next()?.parse().ok()?;
    if parts.next().is_some() {
        return None;
    }
    Some(Cursor {
        at: Hlc::new(wall, counter),
        id: EventId { machine, sequence },
    })
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use concierge_core::{MachineId, Output, OutputChange, TaskId};
    use concierge_event::{Author, Event, EventId, Hlc, Recorded, TaskActivity};
    use concierge_protocol::EntryKind;
    use concierge_store::{Cursor, HistoryPage};
    use ensemblr_harness::{AssistantMessage, ContentBlock, Message, UserContent, UserMessage};
    use serde_json::{Map, json};

    use super::{
        FIELD_LIMIT, Roots, Senders, assistant_activities, capped, chosen_title, cursor_token,
        entry, page, parse_cursor, prompt_input, sanitize, title_from, tool_output,
        user_activities,
    };

    fn machine() -> MachineId {
        "0190f0e2-6c1e-7b1a-9f00-0000000000aa".parse().unwrap()
    }

    /// A message from the user, written at `sequence`.
    fn message(sequence: u64, text: &str) -> Recorded {
        Recorded {
            id: EventId {
                machine: machine(),
                sequence,
            },
            at: Hlc::new(1_700_000_000_000 + sequence, 0),
            event: Event::Activity(TaskActivity::Message {
                task: task(),
                author: Author::User,
                text: text.to_owned(),
                attachments: Vec::new(),
                mentions: Vec::new(),
                subagent: None,
            }),
        }
    }

    fn task() -> TaskId {
        "0190f0e2-6c1e-7b1a-9f00-000000000001".parse().unwrap()
    }

    fn assistant(content: Vec<ContentBlock>) -> AssistantMessage {
        AssistantMessage {
            message: Message {
                id: "m".to_owned(),
                model: "haiku".to_owned(),
                content,
                stop_reason: None,
                extra: Map::new(),
            },
            parent_tool_use_id: None,
            session_id: String::new(),
            error: None,
            extra: Map::new(),
        }
    }

    #[test]
    fn an_assistant_message_keeps_its_text_and_tool_calls_but_not_its_thinking() {
        let message = assistant(vec![
            ContentBlock::Thinking {
                thinking: "hmm".to_owned(),
                extra: Map::new(),
            },
            ContentBlock::text("Hello"),
            ContentBlock::ToolUse {
                id: "call-1".to_owned(),
                name: "Write".to_owned(),
                input: json!({"file_path": "/tmp/a"}),
                extra: Map::new(),
            },
        ]);

        let activities = assistant_activities(task(), &message);

        assert_eq!(activities.len(), 2);
        assert!(matches!(&activities[0], TaskActivity::Message { text, .. } if text == "Hello"));
        assert!(matches!(
            &activities[1],
            TaskActivity::ToolCalled { call, tool, input, .. }
                if call == "call-1" && tool == "Write" && input == r#"{"file_path":"/tmp/a"}"#
        ));
    }

    #[test]
    fn a_tool_result_keeps_its_text_and_whether_it_failed() {
        let message = UserMessage {
            message: UserContent {
                content: vec![
                    ContentBlock::text("[Request interrupted by user]"),
                    ContentBlock::ToolResult {
                        tool_use_id: "call-1".to_owned(),
                        content: json!([{"type": "text", "text": "denied"}]),
                        is_error: true,
                        extra: Map::new(),
                    },
                ],
                extra: Map::new(),
            },
            parent_tool_use_id: None,
            session_id: String::new(),
            tool_use_result: None,
            extra: Map::new(),
        };

        let activities = user_activities(task(), &message);

        assert_eq!(activities.len(), 1);
        assert!(matches!(
            &activities[0],
            TaskActivity::ToolFinished { call, output, failed: true, refused: false, .. }
                if call == "call-1" && output == "denied"
        ));
    }

    #[test]
    fn a_call_a_permission_rule_refused_records_as_refused() {
        let message = UserMessage {
            message: UserContent {
                content: vec![ContentBlock::ToolResult {
                    tool_use_id: "call-1".to_owned(),
                    content: json!("Permission to use Write has been denied."),
                    is_error: true,
                    extra: Map::new(),
                }],
                extra: Map::new(),
            },
            parent_tool_use_id: None,
            session_id: String::new(),
            tool_use_result: None,
            extra: Map::new(),
        };

        let activities = user_activities(task(), &message);

        assert!(matches!(
            &activities[..],
            [TaskActivity::ToolFinished {
                failed: true,
                refused: true,
                ..
            }]
        ));
    }

    #[test]
    fn a_subagents_messages_tool_calls_and_results_name_the_call_that_started_it() {
        let said = AssistantMessage {
            parent_tool_use_id: Some("toolu_agent".to_owned()),
            ..assistant(vec![
                ContentBlock::text("Reading it"),
                ContentBlock::ToolUse {
                    id: "toolu_read".to_owned(),
                    name: "Read".to_owned(),
                    input: json!({"file_path": "/tmp/a"}),
                    extra: Map::new(),
                },
            ])
        };
        let result = UserMessage {
            message: UserContent {
                content: vec![ContentBlock::ToolResult {
                    tool_use_id: "toolu_read".to_owned(),
                    content: json!("alpha"),
                    is_error: false,
                    extra: Map::new(),
                }],
                extra: Map::new(),
            },
            parent_tool_use_id: Some("toolu_agent".to_owned()),
            session_id: String::new(),
            tool_use_result: None,
            extra: Map::new(),
        };

        let activities: Vec<TaskActivity> = assistant_activities(task(), &said)
            .into_iter()
            .chain(user_activities(task(), &result))
            .collect();

        assert_eq!(activities.len(), 3);
        for (sequence, activity) in (1..).zip(activities) {
            let entry = entry(
                &Recorded {
                    id: EventId {
                        machine: machine(),
                        sequence,
                    },
                    at: Hlc::new(1_700_000_000_000, 0),
                    event: Event::Activity(activity),
                },
                None,
                &Roots::default(),
            )
            .unwrap();
            assert_eq!(entry.subagent.as_deref(), Some("toolu_agent"), "{entry:?}");
        }
        assert_eq!(
            entry(&message(1, "mine"), None, &Roots::default())
                .unwrap()
                .subagent,
            None
        );
    }

    #[test]
    fn an_output_in_a_hidden_folder_reaches_clients_as_a_work_file() {
        let scratch = Path::new("/data/scratch/1");
        let roots = Roots::of_paths(vec![scratch.to_owned()]);
        let recorded = |sequence, path: &Path| Recorded {
            id: EventId {
                machine: machine(),
                sequence,
            },
            at: Hlc::new(1_700_000_000_000, 0),
            event: Event::Activity(TaskActivity::OutputRecorded {
                task: task(),
                output: Output::new(path, OutputChange::Created).unwrap(),
            }),
        };
        let work_file = |recorded| match entry(&recorded, None, &roots).unwrap().kind {
            EntryKind::Output { work_file, .. } => work_file,
            other => panic!("{other:?}"),
        };

        assert!(work_file(recorded(
            1,
            &scratch.join("forms/.playwright-cli/page-1.yml")
        )));
        assert!(!work_file(recorded(2, &scratch.join("forms/report.md"))));
    }

    #[test]
    fn tool_output_reads_strings_blocks_and_anything_else() {
        assert_eq!(tool_output(&json!("plain")), "plain");
        assert_eq!(
            tool_output(
                &json!([{"type": "text", "text": "a"}, {"type": "image"}, {"type": "text", "text": "b"}])
            ),
            "a\n\n[an image, image]\n\nb"
        );
        assert_eq!(
            tool_output(&json!([{"type": "image", "source": {
                "type": "base64", "media_type": "image/jpeg", "data": "AAEC",
            }}])),
            "[an image, image/jpeg]"
        );
        assert_eq!(tool_output(&json!({"n": 1})), r#"{"n":1}"#);
    }

    #[test]
    fn escape_sequences_and_control_characters_are_removed() {
        assert_eq!(
            sanitize("\u{1b}[31mred\u{1b}[0m \u{1b}]0;title\u{7}ok\u{8}\n\tnext"),
            "red ok\n\tnext"
        );
    }

    #[test]
    fn a_title_is_the_first_line_with_text_cut_short() {
        assert_eq!(
            title_from("\n  Hello there \nmore").unwrap().as_str(),
            "Hello there"
        );
        let long = "word ".repeat(30);
        let title = title_from(&long).unwrap();
        assert_eq!(title.as_str().chars().count(), 60);
        assert!(title.as_str().ends_with('…'));
        assert!(title_from(" \n ").is_none());
    }

    #[test]
    fn a_chosen_title_is_one_tidy_line_and_never_blank_or_too_long() {
        assert_eq!(
            chosen_title("  Taxes\n 2026\t\u{1b}[1mreturn ")
                .unwrap()
                .as_str(),
            "Taxes 2026 return"
        );
        assert!(chosen_title(" \n\t ").is_err());
        assert!(chosen_title(&"x".repeat(200)).is_ok());
        let long = chosen_title(&"x".repeat(201)).unwrap_err();
        assert_eq!(long.kind, concierge_protocol::FailureKind::InvalidRequest);
    }

    #[test]
    fn a_cursor_survives_the_round_trip_and_junk_is_refused() {
        let cursor = Cursor {
            at: Hlc::new(1_700_000_000_000, 7),
            id: EventId {
                machine: "0190f0e2-6c1e-7b1a-9f00-0000000000aa"
                    .parse::<MachineId>()
                    .unwrap(),
                sequence: 42,
            },
        };

        assert_eq!(parse_cursor(&cursor_token(cursor)), Some(cursor));
        for junk in [
            "",
            "1.2.3",
            "1.2.not-a-uuid.4",
            "1.2.0190f0e2-6c1e-7b1a-9f00-0000000000aa.4.5",
        ] {
            assert_eq!(
                parse_cursor(&concierge_protocol::HistoryCursor::new(junk.to_owned())),
                None
            );
        }
    }

    #[test]
    fn text_past_the_limit_is_cut_on_a_character_boundary_with_a_note() {
        let long = format!("a{}", "é".repeat(FIELD_LIMIT));

        let cut = capped(&long);

        let (kept, note) = cut.split_once('\n').unwrap();
        assert!(kept.len() <= FIELD_LIMIT);
        assert!(long.starts_with(kept));
        assert_eq!(note, format!("[… {} more bytes]", long.len() - kept.len()));
        assert_eq!(capped("short"), "short");
    }

    #[test]
    fn a_permission_prompts_input_is_cut_to_the_limit() {
        let input = json!({"file_path": "/home/user/big.txt", "content": "x".repeat(FIELD_LIMIT)});

        let shown = prompt_input(&input);

        let (kept, note) = shown.rsplit_once('\n').unwrap();
        assert!(kept.len() <= FIELD_LIMIT);
        assert!(input.to_string().starts_with(kept));
        assert!(note.starts_with("[… "), "{note}");
        assert_eq!(prompt_input(&json!({"a": 1})), r#"{"a":1}"#);
    }

    #[test]
    fn an_entry_carries_long_text_cut_to_the_limit() {
        let recorded = message(1, &"x".repeat(FIELD_LIMIT + 10));

        let entry = entry(&recorded, None, &Roots::default()).unwrap();

        let EntryKind::Message { text, .. } = entry.kind else {
            panic!("expected a message, got {:?}", entry.kind);
        };
        assert!(
            text.ends_with("[… 10 more bytes]"),
            "{}",
            &text[FIELD_LIMIT..]
        );
    }

    #[test]
    fn a_page_stops_at_its_budget_and_goes_on_from_the_last_entry_it_kept() {
        let store_page = HistoryPage {
            entries: vec![
                message(3, &"c".repeat(100)),
                message(2, &"b".repeat(100)),
                message(1, &"a".repeat(100)),
            ],
            older: None,
        };

        let one =
            serde_json::to_vec(&entry(&store_page.entries[0], None, &Roots::default()).unwrap())
                .unwrap()
                .len();

        let cut = page(
            &store_page,
            &[],
            one * 2 + one / 2,
            &Roots::default(),
            &Senders::default(),
        );

        assert_eq!(cut.entries.len(), 2);
        let older = parse_cursor(&cut.older.unwrap()).unwrap();
        assert_eq!(older.id.sequence, 2);
        assert_eq!(older.at, store_page.entries[1].at);
    }

    #[test]
    fn a_page_keeps_one_entry_however_big_and_its_own_cursor_when_it_fits() {
        let store_page = HistoryPage {
            entries: vec![message(2, "big"), message(1, "small")],
            older: Some(Cursor {
                at: Hlc::new(1, 0),
                id: EventId {
                    machine: machine(),
                    sequence: 0,
                },
            }),
        };

        assert_eq!(
            page(&store_page, &[], 1, &Roots::default(), &Senders::default())
                .entries
                .len(),
            1
        );
        let whole = page(
            &store_page,
            &[],
            usize::MAX,
            &Roots::default(),
            &Senders::default(),
        );
        assert_eq!(whole.entries.len(), 2);
        assert_eq!(whole.older, store_page.older.map(cursor_token));
    }
}
