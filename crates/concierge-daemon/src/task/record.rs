//! Translations between what `claude` says, what the store keeps and what
//! clients see.

use std::iter::Peekable;
use std::str::Chars;

use concierge_claude::{AssistantMessage, ContentBlock, PermissionRequest, UserMessage};
use concierge_core::{Name, TaskId};
use concierge_protocol::{
    Author, Entry, EntryId, EntryKind, HistoryCursor, PermissionPrompt, TaskInfo, TaskStatus,
};
use concierge_store::{
    Cursor, Event, EventId, Hlc, Recorded, TaskActivity, TaskEvent, TaskSummary,
};
use serde_json::Value;

/// The most characters of a first message that make a Task's title.
const TITLE_LENGTH: usize = 60;

/// What the store keeps of a complete assistant message: its text and its
/// tool calls. Thinking stays out of history.
pub(crate) fn assistant_activities(task: TaskId, message: &AssistantMessage) -> Vec<TaskActivity> {
    message
        .message
        .content
        .iter()
        .filter_map(|block| match block {
            ContentBlock::Text { text, .. } if !text.trim().is_empty() => {
                Some(TaskActivity::Message {
                    task,
                    author: concierge_store::Author::Claude,
                    text: text.clone(),
                })
            }
            ContentBlock::ToolUse {
                id, name, input, ..
            } => Some(TaskActivity::ToolCalled {
                task,
                call: id.clone(),
                tool: name.clone(),
                input: input.to_string(),
            }),
            _ => None,
        })
        .collect()
}

/// What the store keeps of a user message Claude Code adds: the results of
/// tool calls. Its own notes, such as that a turn was interrupted, stay out.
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
            }),
            _ => None,
        })
        .collect()
}

/// A tool result's content as text: a string as it is, a list of blocks as
/// their text joined by blank lines, anything else as JSON.
fn tool_output(content: &Value) -> String {
    match content {
        Value::String(text) => text.clone(),
        Value::Array(blocks) => blocks
            .iter()
            .filter_map(|block| block.get("text").and_then(Value::as_str))
            .collect::<Vec<_>>()
            .join("\n\n"),
        Value::Null => String::new(),
        other => other.to_string(),
    }
}

/// A permission request as clients see it.
pub(crate) fn prompt(request: &PermissionRequest) -> PermissionPrompt {
    PermissionPrompt {
        request: request.id.as_str().to_owned(),
        tool: request.tool_name.clone(),
        display_name: request.display_name.clone(),
        description: request.description.as_deref().map(sanitize),
        input: request.input.to_string(),
        reason: request.decision_reason.as_deref().map(sanitize),
        blocked_path: request.blocked_path.clone(),
    }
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

/// A title from the first message: its first line that has text, cut at
/// [`TITLE_LENGTH`] characters.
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

/// A history entry as clients see it, or `None` for an event clients have
/// no view of yet.
pub(crate) fn entry(recorded: &Recorded) -> Option<Entry> {
    Some(Entry {
        id: entry_id(recorded.id),
        at: recorded.at.wall_millis(),
        kind: entry_kind(&recorded.event)?,
    })
}

pub(crate) const fn entry_id(id: EventId) -> EntryId {
    EntryId {
        machine: id.machine,
        sequence: id.sequence,
    }
}

fn entry_kind(event: &Event) -> Option<EntryKind> {
    match event {
        Event::Activity(activity) => activity_kind(activity),
        Event::Task(event) => task_event_kind(event),
        _ => None,
    }
}

fn activity_kind(activity: &TaskActivity) -> Option<EntryKind> {
    Some(match activity {
        TaskActivity::Message { author, text, .. } => EntryKind::Message {
            author: match author {
                concierge_store::Author::User => Author::User,
                concierge_store::Author::Claude => Author::Claude,
            },
            text: text.clone(),
        },
        TaskActivity::ToolCalled {
            call, tool, input, ..
        } => EntryKind::ToolCall {
            call: call.clone(),
            tool: tool.clone(),
            input: input.clone(),
        },
        TaskActivity::ToolFinished {
            call,
            output,
            failed,
            ..
        } => EntryKind::ToolResult {
            call: call.clone(),
            output: output.clone(),
            failed: *failed,
        },
        TaskActivity::OutputRecorded { output, .. } => EntryKind::Output {
            path: output.path().to_owned(),
        },
        _ => return None,
    })
}

fn task_event_kind(event: &TaskEvent) -> Option<EntryKind> {
    Some(match event {
        TaskEvent::Created(_) => EntryKind::Created,
        TaskEvent::Renamed { title, .. } => EntryKind::Renamed {
            title: title.to_string(),
        },
        TaskEvent::FolderAttached { folder, .. } => EntryKind::FolderAttached {
            path: folder.path().to_owned(),
        },
        TaskEvent::FolderDetached { folder, .. } => EntryKind::FolderDetached {
            path: folder.path().to_owned(),
        },
        TaskEvent::AccessChanged { access, .. } => EntryKind::AccessChanged {
            access: access.level(),
        },
        TaskEvent::ApprovalModeChanged { approval_mode, .. } => EntryKind::ApprovalModeChanged {
            approval_mode: *approval_mode,
        },
        TaskEvent::Archived { .. } => EntryKind::Archived,
        TaskEvent::Unarchived { .. } => EntryKind::Unarchived,
        _ => return None,
    })
}

/// A Task from the store, with its live status, as clients see it.
pub(crate) fn task_info(summary: &TaskSummary, status: TaskStatus) -> TaskInfo {
    TaskInfo {
        id: summary.task.id(),
        title: summary.title.as_ref().map(ToString::to_string),
        archived: summary.archived,
        access: summary.task.access().level(),
        approval_mode: summary.task.approval_mode(),
        status,
        created: summary.created.wall_millis(),
        last_activity: summary.last_activity.wall_millis(),
    }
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
    use concierge_claude::{AssistantMessage, ContentBlock, Message, UserContent, UserMessage};
    use concierge_core::{MachineId, TaskId};
    use concierge_store::{Cursor, EventId, Hlc, TaskActivity};
    use serde_json::{Map, json};

    use super::{
        assistant_activities, cursor_token, parse_cursor, sanitize, title_from, tool_output,
        user_activities,
    };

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
            TaskActivity::ToolFinished { call, output, failed: true, .. }
                if call == "call-1" && output == "denied"
        ));
    }

    #[test]
    fn tool_output_reads_strings_blocks_and_anything_else() {
        assert_eq!(tool_output(&json!("plain")), "plain");
        assert_eq!(
            tool_output(
                &json!([{"type": "text", "text": "a"}, {"type": "image"}, {"type": "text", "text": "b"}])
            ),
            "a\n\nb"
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
}
