//! The timeline's words (phase 8, Builder B): each row kind's, the cards',
//! every `TurnFailure`'s sentence and recoveries, each `SessionNotice`,
//! durations ("Thought for 12s") and the rate limit's countdown ("Resets in
//! 1:42:10"), from `ensemblr_ui::clock::now_ms`. One arm per code (ADR
//! 0115).

use ensemblr_core::HarnessId;
use ensemblr_core::permission::{ApprovalAnswer, AskReason};
use ensemblr_core::timeline::{SessionNotice, TurnFailure};

use crate::model::chat::failure::Recovery;
use crate::strings::sidebar::harness;

/// A thinking block still being written.
pub(crate) const THINKING: &str = "Thinking";
/// The working row, while the turn writes its answer.
pub(crate) const WRITING: &str = "Writing";
/// The working row, while a call's input is being written.
pub(crate) const PREPARING: &str = "Preparing a tool call";
/// The working row, while a call of its kind runs.
pub(crate) const RUNNING_COMMAND: &str = "Running a command";
/// See [`RUNNING_COMMAND`].
pub(crate) const READING: &str = "Reading";
/// See [`RUNNING_COMMAND`].
pub(crate) const EDITING: &str = "Editing";
/// See [`RUNNING_COMMAND`].
pub(crate) const SEARCHING: &str = "Searching";
/// See [`RUNNING_COMMAND`].
pub(crate) const ON_THE_WEB: &str = "Searching the web";
/// See [`RUNNING_COMMAND`].
pub(crate) const SUBAGENT_AT_WORK: &str = "A Subagent is at work";
/// The working row, when nothing says more.
pub(crate) const WORKING: &str = "Working";

/// The working row, while an MCP server's tool runs.
pub(crate) fn using(server: &str) -> String {
    format!("Using {server}")
}

/// A settled turn's Checkpoint, under what it changed.
pub(crate) const CHECKPOINT: &str = "Checkpoint before this turn";

/// Under a clamped prompt.
pub(crate) const SHOW_MORE: &str = "Show more";
/// Under an unclamped long prompt.
pub(crate) const SHOW_LESS: &str = "Show less";
/// A prompt's menu item and button.
pub(crate) const BRANCH: &str = "Branch from here";
/// The right click menu's items.
pub(crate) const COPY: &str = "Copy";
pub(crate) const SELECT_ALL: &str = "Select All";
/// Under a prompt sent into a running turn.
pub(crate) const STEERED: &str = "Sent while the agent worked";
/// Under a prompt the daemon hasn't recorded yet.
pub(crate) const SENDING: &str = "Sending…";
/// Under answer text the turn was stopped in.
pub(crate) const CUT_OFF: &str = "Stopped before it finished.";
/// In a tool call's duration slot when it never got a result.
pub(crate) const STOPPED: &str = "Stopped";
/// The parts of an expanded tool call.
pub(crate) const INPUT: &str = "Input";
pub(crate) const OUTPUT: &str = "Output";
/// A tool's output the daemon cut.
pub(crate) const TRUNCATED: &str = "The tool's output was cut at 16 KB.";
/// An output longer than the row shows.
pub(crate) const SHOWN_FIRST: &str = "Showing the first 2 KB.";
/// A Subagent's result, when its card is open.
pub(crate) const RESULT: &str = "Result";
/// An open Subagent card with nothing to show yet.
pub(crate) const NOTHING_YET: &str = "Nothing to show yet.";
/// An open Subagent card that was stopped before it reported.
pub(crate) const STOPPED_EARLY: &str = "Stopped before it reported anything.";
/// The task list's title.
pub(crate) const TASKS: &str = "Tasks";
/// A permission request that waits.
pub(crate) const WAITING: &str = "Waiting for you";
/// Questions that wait.
pub(crate) const WAITING_ANSWER: &str = "Waiting for your answer";
/// A permission request the Harness withdrew.
pub(crate) const WITHDRAWN: &str = "Withdrawn";
/// Questions the user declined.
pub(crate) const DECLINED: &str = "Declined to answer";
/// A Question left unanswered.
pub(crate) const NO_ANSWER: &str = "No answer";
/// An interrupted turn, as a notice.
pub(crate) const YOU_STOPPED: &str = "You stopped the turn";
/// The older entries' place, to a screen reader.
pub(crate) const LOADING_OLDER: &str = "Loading older entries";
/// The timeline, to a screen reader.
pub(crate) const TIMELINE: &str = "Timeline";

