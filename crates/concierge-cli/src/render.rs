//! How things look in a terminal.

use std::error::Error;
use std::fmt::Write as _;
use std::time::{SystemTime, UNIX_EPOCH};

use concierge_client::{PermissionPrompt, TaskInfo, TaskStatus};
use concierge_core::ApprovalMode;
use serde_json::Value;

/// The most characters of a tool's input or output shown on one line.
const LINE_LENGTH: usize = 100;

/// Fields of a tool's input that say best what a call does, in order of
/// preference.
const TELLING_FIELDS: [&str; 6] = ["command", "file_path", "path", "url", "pattern", "query"];

/// An error and its sources, one after the other.
pub(crate) fn error_chain(error: &dyn Error) -> String {
    let mut text = error.to_string();
    let mut source = error.source();
    while let Some(cause) = source {
        let cause_text = cause.to_string();
        // thiserror's `transparent` repeats the inner message.
        if !text.ends_with(&cause_text) {
            text.push_str(": ");
            text.push_str(&cause_text);
        }
        source = cause.source();
    }
    text
}

/// Milliseconds since the Unix epoch, now.
pub(crate) fn now_millis() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| {
            u64::try_from(since.as_millis()).unwrap_or(u64::MAX)
        })
}

/// The Task list as a table: id, status, mode, when it was last active and
/// its title.
pub(crate) fn task_table(tasks: &[TaskInfo], now: u64) -> String {
    if tasks.is_empty() {
        return "No Tasks yet. Start one with `concierge chat \"…\"`.\n".to_owned();
    }
    let mut table = String::new();
    for task in tasks {
        let mut status = status_word(&task.status).to_owned();
        if task.archived {
            status.push_str(", archived");
        }
        let mode = match task.approval_mode {
            ApprovalMode::Ask => "ask",
            ApprovalMode::Auto => "auto",
        };
        let title = task.title.as_deref().unwrap_or("(untitled)");
        let when = ago(now.saturating_sub(task.last_activity));
        // Writing to a String can't fail.
        let _infallible = writeln!(
            table,
            "{}  {status:<16}  {mode:<4}  {when:>8}  {title}",
            task.id
        );
    }
    table
}

fn status_word(status: &TaskStatus) -> &'static str {
    match status {
        TaskStatus::Idle => "idle",
        TaskStatus::Working => "working",
        TaskStatus::AwaitingApproval => "needs approval",
        TaskStatus::Failed { .. } => "failed",
    }
}

/// `elapsed` milliseconds as a short "how long ago".
fn ago(elapsed: u64) -> String {
    let minutes = elapsed / 60_000;
    match minutes {
        0 => "just now".to_owned(),
        1..60 => format!("{minutes}m ago"),
        60..1440 => format!("{}h ago", minutes / 60),
        _ => format!("{}d ago", minutes / 1440),
    }
}

/// One line on a tool call: the tool and what it works on.
pub(crate) fn tool_call(tool: &str, input: &str) -> String {
    let detail = serde_json::from_str::<Value>(input)
        .ok()
        .and_then(|input| {
            TELLING_FIELDS
                .iter()
                .find_map(|field| input.get(field)?.as_str().map(str::to_owned))
        })
        .unwrap_or_else(|| input.to_owned());
    format!("• {tool} {}", one_line(&detail))
}

/// One line on a tool's result.
pub(crate) fn tool_result(output: &str, failed: bool) -> String {
    let mark = if failed { "✗" } else { "✓" };
    let first = output
        .lines()
        .find(|line| !line.trim().is_empty())
        .unwrap_or("");
    format!("  {mark} {}", one_line(first))
}

/// A permission request, and the question to answer it.
pub(crate) fn prompt(prompt: &PermissionPrompt) -> String {
    let tool = prompt.display_name.as_deref().unwrap_or(&prompt.tool);
    let mut text = format!("Claude wants to use {tool}");
    if let Some(description) = prompt.description.as_deref().filter(|d| !d.is_empty()) {
        text.push_str(": ");
        text.push_str(&one_line(description));
    }
    text.push('\n');
    text.push_str("  ");
    text.push_str(&tool_call(&prompt.tool, &prompt.input));
    if let Some(reason) = prompt.reason.as_deref().filter(|r| !r.is_empty()) {
        text.push_str("\n  ");
        text.push_str(&one_line(reason));
    }
    text
}

/// A message the user wrote, quoted.
pub(crate) fn user_message(text: &str) -> String {
    text.lines()
        .map(|line| format!("> {line}"))
        .collect::<Vec<_>>()
        .join("\n")
}

/// `text` on one line, cut at [`LINE_LENGTH`] characters.
fn one_line(text: &str) -> String {
    let flat = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if flat.chars().count() <= LINE_LENGTH {
        return flat;
    }
    let cut: String = flat.chars().take(LINE_LENGTH - 1).collect();
    format!("{cut}…")
}

#[cfg(test)]
mod tests {
    use concierge_client::{TaskInfo, TaskStatus};
    use concierge_core::{AccessLevel, ApprovalMode};

    use super::{ago, task_table, tool_call, tool_result, user_message};

    #[test]
    fn a_tool_call_shows_the_field_that_says_what_it_does() {
        assert_eq!(
            tool_call("Write", r#"{"file_path":"/home/a/note.md","content":"…"}"#),
            "• Write /home/a/note.md"
        );
        assert_eq!(
            tool_call("Bash", r#"{"command":"ls\n-la","description":"list"}"#),
            "• Bash ls -la"
        );
        assert_eq!(
            tool_call("mcp__x__y", r#"{"n":1}"#),
            r#"• mcp__x__y {"n":1}"#
        );
    }

    #[test]
    fn a_tool_result_shows_its_first_line_and_whether_it_failed() {
        assert_eq!(
            tool_result("\nwrote 3 lines\nmore", false),
            "  ✓ wrote 3 lines"
        );
        assert_eq!(tool_result("denied", true), "  ✗ denied");
        assert!(tool_result(&"x".repeat(300), false).chars().count() < 110);
    }

    #[test]
    fn the_task_table_has_one_line_per_task() {
        let task = TaskInfo {
            id: "0190f0e2-6c1e-7b1a-9f00-000000000001".parse().unwrap(),
            title: Some("Tidy the invoices".to_owned()),
            archived: true,
            access: AccessLevel::FullAccess,
            approval_mode: ApprovalMode::Auto,
            status: TaskStatus::AwaitingApproval,
            created: 0,
            last_activity: 1_000,
        };

        let table = task_table(&[task], 1_000 + 3 * 60_000);

        assert_eq!(
            table,
            "0190f0e2-6c1e-7b1a-9f00-000000000001  needs approval, archived  auto    3m ago  Tidy the invoices\n"
        );
    }

    #[test]
    fn ages_read_in_the_largest_whole_unit() {
        assert_eq!(ago(30_000), "just now");
        assert_eq!(ago(59 * 60_000), "59m ago");
        assert_eq!(ago(2 * 3_600_000), "2h ago");
        assert_eq!(ago(3 * 86_400_000), "3d ago");
    }

    #[test]
    fn a_users_message_is_quoted_line_by_line() {
        assert_eq!(user_message("one\ntwo"), "> one\n> two");
    }
}
