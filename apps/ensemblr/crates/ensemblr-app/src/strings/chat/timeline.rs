//! The timeline's words (phase 8, Builder B): each row kind's, the cards',
//! every `TurnFailure`'s sentence and recoveries, each `SessionNotice`,
//! durations ("Thought for 12s") and the rate limit's countdown ("Resets in
//! 1:42:10"), from `ensemblr_ui::clock::now_ms`. One arm per code (ADR
//! 0115).

use ensemblr_core::HarnessId;
use ensemblr_core::failure::{CancelledBy, ConnectorTrouble, Limit, WarningSource};
use ensemblr_core::harness_activity::{BackgroundKind, BackgroundOutcome};
use ensemblr_core::modes::SessionModes;
use ensemblr_core::permission::{ApprovalAnswer, AskReason, RefuseReason};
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

/// Why a test run failed.
pub(crate) fn tests_failed(failed: usize) -> String {
    if failed == 1 {
        "1 test failed".to_owned()
    } else {
        format!("{failed} tests failed")
    }
}

/// A settled turn's Checkpoint, under what it changed.
pub(crate) const CHECKPOINT: &str = "Checkpoint before this turn";

/// A prompt's menu item and button.
pub(crate) const BRANCH: &str = "Branch from Here";
/// The right click menu's items.
pub(crate) const COPY: &str = "Copy";
pub(crate) const SELECT_ALL: &str = "Select All";
/// Under a prompt sent into a running turn.
pub(crate) const STEERED: &str = "Sent while the agent worked";
/// An open Subagent card with nothing to show yet.
pub(crate) const NOTHING_YET: &str = "No result yet.";
/// An open Subagent card that was stopped before it reported.
pub(crate) const STOPPED_EARLY: &str = "Stopped before it reported anything.";
/// Questions that wait.
pub(crate) const WAITING_ANSWER: &str = "Waiting for your answer";
/// A permission request the Harness withdrew.
pub(crate) const WITHDRAWN: &str = "Withdrawn";
/// `n` and `noun`, plural unless there is one.
fn counted(n: usize, noun: &str) -> String {
    if n == 1 {
        format!("1 {noun}")
    } else {
        format!("{n} {noun}s")
    }
}

/// The head of a panel of `total` Questions of which `answered` got an
/// answer: "You answered 3 questions", "You answered 2 of 3 questions", or
/// "You left 2 questions unanswered".
pub(crate) fn answered_questions(answered: usize, total: usize) -> String {
    if answered == 0 {
        format!("You left {} unanswered", counted(total, "question"))
    } else if answered == total {
        format!("You answered {}", counted(total, "question"))
    } else {
        format!("You answered {answered} of {}", counted(total, "question"))
    }
}

/// The head of a panel of `total` Questions the user dismissed.
pub(crate) fn dismissed_questions(total: usize) -> String {
    format!("You dismissed {}", counted(total, "question"))
}

/// The head of a panel of `total` Questions the agent withdrew.
pub(crate) fn withdrawn_questions(total: usize) -> String {
    format!("{} withdrawn", counted(total, "question"))
}
/// A Question left unanswered.
pub(crate) const NO_ANSWER: &str = "No answer";
/// An interrupted turn, as a notice.
pub(crate) const YOU_STOPPED: &str = "You stopped the turn";
/// The timeline, to a screen reader.
pub(crate) const TIMELINE: &str = "Timeline";

/// How the user answered a permission request.
pub(crate) const fn answered(answer: ApprovalAnswer) -> &'static str {
    match answer {
        ApprovalAnswer::Allow => "Allowed",
        ApprovalAnswer::AllowForSession => "Allowed for this Session",
        ApprovalAnswer::Deny => "Denied",
    }
}

/// What a notice says.
pub(crate) const fn notice(notice: &SessionNotice) -> &'static str {
    match notice {
        SessionNotice::Compacted => "Context compacted",
        SessionNotice::GoalSet { .. }
        | SessionNotice::GoalCleared
        | SessionNotice::GoalReached
        | SessionNotice::GoalPaused
        | SessionNotice::GoalResumed
        | SessionNotice::CompactionFailed
        | SessionNotice::ConnectorDown { .. }
        | SessionNotice::HarnessWarning { .. } => "",
        SessionNotice::SteerQueued => "Your message waits in the queue: the turn couldn't take it",
        SessionNotice::PlanSubmitted => "Plan submitted for your review",
        SessionNotice::CheckpointFailed { .. } => {
            "This turn has no checkpoint: it couldn't be recorded"
        }
        SessionNotice::CheckpointRestored { .. } => "Files restored to an earlier checkpoint",
        SessionNotice::LinkedDirectoriesApplied => "Linked directories updated",
        SessionNotice::ModesChanged { modes, before } => mode_change(*modes, *before),
    }
}