/// How long something took, `ms` milliseconds: "0.4s", "12s", "1m 12s",
/// "1h 2m". Never negative.
pub(crate) fn duration(ms: i64) -> String {
    let ms = ms.max(0);
    let secs = ms / 1_000;
    match secs {
        0 if ms < 100 => "<0.1s".to_owned(),
        0..=9 => format!("{}.{}s", secs, ms % 1_000 / 100),
        10..=59 => format!("{secs}s"),
        60..=3_599 => format!("{}m {}s", secs / 60, secs % 60),
        _ => format!("{}h {}m", secs / 3_600, secs % 3_600 / 60),
    }
}

/// A sealed thinking block's line.
pub(crate) fn thought_for(ms: i64) -> String {
    format!("Thought for {}", duration(ms))
}

/// The countdown to `resets_at` from `now`, both in milliseconds since the
/// epoch: "1:42:10", or "4:05" under an hour; "0:00" once it passed.
pub(crate) fn countdown(resets_at: i64, now: i64) -> String {
    let left = (resets_at - now).max(0) / 1_000;
    let (hours, minutes, seconds) = (left / 3_600, left % 3_600 / 60, left % 60);
    if hours > 0 {
        format!("{hours}:{minutes:02}:{seconds:02}")
    } else {
        format!("{minutes}:{seconds:02}")
    }
}

/// How many steps a Subagent took.
pub(crate) fn steps(count: usize) -> String {
    match count {
        1 => "1 step".to_owned(),
        count => format!("{count} steps"),
    }
}

/// How far a task list got.
pub(crate) fn tasks_done(done: usize, of: usize) -> String {
    format!("{done} of {of} done")
}

/// How the user answered a permission request.
pub(crate) const fn answered(answer: ApprovalAnswer) -> &'static str {
    match answer {
        ApprovalAnswer::Allow => "Allowed",
        ApprovalAnswer::AllowForSession => "Allowed for this session",
        ApprovalAnswer::Deny => "Denied",
    }
}

/// What a notice says.
pub(crate) const fn notice(notice: SessionNotice) -> &'static str {
    match notice {
        SessionNotice::Compacted => "Context compacted",
        SessionNotice::SteerQueued => "Your message waits in the queue: the turn couldn't take it",
        SessionNotice::PlanSubmitted => "Plan submitted for your review",
        SessionNotice::CheckpointFailed { .. } => {
            "This turn has no checkpoint: it couldn't be recorded"
        }
        SessionNotice::CheckpointRestored { .. } => "Files restored to an earlier checkpoint",
        SessionNotice::LinkedDirectoriesApplied => "Linked directories updated",
        SessionNotice::ModesChanged { modes } => match (modes.plan, modes.afk) {
            (true, _) => "Plan Mode on",
            (false, true) => "AFK on",
            (false, false) => "Plan Mode and AFK off",
        },
    }
}

/// The Session's Harness by name, once its summary came.
fn agent_name(agent: Option<HarnessId>) -> &'static str {
    agent.map_or("The agent", harness)
}

/// A failed turn's sentence, `agent` the Session's Harness when known.
pub(crate) fn failure(failure: TurnFailure, agent: Option<HarnessId>) -> String {
    let agent = agent_name(agent);
    match failure {
        TurnFailure::RateLimit { .. } => format!("{agent} hit its plan's rate limit."),
        TurnFailure::Billing => "The provider account can't pay for this turn.".to_owned(),
        TurnFailure::Refusal => "The model declined to answer.".to_owned(),
        TurnFailure::Crash { exit: Some(status) } => {
            format!("{agent} stopped: its process exited with status {status}.")
        }
        TurnFailure::Crash { exit: None } => {
            format!("{agent} stopped: its process was killed.")
        }
        TurnFailure::Disconnected => format!("{agent} lost its connection to the provider."),
        TurnFailure::NotSignedIn => format!("{agent} isn't signed in."),
        TurnFailure::Interrupted => YOU_STOPPED.to_owned(),
        TurnFailure::Other => "The turn failed.".to_owned(),
    }
}

/// Around a rate limit's countdown: "It resets in 1:42:10."
pub(crate) const RESETS_IN: (&str, &str) = ("It resets in ", ".");

