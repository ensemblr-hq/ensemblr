//! Claude Code's activity capabilities and background control replies.

use ensemblr_harness::{
    BackgroundOutput, CliVersion, GoalCapability, SessionCapabilities, SessionError, plain_text,
};
use serde::Deserialize;
use serde_json::Value;

/// The installed CLI confirms these activity controls. The SDK does not date their introduction.
const ACTIVITY_VERSION: CliVersion = CliVersion::new(2, 1, 332);

/// The oldest release with a recorded successful `stop_task` request.
const STOP_VERSION: CliVersion = CliVersion::new(2, 1, 296);

/// The release whose `background_tasks` answer for one call was recorded live.
const MOVE_VERSION: CliVersion = CliVersion::new(2, 1, 358);

/// Reports background controls confirmed for this CLI version. The command
/// catalog determines whether /goal is available in the actual Session.
pub(super) fn support(version: Option<CliVersion>) -> SessionCapabilities {
    let activity = version.is_some_and(|version| version >= ACTIVITY_VERSION);
    SessionCapabilities {
        goal_budget: false,
        goal: GoalCapability::None,
        stop_background: version.is_some_and(|version| version >= STOP_VERSION),
        move_to_background: version.is_some_and(|version| version >= MOVE_VERSION),
        read_output: activity,
        interrupt_spares_background: activity,
    }
}

/// Resolves stop for a vanished task as done and preserves other failures.
pub(super) fn stop_result(
    id: &str,
    reply: Result<Value, SessionError>,
) -> Result<(), SessionError> {
    match reply {
        Err(SessionError::Refused(message)) if task_gone(id, &message) => Ok(()),
        other => other.map(drop),
    }
}

/// Recognizes Claude Code's absent and terminal-task errors for this exact id.
fn task_gone(id: &str, message: &str) -> bool {
    if let Some(suffix) = message.strip_prefix(&format!("No task found with ID: {id}")) {
        return suffix.is_empty() || suffix.starts_with(". ");
    }
    matches!(
        message
            .strip_prefix(&format!("Task {id} is not running (status: "))
            .and_then(|status| status.strip_suffix(')')),
        Some("completed" | "failed" | "killed" | "stopped")
    )
}

#[derive(Deserialize)]
struct MoveReply {
    backgrounded: bool,
}

/// Decodes whether Claude Code found the call in the foreground and moved it.
///
/// # Errors
///
/// Returns the failed `reply`, or a refusal if a success says neither.
pub(super) fn moved(reply: Result<Value, SessionError>) -> Result<bool, SessionError> {
    serde_json::from_value(reply?)
        .map(|wire: MoveReply| wire.backgrounded)
        .map_err(|error| SessionError::Refused(format!("Invalid background reply: {error}")))
}

#[derive(Deserialize)]
struct OutputReply {
    output: String,
    total_bytes: u64,
    truncated: bool,
}

/// Decodes the control reply as a plain-text tail, retaining the original size.
///
/// # Errors
///
/// Returns a refusal if the CLI's success payload lacks the required fields.
pub(super) fn output(reply: Result<Value, SessionError>) -> Result<BackgroundOutput, SessionError> {
    let wire: OutputReply = serde_json::from_value(reply?)
        .map_err(|error| SessionError::Refused(format!("Invalid task output reply: {error}")))?;
    Ok(BackgroundOutput {
        text: plain_text(&wire.output),
        total_bytes: wire.total_bytes,
        truncated: wire.truncated,
    })
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    /// The known CLI releases enable each operation at its own boundary.
    #[test]
    fn stop_precedes_the_output_and_interrupt_capabilities() {
        for (version, expected) in [
            (None, (false, false, false, false)),
            (
                Some(CliVersion::new(2, 1, 295)),
                (false, false, false, false),
            ),
            (
                Some(CliVersion::new(2, 1, 296)),
                (true, false, false, false),
            ),
            (
                Some(CliVersion::new(2, 1, 331)),
                (true, false, false, false),
            ),
            (Some(CliVersion::new(2, 1, 332)), (true, true, true, false)),
            (Some(CliVersion::new(2, 1, 357)), (true, true, true, false)),
            (Some(CliVersion::new(2, 1, 358)), (true, true, true, true)),
            (Some(CliVersion::new(2, 2, 0)), (true, true, true, true)),
        ] {
            let support = support(version);
            assert_eq!(
                (
                    support.stop_background,
                    support.read_output,
                    support.interrupt_spares_background,
                    support.move_to_background
                ),
                expected,
            );
            assert_eq!(support.goal, GoalCapability::None);
        }
    }

    /// A move says whether it matched, and a reply that says neither is a refusal.
    #[test]
    fn a_move_reports_whether_it_found_the_call() {
        assert!(moved(Ok(json!({"backgrounded": true}))).unwrap());
        assert!(!moved(Ok(json!({"backgrounded": false}))).unwrap());
        assert!(matches!(
            moved(Ok(json!({}))),
            Err(SessionError::Refused(_))
        ));
        assert!(matches!(
            moved(Err(SessionError::Exited)),
            Err(SessionError::Exited)
        ));
    }

    /// A stop after completion succeeds. Unrelated refusals still reach the caller.
    #[test]
    fn stopping_a_gone_task_is_done() {
        assert!(stop_result("b123", Ok(json!({}))).is_ok());
        for message in [
            "No task found with ID: b123",
            "No task found with ID: b123. Running teammates: test.",
            "Task b123 is not running (status: completed)",
        ] {
            assert!(stop_result("b123", Err(SessionError::Refused(message.into()))).is_ok());
        }
        for message in [
            "No task found with ID: b1234",
            "Task b123 is not running (status: paused)",
            "stop_task is not supported in this context",
        ] {
            assert!(matches!(
                stop_result("b123", Err(SessionError::Refused(message.into()))),
                Err(SessionError::Refused(reason)) if reason == message
            ));
        }
    }

    /// A finished task can still have a tail, while a removed output file reads as empty.
    #[test]
    fn ended_tasks_can_return_a_retained_or_empty_tail() {
        assert_eq!(
            output(Ok(json!({"output": "\u{1b}[31mready\u{1b}[0m\n\u{1b}]0;title\u{7}[exited]\n", "total_bytes": 9000, "truncated": true}))).unwrap(),
            BackgroundOutput {
                text: "ready\n[exited]\n".into(),
                total_bytes: 9000,
                truncated: true,
            },
        );
        assert_eq!(
            output(Ok(
                json!({"output": "", "total_bytes": 0, "truncated": false})
            ))
            .unwrap(),
            BackgroundOutput::default(),
        );
        assert!(matches!(
            output(Ok(json!({}))),
            Err(SessionError::Refused(_))
        ));
        let missing = "get_task_output: no shell or Monitor task with that task_id in this session";
        assert!(matches!(
            output(Err(SessionError::Refused(missing.into()))),
            Err(SessionError::Refused(reason)) if reason == missing
        ));
    }
}