/// What a notice that names something says: Compaction failed, a Connector
/// down and a Harness warning. `None` for any other notice, which
/// [`notice`] words.
pub(crate) fn named_notice(notice: &SessionNotice) -> Option<String> {
    match notice {
        SessionNotice::CompactionFailed => Some("Compacting the conversation failed".to_owned()),
        SessionNotice::ConnectorDown {
            name,
            trouble: ConnectorTrouble::Failed,
        } => Some(format!("The {name} Connector failed to start")),
        SessionNotice::ConnectorDown {
            name,
            trouble: ConnectorTrouble::NeedsSignIn,
        } => Some(format!("The {name} Connector needs you to sign in")),
        SessionNotice::HarnessWarning { source, name } => {
            let what = match source {
                WarningSource::Hook => "A hook reported a problem",
                WarningSource::Extension => "An extension reported a problem",
                WarningSource::Config => "Configuration warning",
                WarningSource::Harness => "The agent warned",
            };
            Some(match name {
                Some(name) => format!("{what}: {name}"),
                None => what.to_owned(),
            })
        }
        _ => None,
    }
}

/// The one notice for two or more Connectors down in a turn: `sign_in` of
/// them need the user to sign in and `failed` of them failed to start.
pub(crate) fn connectors_down(sign_in: usize, failed: usize) -> String {
    let needs = if sign_in == 1 { "needs" } else { "need" };
    match (sign_in, failed) {
        (0, failed) => format!("{failed} Connectors failed to start"),
        (sign_in, 0) => format!("{sign_in} Connectors need you to sign in"),
        (sign_in, failed) => format!(
            "{} Connectors are down: {sign_in} {needs} you to sign in, {failed} failed to start",
            sign_in + failed
        ),
    }
}

/// One Connector's line in the Details of [`connectors_down`]: its `name`,
/// and its `trouble` when the notice counts both kinds.
pub(crate) fn connector_down_line(name: &str, trouble: Option<ConnectorTrouble>) -> String {
    match trouble {
        Some(ConnectorTrouble::NeedsSignIn) => format!("{name} (needs you to sign in)"),
        Some(ConnectorTrouble::Failed) => format!("{name} (failed to start)"),
        None => name.to_owned(),
    }
}

/// A `line` of what the Harness said about a Connector, set under its name
/// in the Details of [`connectors_down`].
pub(crate) fn connector_said_line(line: &str) -> String {
    format!("  {line}")
}

/// What a goal notice says; `None` for any other notice.
pub(crate) fn goal_notice(notice: &SessionNotice) -> Option<String> {
    match notice {
        SessionNotice::GoalSet { objective } => Some(format!("Goal set: {objective}")),
        SessionNotice::GoalCleared => Some("Goal cleared".to_owned()),
        SessionNotice::GoalReached => Some("Goal reached".to_owned()),
        SessionNotice::GoalPaused => Some("Goal paused".to_owned()),
        SessionNotice::GoalResumed => Some("Goal resumed".to_owned()),
        _ => None,
    }
}

/// What a kind of background work is called, lowercase.
pub(crate) fn background_kind(kind: &BackgroundKind) -> String {
    match kind {
        BackgroundKind::Subagent => "sub-agent".to_owned(),
        BackgroundKind::Shell => "shell command".to_owned(),
        BackgroundKind::Monitor => "monitor".to_owned(),
        BackgroundKind::Workflow => "workflow".to_owned(),
        BackgroundKind::McpTask => "MCP task".to_owned(),
        BackgroundKind::Other(name) => format!("task ({name})"),
    }
}

/// The line of background work that started.
pub(crate) fn background_started(kind: &BackgroundKind) -> String {
    let article = match kind {
        BackgroundKind::McpTask => "an",
        _ => "a",
    };
    format!("Started {article} {}", background_kind(kind))
}

/// Returns the timeline wording for a background outcome.
pub(crate) fn background_outcome(outcome: &BackgroundOutcome) -> String {
    match outcome {
        BackgroundOutcome::Completed => "completed".to_owned(),
        BackgroundOutcome::Stopped => "stopped".to_owned(),
        BackgroundOutcome::Failed => "failed".to_owned(),
        BackgroundOutcome::Other(code) if matches!(code.as_str(), "replaced" | "was replaced") => {
            "was replaced".to_owned()
        }
        BackgroundOutcome::Other(word) => word.clone(),
    }
}