/// What the line under a failure's sentence says, in parts: the text
/// before a command, the command (set in mono), and the text after it. A
/// rate limit with a known reset has its countdown instead (`RESETS_IN`).
pub(crate) fn failure_next(
    failure: TurnFailure,
    agent: Option<HarnessId>,
) -> Option<(String, Option<&'static str>, &'static str)> {
    let plain = |text: &str| Some((text.to_owned(), None, ""));
    match failure {
        TurnFailure::RateLimit { resets_at: Some(_) } | TurnFailure::Interrupted => None,
        TurnFailure::RateLimit { resets_at: None } => {
            plain("It didn't say when the limit resets. Check the plan and billing.")
        }
        TurnFailure::Billing => plain("Check the plan and billing, then continue."),
        TurnFailure::Refusal => plain("Change the prompt and send it again."),
        TurnFailure::Crash { .. } | TurnFailure::Disconnected | TurnFailure::Other => {
            plain("Retry sends the prompt again.")
        }
        TurnFailure::NotSignedIn => match agent.and_then(sign_in) {
            Some(command) => Some((
                "Run ".to_owned(),
                Some(command),
                " in a terminal, then retry.",
            )),
            None => plain("Sign the agent in, then retry."),
        },
    }
}

/// The command that signs `agent` in.
const fn sign_in(agent: HarnessId) -> Option<&'static str> {
    match agent {
        HarnessId::ClaudeCode => Some("claude auth login"),
        HarnessId::Codex => Some("codex login"),
        HarnessId::Pi => Some("pi, then /login"),
        HarnessId::Fake => None,
    }
}

/// A recovery's button.
pub(crate) const fn recovery(recovery: Recovery) -> &'static str {
    match recovery {
        Recovery::Continue => "Continue",
        Recovery::Retry => "Retry",
        Recovery::EditPrompt => "Edit prompt",
        Recovery::ChangePermissionMode => "Change permission mode",
    }
}

/// A tool call refused because the Workspace is Read only.
pub(crate) fn refused(tool: &str) -> String {
    format!("{tool} was refused: this workspace is Read only.")
}

/// The empty tab's first line.
pub(crate) fn new_chat(agent: HarnessId) -> String {
    format!("New chat with {}", harness(agent))
}

/// The empty tab's second line, before the branch it works on.
pub(crate) const WORKS_ON: &str = "It works on";

/// The empty tab when no Harness can take a message.
pub(crate) const NO_AGENT: &str = "No agent is ready: install one and sign in.";

/// The approval card's title.
pub(crate) fn wants_to_use(agent: Option<HarnessId>, tool: &str) -> String {
    format!("{} wants to use {tool}", agent_name(agent))
}

/// Why the user is asked.
pub(crate) const fn why(reason: AskReason) -> &'static str {
    match reason {
        AskReason::ApprovalRequired => "This workspace asks before a tool writes.",
        AskReason::OutsideWorkspace => "It would write outside the workspace.",
    }
}

/// Which of the waiting requests or Questions shows: "1 of 3".
pub(crate) fn position(index: usize, of: usize) -> String {
    format!("{} of {of}", index + 1)
}

/// The approval card's buttons.
pub(crate) const ALLOW: &str = "Allow";
pub(crate) const ALLOW_FOR_SESSION: &str = "Allow for this session";
pub(crate) const DENY: &str = "Deny";

/// The question card's title with one Question.
pub(crate) fn has_a_question(agent: Option<HarnessId>) -> String {
    format!("{} has a question", agent_name(agent))
}

/// Under a Question that takes several options.
pub(crate) const PICK_SEVERAL: &str = "Pick as many as you like";
/// The field under the options.
pub(crate) const SOMETHING_ELSE: &str = "Something else…";
/// The note's field.
pub(crate) fn note_for(agent: Option<HarnessId>) -> String {
    match agent {
        Some(agent) => format!("A note for {}…", harness(agent)),
        None => "A note for the agent…".to_owned(),
    }
}
/// Opens the note.
pub(crate) const ADD_NOTE: &str = "Add a note";
/// The question card's buttons.
pub(crate) const DECLINE: &str = "Decline";
pub(crate) const BACK: &str = "Back";
/// The last step's tab.
pub(crate) const REVIEW: &str = "Review";
/// After a first Esc.
pub(crate) const ESC_AGAIN: &str = "Press Esc again to decline";
/// The answers didn't reach the agent.
pub(crate) const NOT_SENT: &str = "Couldn't send your answers. Try again.";

