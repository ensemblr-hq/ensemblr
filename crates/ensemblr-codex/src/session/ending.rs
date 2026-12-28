//! How a start fails when Codex refuses the thread or its process ends.

use ensemblr_harness::{Exit, Session, SessionError, StartError};

use super::{CodexSession, Step};

/// How a refused `thread/start`, `thread/resume` or `thread/fork` fails
/// the start: only Codex's answer that it has no such thread, for one it
/// `reopens`, is a missing session, which [`thread_not_found`] tells
/// apart. Anything else, a bad configuration say, fails the start with
/// Codex's message, so nothing reads it as leave to start the Task's
/// conversation over.
pub(super) fn thread_refused(reopens: bool, error: SessionError) -> Step {
    match error {
        SessionError::Refused(why) if reopens && says_not_found(&why) => Step::Exited(Some(why)),
        error => error.into(),
    }
}

/// Codex 0.163's word for a thread it has no rollout of.
const NOT_FOUND: &str = "no rollout found for thread id";

/// Whether `why` is Codex saying it has no rollout of the thread.
fn says_not_found(why: &str) -> bool {
    why.contains(NOT_FOUND)
}

/// Whether `error` is Codex saying it has no thread to resume, rather than
/// failing to start for another reason. Only then may a Task start a new
/// thread in its place.
#[must_use]
pub fn thread_not_found(error: &StartError) -> bool {
    match error {
        StartError::Exited { stderr, .. } => stderr.lines().last().is_some_and(says_not_found),
        _ => false,
    }
}

/// The start error for a process that ended, or is ended now, before the
/// session started; `why` is Codex's own word for it, which goes last so
/// the error's summary quotes it.
pub(super) async fn exited(mut session: CodexSession, why: Option<String>) -> StartError {
    match session.stop().await {
        Ok(Exit { code, stderr }) => exited_with(code, stderr, why),
        Err(error) => StartError::Handshake(error),
    }
}

/// [`StartError::Exited`] with Codex's own word last, if it gave one.
pub(super) fn exited_with(
    code: Option<i32>,
    mut stderr: String,
    why: Option<String>,
) -> StartError {
    if let Some(why) = why {
        if !stderr.is_empty() && !stderr.ends_with('\n') {
            stderr.push('\n');
        }
        stderr.push_str(&why);
    }
    StartError::Exited { code, stderr }
}