/// The line of background work that ended: its kind and outcome.
pub(crate) fn background_ended(kind: &BackgroundKind, outcome: &BackgroundOutcome) -> String {
    format!(
        "The {} {}",
        background_kind(kind),
        background_outcome(outcome)
    )
}

/// What a command's output is headed when the Harness names no command.
pub(crate) const COMMAND_OUTPUT: &str = "Command output";

/// A mode divider: what the change turned on, and the other mode only
/// when this change turned it off (they exclude each other). An entry
/// with no `before` reads both off.
const fn mode_change(now: SessionModes, before: SessionModes) -> &'static str {
    let (now, before) = (now.normalized(), before.normalized());
    match (now.plan, now.afk, before.plan, before.afk) {
        (true, _, _, true) => "Switched to Plan Mode · AFK off",
        (true, ..) => "Switched to Plan Mode",
        (false, true, true, _) => "Switched to AFK · Plan Mode off",
        (false, true, ..) => "Switched to AFK",
        (false, false, true, _) => "Plan Mode off",
        (false, false, false, true) => "AFK off",
        (false, false, false, false) => "Plan Mode and AFK off",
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
        TurnFailure::AccountBlocked => format!("{agent}'s provider blocked this account."),
        TurnFailure::ProviderUnavailable => format!("{agent}'s provider is unavailable."),
        TurnFailure::InvalidRequest => "The provider rejected the request.".to_owned(),
        TurnFailure::ModelUnavailable => "The model isn't available to this account.".to_owned(),
        TurnFailure::ContextFull => {
            "The conversation no longer fits the model's context window.".to_owned()
        }
        TurnFailure::LimitReached { limit } => limit_sentence(limit, agent),
        TurnFailure::Cancelled { by } => cancelled_sentence(by, agent),
    }
}

/// The sentence for a turn that hit `limit`, `agent` named where it acted.
fn limit_sentence(limit: Limit, agent: &str) -> String {
    match limit {
        Limit::Output => "The model hit its limit on output for this turn.".to_owned(),
        Limit::Turns => format!("{agent} hit its limit on turns."),
        Limit::Spend => format!("{agent} hit its spend limit for this turn."),
        Limit::Attempts => format!("{agent} ran out of attempts."),
    }
}

/// The sentence for a turn cancelled `by` someone, `agent` named where it acted.
fn cancelled_sentence(by: CancelledBy, agent: &str) -> String {
    match by {
        CancelledBy::Harness => format!("{agent} cancelled the turn."),
        CancelledBy::Hook => "A hook stopped the turn.".to_owned(),
    }
}

/// The second line of a rate-limit row whose reset has passed, with
/// the `time` it reset at.
pub(crate) fn reset_passed(time: &str) -> String {
    format!("It reset at {time}.")
}

/// What the line under a failure's sentence says. A rate limit with a known
/// reset has its countdown instead.
pub(crate) fn failure_next(failure: TurnFailure, agent: Option<HarnessId>) -> Option<String> {
    let plain = |text: &str| Some(text.to_owned());
    match failure {
        TurnFailure::RateLimit { resets_at: Some(_) } | TurnFailure::Interrupted => None,
        TurnFailure::RateLimit { resets_at: None } => {
            plain("It didn't say when the limit resets. Check the plan and billing.")
        }
        TurnFailure::Billing => plain("Check the plan and billing, then continue."),
        TurnFailure::Refusal | TurnFailure::InvalidRequest => {
            plain("Change the prompt and send it again.")
        }
        TurnFailure::Crash { .. } | TurnFailure::Disconnected | TurnFailure::Other => {
            plain("Retry sends the prompt again.")
        }
        TurnFailure::AccountBlocked => {
            plain("The provider says why under Details. Retry once it's cleared.")
        }
        TurnFailure::ProviderUnavailable => plain("Retry in a moment."),
        TurnFailure::ModelUnavailable => plain("Switch to another model, then retry."),
        TurnFailure::ContextFull => plain("Shorten the prompt, or start a new Session."),
        TurnFailure::LimitReached { .. } => {
            plain("Continue picks up where it stopped, or edit the prompt.")
        }
        TurnFailure::Cancelled { .. } => {
            plain("Continue carries on, or retry sends the prompt again.")
        }
        TurnFailure::NotSignedIn => match agent {
            Some(HarnessId::Pi) => plain("Run pi in a terminal, type /login, then retry."),
            _ => plain("Sign in, then retry."),
        },
    }
}