/// What the button that goes on says.
pub(crate) const fn next(step: Next) -> &'static str {
    match step {
        Next::Question => "Next",
        Next::Review => "Review",
        Next::SendOne => "Send answer",
        Next::SendAll => "Send answers",
    }
}

/// Where the question card's button goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Next {
    /// The next Question.
    Question,
    /// The review of every answer.
    Review,
    /// Sends the one Question's answer.
    SendOne,
    /// Sends every answer, from the review.
    SendAll,
}

/// The review's progress: "2 of 3 answered", or every one.
pub(crate) fn answered_count(answered: usize, of: usize) -> String {
    if answered == of {
        "All answered".to_owned()
    } else {
        format!("{answered} of {of} answered")
    }
}

/// The two key hints under a Question: how to choose, and where Enter goes.
pub(crate) fn choose_hint(choices: usize, several: bool) -> (String, &'static str) {
    let keys = format!("↑↓ 1-{}", choices.min(9));
    (keys, if several { "toggle" } else { "choose" })
}

/// What Enter does, in a key hint.
pub(crate) const fn enter_hint(step: Next) -> &'static str {
    match step {
        Next::Question => "next",
        Next::Review => "review",
        Next::SendOne | Next::SendAll => "send",
    }
}

#[cfg(test)]
mod tests {
    use ensemblr_core::HarnessId;
    use ensemblr_core::timeline::TurnFailure;
    use ensemblr_ui::snapshots::FROZEN_AT;

    use super::{countdown, duration, failure, failure_next, thought_for};

    #[test]
    fn durations_read_in_the_largest_two_units() {
        assert_eq!(duration(0), "<0.1s");
        assert_eq!(duration(90), "<0.1s");
        assert_eq!(duration(380), "0.3s");
        assert_eq!(duration(9_960), "9.9s");
        assert_eq!(duration(14_200), "14s");
        assert_eq!(duration(72_000), "1m 12s");
        assert_eq!(duration(3_720_000), "1h 2m");
        assert_eq!(duration(-5), "<0.1s");
        assert_eq!(thought_for(12_400), "Thought for 12s");
    }

    #[test]
    fn the_countdown_reads_from_the_frozen_clock() {
        let now = i64::try_from(FROZEN_AT).unwrap();
        let in_ms = |hours: i64, minutes: i64, seconds: i64| {
            now + ((hours * 60 + minutes) * 60 + seconds) * 1_000
        };
        assert_eq!(countdown(in_ms(1, 42, 10), now), "1:42:10");
        assert_eq!(countdown(in_ms(0, 4, 5), now), "4:05");
        assert_eq!(countdown(in_ms(0, 0, 9), now), "0:09");
        assert_eq!(countdown(now - 1_000, now), "0:00");
        // A second later, a second less.
        assert_eq!(countdown(in_ms(1, 42, 10), now + 1_000), "1:42:09");
    }

    #[test]
    fn a_rate_limit_counts_down_or_says_it_didnt_say_when() {
        let limit = TurnFailure::RateLimit { resets_at: Some(1) };
        assert_eq!(failure_next(limit, Some(HarnessId::ClaudeCode)), None);
        let unknown = failure_next(
            TurnFailure::RateLimit { resets_at: None },
            Some(HarnessId::ClaudeCode),
        );
        assert!(unknown.is_some_and(|(text, ..)| text.contains("didn't say")));
    }

    #[test]
    fn signed_out_names_the_command_and_a_stop_says_nothing_more() {
        assert_eq!(
            failure_next(TurnFailure::NotSignedIn, Some(HarnessId::Codex)),
            Some((
                "Run ".to_owned(),
                Some("codex login"),
                " in a terminal, then retry."
            ))
        );
        assert_eq!(
            failure_next(TurnFailure::Interrupted, Some(HarnessId::Codex)),
            None
        );
        assert_eq!(
            failure(TurnFailure::Crash { exit: Some(101) }, Some(HarnessId::Pi)),
            "Pi stopped: its process exited with status 101."
        );
        assert_eq!(
            failure(TurnFailure::NotSignedIn, None),
            "The agent isn't signed in."
        );
    }
}