/// The Continue at reset switch's tooltip.
pub(crate) const CONTINUE_AT_RESET_TIP: &str = "Sends Continue by itself half a minute after the limit resets. Sending anything first turns it off.";

/// A recovery's button.
pub(crate) const fn recovery(recovery: Recovery) -> &'static str {
    match recovery {
        Recovery::Continue => super::composer::CONTINUE,
        Recovery::Retry => "Retry",
        Recovery::EditPrompt => "Edit prompt",
        Recovery::ChangePermissionMode => "Change permission mode",
        Recovery::SignIn => "Sign in",
        Recovery::SwitchModel => "Switch model",
        Recovery::NewSession => "New Session",
        Recovery::StatusPage => "Open status page",
        Recovery::OpenDiagnostics => "Open diagnostics",
        Recovery::OpenSetup => "Open Setup",
        Recovery::OpenConnectors => "Open Connectors",
        Recovery::Restart => "Restart",
        Recovery::TurnOffPlanMode => "Turn Plan Mode off",
        Recovery::TurnOffAfk => "Turn AFK off",
    }
}

/// A tool call the daemon refused without asking, and why.
pub(crate) fn refused(tool: &str, reason: RefuseReason) -> String {
    let why = match reason {
        RefuseReason::ReadOnly => "this Workspace is Read only",
        RefuseReason::PlanMode => "Plan Mode was on, and it only reads",
        RefuseReason::Unvouched => "Ensemblr can't vouch for this tool",
        RefuseReason::Afk => "AFK was on, so nothing could wait for you",
        RefuseReason::AfkHistory => "AFK was on, and this merges or rewrites history",
        RefuseReason::ComputeQueue => "heavy commands run through the Compute queue",
        RefuseReason::LinkedDirectory => "linked directories are read only",
        RefuseReason::OtherWorktree => "a child worktree's agent writes only in its own worktree",
        RefuseReason::NotPlanning => "Plan Mode is off",
        RefuseReason::PlanEnter => "only you turn Plan Mode on",
        RefuseReason::Descendant => "only the main agent submits plans or asks you",
        RefuseReason::Unreachable => "Ensemblr couldn't check it",
        RefuseReason::ConnectorOff => "you turned its Connector off for this Session",
        RefuseReason::Unanswered => "nobody answered in time",
    };
    format!("{tool} was refused: {why}.")
}

/// The rule that refused a tool, as the Details of its row name it.
pub(crate) fn refused_rule(reason: RefuseReason) -> String {
    let rule = match reason {
        RefuseReason::ReadOnly => "Permission mode: Read only",
        RefuseReason::PlanMode => "Plan Mode was on for this Session",
        RefuseReason::Unvouched => "Tool not vouched for by Ensemblr",
        RefuseReason::Afk => "AFK was on for this Session",
        RefuseReason::AfkHistory => "AFK refuses merges and history rewrites",
        RefuseReason::ComputeQueue => "Heavy commands go through the Compute queue",
        RefuseReason::LinkedDirectory => "Linked directories are read only",
        RefuseReason::OtherWorktree => "A child worktree's agent writes only in its own worktree",
        RefuseReason::NotPlanning => "Plan Mode is off: plans can't be submitted",
        RefuseReason::PlanEnter => "Only the user turns Plan Mode on",
        RefuseReason::Descendant => "Only the main agent submits plans or asks the user",
        RefuseReason::Unreachable => "The daemon couldn't check the call",
        RefuseReason::ConnectorOff => "The tool's Connector is off for this Session",
        RefuseReason::Unanswered => "The approval timed out",
    };
    format!("Rule: {rule}")
}

/// The Continue button's label while a Continue at reset is armed.
pub(crate) const CONTINUE_NOW: &str = "Continue now";

/// The empty tab's first line.
pub(crate) fn new_chat(agent: HarnessId) -> String {
    format!("New chat with {}", harness(agent))
}

/// The empty tab's second line, before the branch it works on.
pub(crate) const WORKS_ON: &str = "Works on branch";

/// The empty tab when no Harness can take a message.
pub(crate) const NO_AGENT: &str = "No agent is ready: install one and sign in.";

/// The approval card's title.
pub(crate) fn wants_to_use(agent: Option<HarnessId>, tool: &str) -> String {
    format!("{} wants to use {tool}", agent_name(agent))
}

/// Why the user is asked.
pub(crate) const fn why(reason: AskReason) -> &'static str {
    match reason {
        AskReason::ApprovalRequired => "This Workspace asks before a tool writes.",
        AskReason::OutsideWorkspace => "It would write outside the Workspace.",
        AskReason::ConnectorAskFirst => "You set this Connector to Ask first.",
    }
}

/// Which of the waiting requests or Questions shows: "1 of 3".
pub(crate) fn position(index: usize, of: usize) -> String {
    format!("{} of {of}", index + 1)
}

/// The approval card's buttons.
pub(crate) const ALLOW: &str = "Allow";
pub(crate) const ALLOW_FOR_SESSION: &str = "Allow for this Session";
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

/// A Question's step whose header is too long for a tab: "Question 2".
pub(crate) fn step_title(index: usize) -> String {
    format!("Question {}", index + 1)
}
/// After a first Esc.
pub(crate) const ESC_AGAIN: &str = "Press Esc again to decline";
/// The answers didn't reach the agent.
pub(crate) const NOT_SENT: &str = "Couldn't send your answers. Try again.";
/// An approval's answer didn't reach the agent.
pub(crate) const APPROVAL_NOT_SENT: &str = "Couldn't send your answer. Choose again.";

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

    use ensemblr_core::modes::SessionModes;
    use ensemblr_core::timeline::SessionNotice;

    use ensemblr_core::harness_activity::{BackgroundKind, BackgroundOutcome};

    use super::{background_ended, background_started, failure, failure_next, notice};

    #[test]
    fn a_mode_divider_names_the_other_mode_only_when_the_change_turned_it_off() {
        const OFF: SessionModes = SessionModes::OFF;
        const PLAN: SessionModes = SessionModes {
            plan: true,
            afk: false,
        };
        const AFK: SessionModes = SessionModes {
            plan: false,
            afk: true,
        };
        let divider = |modes, before| notice(&SessionNotice::ModesChanged { modes, before });
        assert_eq!(divider(AFK, OFF), "Switched to AFK");
        assert_eq!(divider(AFK, PLAN), "Switched to AFK · Plan Mode off");
        assert_eq!(divider(PLAN, OFF), "Switched to Plan Mode");
        assert_eq!(divider(PLAN, AFK), "Switched to Plan Mode · AFK off");
        assert_eq!(divider(OFF, AFK), "AFK off");
        assert_eq!(divider(OFF, PLAN), "Plan Mode off");
        // An entry recorded before `before` was kept.
        assert_eq!(divider(OFF, OFF), "Plan Mode and AFK off");
        // Both on stands as Plan Mode alone.
        let both = SessionModes {
            plan: true,
            afk: true,
        };
        assert_eq!(divider(both, AFK), "Switched to Plan Mode · AFK off");
    }

    #[test]
    fn a_rate_limit_counts_down_or_says_it_didnt_say_when() {
        let limit = TurnFailure::RateLimit { resets_at: Some(1) };
        assert_eq!(failure_next(limit, Some(HarnessId::ClaudeCode)), None);
        let unknown = failure_next(
            TurnFailure::RateLimit { resets_at: None },
            Some(HarnessId::ClaudeCode),
        );
        assert!(unknown.is_some_and(|text| text.contains("didn't say")));
    }

    #[test]
    fn signed_out_says_to_sign_in_and_a_stop_says_nothing_more() {
        assert_eq!(
            failure_next(TurnFailure::NotSignedIn, Some(HarnessId::Codex)).as_deref(),
            Some("Sign in, then retry.")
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

    /// Checks the timeline sentence for both the replacement code and old entries.
    #[test]
    fn background_replacement_uses_the_same_text_for_new_and_old_entries() {
        for code in ["replaced", "was replaced"] {
            assert_eq!(
                background_ended(
                    &BackgroundKind::Shell,
                    &BackgroundOutcome::Other(code.to_owned())
                ),
                "The shell command was replaced"
            );
        }
    }

    #[test]
    fn a_started_task_takes_the_article_its_name_does() {
        assert_eq!(
            background_started(&BackgroundKind::McpTask),
            "Started an MCP task"
        );
        assert_eq!(
            background_started(&BackgroundKind::Shell),
            "Started a shell command"
        );
        assert_eq!(
            background_started(&BackgroundKind::Other("indexer".to_owned())),
            "Started a task (indexer)"
        );
    }
}
