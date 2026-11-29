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
use ensemblr_lang::Msg;

use crate::model::chat::failure::Recovery;
use crate::strings::sidebar::harness;
use crate::strings::{msg, tr, tr_with};

/// A thinking block still being written.
pub(crate) const THINKING: Msg = msg("chat-timeline-thinking");
/// The working row, while the turn writes its answer.
pub(crate) const WRITING: Msg = msg("chat-timeline-writing");
/// The working row, while a call's input is being written.
pub(crate) const PREPARING: Msg = msg("chat-timeline-preparing");
/// The working row, while a call of its kind runs.
pub(crate) const RUNNING_COMMAND: Msg = msg("chat-timeline-running-command");
/// See [`RUNNING_COMMAND`].
pub(crate) const READING: Msg = msg("chat-timeline-reading");
/// See [`RUNNING_COMMAND`].
pub(crate) const EDITING: Msg = msg("chat-timeline-editing");
/// See [`RUNNING_COMMAND`].
pub(crate) const SEARCHING: Msg = msg("chat-timeline-searching");
/// See [`RUNNING_COMMAND`].
pub(crate) const ON_THE_WEB: Msg = msg("chat-timeline-on-the-web");
/// See [`RUNNING_COMMAND`].
pub(crate) const SUBAGENT_AT_WORK: Msg = msg("chat-timeline-subagent-at-work");
/// The working row, when nothing says more.
pub(crate) const WORKING: Msg = msg("chat-timeline-working");

/// The working row, while an MCP server's tool runs.
pub(crate) fn using(server: &str) -> String {
    tr_with("chat-timeline-using", &[("server", server.into())])
}

/// Why a test run failed.
pub(crate) fn tests_failed(failed: usize) -> String {
    tr_with("chat-timeline-tests-failed", &[("count", failed.into())])
}

/// A prompt's menu item and button.
pub(crate) const BRANCH: Msg = msg("chat-timeline-branch");
/// The right click menu's items.
pub(crate) const COPY: Msg = msg("chat-timeline-copy");
pub(crate) const SELECT_ALL: Msg = msg("chat-timeline-select-all");
/// A file's right click menu: Open in Tab.
pub(crate) const OPEN_IN_TAB: Msg = msg("chat-timeline-open-in-tab");
/// A tool line's menu: the file's change in a tab.
pub(crate) const OPEN_DIFF_IN_TAB: Msg = msg("chat-timeline-open-diff-in-tab");
/// An opened picture's menu: the system's viewer.
pub(crate) const OPEN_IN_IMAGE_VIEWER: Msg = msg("chat-timeline-open-in-image-viewer");
/// A file menu's row that shows the file in the file manager.
pub(crate) const SHOW_IN_FOLDER: Msg = msg("chat-timeline-show-in-folder");
/// Under a prompt sent into a running turn.
pub(crate) const STEERED: Msg = msg("chat-timeline-steered");
/// An open Subagent card with nothing to show yet.
pub(crate) const NOTHING_YET: Msg = msg("chat-timeline-nothing-yet");
/// An open Subagent card that was stopped before it reported.
pub(crate) const STOPPED_EARLY: Msg = msg("chat-timeline-stopped-early");
/// Questions that wait.
pub(crate) const WAITING_ANSWER: Msg = msg("chat-timeline-waiting-answer");
/// A permission request the Harness withdrew.
pub(crate) const WITHDRAWN: Msg = msg("chat-timeline-withdrawn");
/// The head of a panel of `total` Questions of which `answered` got an
/// answer: "You answered 3 questions", "You answered 2 of 3 questions", or
/// "You left 2 questions unanswered".
pub(crate) fn answered_questions(answered: usize, total: usize) -> String {
    if answered == 0 {
        tr_with("chat-timeline-questions-left", &[("total", total.into())])
    } else if answered == total {
        tr_with(
            "chat-timeline-questions-answered",
            &[("total", total.into())],
        )
    } else {
        tr_with(
            "chat-timeline-questions-answered-of",
            &[("answered", answered.into()), ("total", total.into())],
        )
    }
}

/// The head of a panel of `total` Questions the user dismissed.
pub(crate) fn dismissed_questions(total: usize) -> String {
    tr_with(
        "chat-timeline-questions-dismissed",
        &[("total", total.into())],
    )
}

/// The head of a panel of `total` Questions the agent withdrew.
pub(crate) fn withdrawn_questions(total: usize) -> String {
    tr_with(
        "chat-timeline-questions-withdrawn",
        &[("total", total.into())],
    )
}
/// A Question left unanswered.
pub(crate) const NO_ANSWER: Msg = msg("chat-timeline-no-answer");
/// An interrupted turn, as a notice.
pub(crate) const YOU_STOPPED: Msg = msg("chat-timeline-you-stopped");
/// The timeline, to a screen reader.
pub(crate) const TIMELINE: Msg = msg("chat-timeline-timeline");

/// How the user answered a permission request.
pub(crate) fn answered(answer: ApprovalAnswer) -> &'static str {
    match answer {
        ApprovalAnswer::Allow => tr("chat-timeline-answered-allowed"),
        ApprovalAnswer::AllowForSession => tr("chat-timeline-answered-allowed-for-this-session"),
        ApprovalAnswer::Deny => tr("chat-timeline-answered-denied"),
    }
}

/// What a notice says.
pub(crate) fn notice(notice: &SessionNotice) -> &'static str {
    match notice {
        SessionNotice::Compacted => tr("chat-timeline-notice-context-compacted"),
        SessionNotice::GoalSet { .. }
        | SessionNotice::GoalCleared
        | SessionNotice::GoalReached
        | SessionNotice::GoalPaused
        | SessionNotice::GoalResumed
        | SessionNotice::CompactionFailed
        | SessionNotice::ConnectorDown { .. }
        | SessionNotice::HarnessWarning { .. } => "",
        SessionNotice::SteerQueued => tr("chat-timeline-notice-your-message-waits-in"),
        SessionNotice::PlanSubmitted => tr("chat-timeline-notice-plan-submitted-for-your"),
        SessionNotice::CheckpointFailed { .. } => tr("chat-timeline-notice-this-turn-has-no"),
        SessionNotice::CheckpointRestored { .. } => tr("chat-timeline-notice-files-restored-to-an"),
        SessionNotice::LinkedDirectoriesApplied => {
            tr("chat-timeline-notice-linked-directories-updated")
        }
        SessionNotice::ModesChanged { modes, before } => mode_change(*modes, *before),
    }
}

/// What a notice that names something says: Compaction failed, a Connector
/// down and a Harness warning. `None` for any other notice, which
/// [`notice`] words.
pub(crate) fn named_notice(notice: &SessionNotice) -> Option<String> {
    match notice {
        SessionNotice::CompactionFailed => Some(tr("chat-timeline-compaction-failed").to_owned()),
        SessionNotice::ConnectorDown {
            name,
            trouble: ConnectorTrouble::Failed,
        } => Some(tr_with(
            "chat-timeline-connector-failed",
            &[("name", name.as_str().into())],
        )),
        SessionNotice::ConnectorDown {
            name,
            trouble: ConnectorTrouble::NeedsSignIn,
        } => Some(tr_with(
            "chat-timeline-connector-needs-sign-in",
            &[("name", name.as_str().into())],
        )),
        SessionNotice::HarnessWarning { source, name } => {
            let what = match source {
                WarningSource::Hook => tr("chat-timeline-warning-hook"),
                WarningSource::Extension => tr("chat-timeline-warning-extension"),
                WarningSource::Config => tr("chat-timeline-warning-config"),
                WarningSource::Harness => tr("chat-timeline-warning-harness"),
            };
            Some(match name {
                Some(name) => tr_with(
                    "chat-timeline-warning-named",
                    &[("what", what.into()), ("name", name.as_str().into())],
                ),
                None => what.to_owned(),
            })
        }
        _ => None,
    }
}

/// The one notice for two or more Connectors down in a turn: `sign_in` of
/// them need the user to sign in and `failed` of them failed to start.
pub(crate) fn connectors_down(sign_in: usize, failed: usize) -> String {
    match (sign_in, failed) {
        (0, failed) => tr_with(
            "chat-timeline-connectors-failed",
            &[("count", failed.into())],
        ),
        (sign_in, 0) => tr_with(
            "chat-timeline-connectors-sign-in",
            &[("count", sign_in.into())],
        ),
        (sign_in, failed) => tr_with(
            "chat-timeline-connectors-both",
            &[
                ("total", (sign_in + failed).into()),
                ("sign_in", sign_in.into()),
                ("failed", failed.into()),
            ],
        ),
    }
}

/// One Connector's line in the Details of [`connectors_down`]: its `name`,
/// and its `trouble` when the notice counts both kinds.
pub(crate) fn connector_down_line(name: &str, trouble: Option<ConnectorTrouble>) -> String {
    match trouble {
        Some(ConnectorTrouble::NeedsSignIn) => tr_with(
            "chat-timeline-connector-line-sign-in",
            &[("name", name.into())],
        ),
        Some(ConnectorTrouble::Failed) => tr_with(
            "chat-timeline-connector-line-failed",
            &[("name", name.into())],
        ),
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
        SessionNotice::GoalSet { objective } => Some(tr_with(
            "chat-timeline-goal-set",
            &[("objective", objective.as_str().into())],
        )),
        SessionNotice::GoalCleared => Some(tr("chat-timeline-goal-cleared").to_owned()),
        SessionNotice::GoalReached => Some(tr("chat-timeline-goal-reached").to_owned()),
        SessionNotice::GoalPaused => Some(tr("chat-timeline-goal-paused").to_owned()),
        SessionNotice::GoalResumed => Some(tr("chat-timeline-goal-resumed").to_owned()),
        _ => None,
    }
}

/// What a kind of background work is called, lowercase.
pub(crate) fn background_kind(kind: &BackgroundKind) -> String {
    match kind {
        BackgroundKind::Subagent => tr("chat-timeline-kind-subagent").to_owned(),
        BackgroundKind::Shell => tr("chat-timeline-kind-shell").to_owned(),
        BackgroundKind::Monitor => tr("chat-timeline-kind-monitor").to_owned(),
        BackgroundKind::Workflow => tr("chat-timeline-kind-workflow").to_owned(),
        BackgroundKind::McpTask => tr("chat-timeline-kind-mcp-task").to_owned(),
        BackgroundKind::Other(name) => tr_with(
            "chat-timeline-kind-other",
            &[("name", name.as_str().into())],
        ),
    }
}

/// The line of background work that started.
pub(crate) fn background_started(kind: &BackgroundKind) -> String {
    match kind {
        BackgroundKind::McpTask => tr("chat-timeline-started-mcp-task").to_owned(),
        BackgroundKind::Subagent => tr("chat-timeline-started-subagent").to_owned(),
        BackgroundKind::Shell => tr("chat-timeline-started-shell").to_owned(),
        BackgroundKind::Monitor => tr("chat-timeline-started-monitor").to_owned(),
        BackgroundKind::Workflow => tr("chat-timeline-started-workflow").to_owned(),
        BackgroundKind::Other(name) => tr_with(
            "chat-timeline-started-other",
            &[("name", name.as_str().into())],
        ),
    }
}

/// Returns the timeline wording for a background outcome.
pub(crate) fn background_outcome(outcome: &BackgroundOutcome) -> String {
    match outcome {
        BackgroundOutcome::Completed => tr("chat-timeline-outcome-completed").to_owned(),
        BackgroundOutcome::Stopped => tr("chat-timeline-outcome-stopped").to_owned(),
        BackgroundOutcome::Failed => tr("chat-timeline-outcome-failed").to_owned(),
        BackgroundOutcome::Other(code) if matches!(code.as_str(), "replaced" | "was replaced") => {
            tr("chat-timeline-outcome-replaced").to_owned()
        }
        BackgroundOutcome::Other(word) => word.clone(),
    }
}

/// The line of background work that ended: its kind and outcome.
pub(crate) fn background_ended(kind: &BackgroundKind, outcome: &BackgroundOutcome) -> String {
    tr_with(
        "chat-timeline-background-ended",
        &[
            ("kind", background_kind(kind).into()),
            ("outcome", background_outcome(outcome).into()),
        ],
    )
}

/// What a command's output is headed when the Harness names no command.
pub(crate) const COMMAND_OUTPUT: Msg = msg("chat-timeline-command-output");

/// A mode divider: what the change turned on, and the other mode only
/// when this change turned it off (they exclude each other). An entry
/// with no `before` reads both off.
fn mode_change(now: SessionModes, before: SessionModes) -> &'static str {
    let (now, before) = (now.normalized(), before.normalized());
    match (now.plan, now.afk, before.plan, before.afk) {
        (true, _, _, true) => tr("chat-timeline-mode-change-switched-to-plan-mode"),
        (true, ..) => tr("chat-timeline-mode-change-switched-to-plan-mode-2"),
        (false, true, true, _) => tr("chat-timeline-mode-change-switched-to-afk-plan"),
        (false, true, ..) => tr("chat-timeline-mode-change-switched-to-afk"),
        (false, false, true, _) => tr("chat-timeline-mode-change-plan-mode-off"),
        (false, false, false, true) => tr("chat-timeline-mode-change-afk-off"),
        (false, false, false, false) => tr("chat-timeline-mode-change-plan-mode-and-afk"),
    }
}

/// The Session's Harness by name, once its summary came.
fn agent_name(agent: Option<HarnessId>) -> &'static str {
    agent.map_or(tr("chat-timeline-agent-name-the-agent"), harness)
}

/// A failed turn's sentence, `agent` the Session's Harness when known.
pub(crate) fn failure(failure: TurnFailure, agent: Option<HarnessId>) -> String {
    let agent = agent_name(agent);
    match failure {
        TurnFailure::RateLimit { .. } => tr_with(
            "chat-timeline-failure-rate-limit",
            &[("agent", agent.into())],
        ),
        TurnFailure::Billing => tr("chat-timeline-failure-billing").to_owned(),
        TurnFailure::Refusal => tr("chat-timeline-failure-refusal").to_owned(),
        TurnFailure::Crash { exit: Some(status) } => tr_with(
            "chat-timeline-failure-crash-status",
            &[("agent", agent.into()), ("status", status.into())],
        ),
        TurnFailure::Crash { exit: None } => tr_with(
            "chat-timeline-failure-crash-killed",
            &[("agent", agent.into())],
        ),
        TurnFailure::Disconnected => tr_with(
            "chat-timeline-failure-disconnected",
            &[("agent", agent.into())],
        ),
        TurnFailure::NotSignedIn => tr_with(
            "chat-timeline-failure-not-signed-in",
            &[("agent", agent.into())],
        ),
        TurnFailure::Interrupted => YOU_STOPPED.get().to_owned(),
        TurnFailure::Other => tr("chat-timeline-failure-other").to_owned(),
        TurnFailure::AccountBlocked => tr_with(
            "chat-timeline-failure-account-blocked",
            &[("agent", agent.into())],
        ),
        TurnFailure::ProviderUnavailable => tr_with(
            "chat-timeline-failure-provider-unavailable",
            &[("agent", agent.into())],
        ),
        TurnFailure::InvalidRequest => tr("chat-timeline-failure-invalid-request").to_owned(),
        TurnFailure::ModelUnavailable => tr("chat-timeline-failure-model-unavailable").to_owned(),
        TurnFailure::ContextFull => tr("chat-timeline-failure-context-full").to_owned(),
        TurnFailure::LimitReached { limit } => limit_sentence(limit, agent),
        TurnFailure::Cancelled { by } => cancelled_sentence(by, agent),
    }
}

/// The sentence for a turn that hit `limit`, `agent` named where it acted.
fn limit_sentence(limit: Limit, agent: &str) -> String {
    match limit {
        Limit::Output => tr("chat-timeline-limit-output").to_owned(),
        Limit::Turns => tr_with("chat-timeline-limit-turns", &[("agent", agent.into())]),
        Limit::Spend => tr_with("chat-timeline-limit-spend", &[("agent", agent.into())]),
        Limit::Attempts => tr_with("chat-timeline-limit-attempts", &[("agent", agent.into())]),
    }
}

/// The sentence for a turn cancelled `by` someone, `agent` named where it acted.
fn cancelled_sentence(by: CancelledBy, agent: &str) -> String {
    match by {
        CancelledBy::Harness => tr_with(
            "chat-timeline-cancelled-harness",
            &[("agent", agent.into())],
        ),
        CancelledBy::Hook => tr("chat-timeline-cancelled-hook").to_owned(),
    }
}

/// The second line of a rate-limit row whose reset has passed, with
/// the `time` it reset at.
pub(crate) fn reset_passed(time: &str) -> String {
    tr_with("chat-timeline-reset-passed", &[("time", time.into())])
}

/// What the line under a failure's sentence says. A rate limit with a known
/// reset has its countdown instead.
pub(crate) fn failure_next(failure: TurnFailure, agent: Option<HarnessId>) -> Option<String> {
    let plain = |text: &str| Some(text.to_owned());
    match failure {
        TurnFailure::RateLimit { resets_at: Some(_) } | TurnFailure::Interrupted => None,
        TurnFailure::RateLimit { resets_at: None } => {
            plain(tr("chat-timeline-next-line-it-didn-t-say"))
        }
        TurnFailure::Billing => plain(tr("chat-timeline-next-line-check-the-plan-and")),
        TurnFailure::Refusal | TurnFailure::InvalidRequest => {
            plain(tr("chat-timeline-next-line-change-the-prompt-and"))
        }
        TurnFailure::Crash { .. } | TurnFailure::Disconnected | TurnFailure::Other => {
            plain(tr("chat-timeline-next-line-retry-sends-the-prompt"))
        }
        TurnFailure::AccountBlocked => plain(tr("chat-timeline-next-line-the-provider-says-why")),
        TurnFailure::ProviderUnavailable => plain(tr("chat-timeline-next-line-retry-in-a-moment")),
        TurnFailure::ModelUnavailable => {
            plain(tr("chat-timeline-next-line-switch-to-another-model"))
        }
        TurnFailure::ContextFull => plain(tr("chat-timeline-next-line-shorten-the-prompt-or")),
        TurnFailure::LimitReached { .. } => {
            plain(tr("chat-timeline-next-line-continue-picks-up-where"))
        }
        TurnFailure::Cancelled { .. } => {
            plain(tr("chat-timeline-next-line-continue-carries-on-or"))
        }
        TurnFailure::NotSignedIn => match agent {
            Some(HarnessId::Pi) => plain(tr("chat-timeline-next-line-run-pi-in-a")),
            _ => plain(tr("chat-timeline-next-line-sign-in-then-retry")),
        },
    }
}

/// The Continue at reset switch's tooltip.
pub(crate) const CONTINUE_AT_RESET_TIP: Msg = msg("chat-timeline-continue-at-reset-tip");

/// A recovery's button.
pub(crate) fn recovery(recovery: Recovery) -> &'static str {
    match recovery {
        Recovery::Continue => super::composer::CONTINUE.get(),
        Recovery::Retry => tr("chat-timeline-recovery-retry"),
        Recovery::EditPrompt => tr("chat-timeline-recovery-edit-prompt"),
        Recovery::ChangePermissionMode => tr("chat-timeline-recovery-change-permission-mode"),
        Recovery::SignIn => tr("chat-timeline-recovery-sign-in"),
        Recovery::SwitchModel => tr("chat-timeline-recovery-switch-model"),
        Recovery::NewSession => tr("chat-timeline-recovery-new-session"),
        Recovery::StatusPage => tr("chat-timeline-recovery-open-status-page"),
        Recovery::OpenDiagnostics => tr("chat-timeline-recovery-open-diagnostics"),
        Recovery::OpenSetup => tr("chat-timeline-recovery-open-setup"),
        Recovery::OpenConnectors => tr("chat-timeline-recovery-open-connectors"),
        Recovery::Restart => tr("chat-timeline-recovery-restart"),
        Recovery::TurnOffPlanMode => tr("chat-timeline-recovery-turn-plan-mode-off"),
        Recovery::TurnOffAfk => tr("chat-timeline-recovery-turn-afk-off"),
    }
}

/// A tool call the daemon refused without asking, and why.
pub(crate) fn refused(tool: &str, reason: RefuseReason) -> String {
    match reason {
        RefuseReason::ReadOnly => {
            tr_with("chat-timeline-refused-read-only", &[("tool", tool.into())])
        }
        RefuseReason::PlanMode => {
            tr_with("chat-timeline-refused-plan-mode", &[("tool", tool.into())])
        }
        RefuseReason::Unvouched => {
            tr_with("chat-timeline-refused-unvouched", &[("tool", tool.into())])
        }
        RefuseReason::Afk => tr_with("chat-timeline-refused-afk", &[("tool", tool.into())]),
        RefuseReason::AfkHistory => tr_with(
            "chat-timeline-refused-afk-history",
            &[("tool", tool.into())],
        ),
        RefuseReason::ComputeQueue => tr_with(
            "chat-timeline-refused-compute-queue",
            &[("tool", tool.into())],
        ),
        RefuseReason::LinkedDirectory => tr_with(
            "chat-timeline-refused-linked-directory",
            &[("tool", tool.into())],
        ),
        RefuseReason::OtherWorktree => tr_with(
            "chat-timeline-refused-other-worktree",
            &[("tool", tool.into())],
        ),
        RefuseReason::NotPlanning => tr_with(
            "chat-timeline-refused-not-planning",
            &[("tool", tool.into())],
        ),
        RefuseReason::PlanEnter => {
            tr_with("chat-timeline-refused-plan-enter", &[("tool", tool.into())])
        }
        RefuseReason::Descendant => {
            tr_with("chat-timeline-refused-descendant", &[("tool", tool.into())])
        }
        RefuseReason::Unreachable => tr_with(
            "chat-timeline-refused-unreachable",
            &[("tool", tool.into())],
        ),
        RefuseReason::ConnectorOff => tr_with(
            "chat-timeline-refused-connector-off",
            &[("tool", tool.into())],
        ),
        RefuseReason::Unanswered => {
            tr_with("chat-timeline-refused-unanswered", &[("tool", tool.into())])
        }
    }
}

/// The rule that refused a tool, as the Details of its row name it.
pub(crate) fn refused_rule(reason: RefuseReason) -> String {
    let rule = match reason {
        RefuseReason::ReadOnly => tr("chat-timeline-rule-read-only"),
        RefuseReason::PlanMode => tr("chat-timeline-rule-plan-mode"),
        RefuseReason::Unvouched => tr("chat-timeline-rule-unvouched"),
        RefuseReason::Afk => tr("chat-timeline-rule-afk"),
        RefuseReason::AfkHistory => tr("chat-timeline-rule-afk-history"),
        RefuseReason::ComputeQueue => tr("chat-timeline-rule-compute-queue"),
        RefuseReason::LinkedDirectory => tr("chat-timeline-rule-linked-directory"),
        RefuseReason::OtherWorktree => tr("chat-timeline-rule-other-worktree"),
        RefuseReason::NotPlanning => tr("chat-timeline-rule-not-planning"),
        RefuseReason::PlanEnter => tr("chat-timeline-rule-plan-enter"),
        RefuseReason::Descendant => tr("chat-timeline-rule-descendant"),
        RefuseReason::Unreachable => tr("chat-timeline-rule-unreachable"),
        RefuseReason::ConnectorOff => tr("chat-timeline-rule-connector-off"),
        RefuseReason::Unanswered => tr("chat-timeline-rule-unanswered"),
    };
    tr_with("chat-timeline-rule", &[("rule", rule.into())])
}

/// The Continue button's label while a Continue at reset is armed.
pub(crate) const CONTINUE_NOW: Msg = msg("chat-timeline-continue-now");

/// The empty tab's first line.
pub(crate) fn new_chat(agent: HarnessId) -> String {
    tr_with(
        "chat-timeline-new-chat",
        &[("agent", harness(agent).into())],
    )
}

/// The empty tab's second line, before the branch it works on.
pub(crate) const WORKS_ON: Msg = msg("chat-timeline-works-on");

/// The empty tab when no Harness can take a message.
pub(crate) const NO_AGENT: Msg = msg("chat-timeline-no-agent");

/// The approval card's title.
pub(crate) fn wants_to_use(agent: Option<HarnessId>, tool: &str) -> String {
    tr_with(
        "chat-timeline-wants-to-use",
        &[("agent", agent_name(agent).into()), ("tool", tool.into())],
    )
}

/// Why the user is asked.
pub(crate) fn why(reason: AskReason) -> &'static str {
    match reason {
        AskReason::ApprovalRequired => tr("chat-timeline-why-this-workspace-asks-before"),
        AskReason::OutsideWorkspace => tr("chat-timeline-why-it-would-write-outside"),
        AskReason::ConnectorAskFirst => tr("chat-timeline-why-you-set-this-connector"),
    }
}

/// Which of the waiting requests or Questions shows: "1 of 3".
pub(crate) fn position(index: usize, of: usize) -> String {
    tr_with(
        "chat-timeline-position",
        &[("index", (index + 1).into()), ("of", of.into())],
    )
}

/// The approval card's buttons.
pub(crate) const ALLOW: Msg = msg("chat-timeline-allow");
pub(crate) const ALLOW_FOR_SESSION: Msg = msg("chat-timeline-allow-for-session");
pub(crate) const DENY: Msg = msg("chat-timeline-deny");

/// The question card's title with one Question.
pub(crate) fn has_a_question(agent: Option<HarnessId>) -> String {
    tr_with(
        "chat-timeline-has-a-question",
        &[("agent", agent_name(agent).into())],
    )
}

/// Under a Question that takes several options.
pub(crate) const PICK_SEVERAL: Msg = msg("chat-timeline-pick-several");
/// The field under the options.
pub(crate) const SOMETHING_ELSE: Msg = msg("chat-timeline-something-else");
/// The note's field.
pub(crate) fn note_for(agent: Option<HarnessId>) -> String {
    match agent {
        Some(agent) => tr_with(
            "chat-timeline-note-for",
            &[("agent", harness(agent).into())],
        ),
        None => tr("chat-timeline-note-for-agent").to_owned(),
    }
}
/// Opens the note.
pub(crate) const ADD_NOTE: Msg = msg("chat-timeline-add-note");
/// The question card's buttons.
pub(crate) const DECLINE: Msg = msg("chat-timeline-decline");
pub(crate) const BACK: Msg = msg("chat-timeline-back");
/// The last step's tab.
pub(crate) const REVIEW: Msg = msg("chat-timeline-review");

/// A Question's step whose header is too long for a tab: "Question 2".
pub(crate) fn step_title(index: usize) -> String {
    tr_with(
        "chat-timeline-step-title",
        &[("number", (index + 1).into())],
    )
}
/// After a first Esc.
pub(crate) const ESC_AGAIN: Msg = msg("chat-timeline-esc-again");
/// The answers didn't reach the agent.
pub(crate) const NOT_SENT: Msg = msg("chat-timeline-not-sent");
/// An approval's answer didn't reach the agent.
pub(crate) const APPROVAL_NOT_SENT: Msg = msg("chat-timeline-approval-not-sent");

/// What the button that goes on says.
pub(crate) fn next(step: Next) -> &'static str {
    match step {
        Next::Question => tr("chat-timeline-next-next"),
        Next::Review => tr("chat-timeline-next-review"),
        Next::SendOne => tr("chat-timeline-next-send-answer"),
        Next::SendAll => tr("chat-timeline-next-send-answers"),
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
        tr("chat-timeline-all-answered").to_owned()
    } else {
        tr_with(
            "chat-timeline-answered-count",
            &[("answered", answered.into()), ("of", of.into())],
        )
    }
}

/// The two key hints under a Question: how to choose, and where Enter goes.
pub(crate) fn choose_hint(choices: usize, several: bool) -> (String, &'static str) {
    let keys = tr_with(
        "chat-timeline-choose-keys",
        &[("max", choices.min(9).into())],
    );
    (
        keys,
        if several {
            tr("chat-timeline-choose-toggle")
        } else {
            tr("chat-timeline-choose-choose")
        },
    )
}

/// What Enter does, in a key hint.
pub(crate) fn enter_hint(step: Next) -> &'static str {
    match step {
        Next::Question => tr("chat-timeline-enter-hint-next"),
        Next::Review => tr("chat-timeline-enter-hint-review"),
        Next::SendOne | Next::SendAll => tr("chat-timeline-enter-hint-send"),
    }
}

/// A search call's target: its `pattern` and the `path` it looked in.
pub(crate) fn grep_in(pattern: &str, path: &str) -> String {
    tr_with(
        "chat-timeline-grep-in",
        &[("pattern", pattern.into()), ("path", path.into())],
    )
}

/// A long tool input cut short: the `kept` lines and how many `more` there are.
pub(crate) fn input_more_lines(kept: &str, more: usize) -> String {
    format!(
        "{kept}\n{}",
        tr_with("chat-timeline-input-more-lines", &[("count", more.into())])
    )
}

/// A call row's sentence when it failed without saying why: its `verb`.
pub(crate) fn verb_failed(verb: &str) -> String {
    tr_with("chat-timeline-verb-failed", &[("verb", verb.into())])
}

/// A background task row's tooltip: the task's `id`.
pub(crate) fn task_tip(id: &str) -> String {
    tr_with("chat-timeline-task-tip", &[("id", id.into())])
}

/// Why a worktree merge was refused, from the daemon's refusal `code`, or
/// its own `reason` when the code is unknown.
pub(crate) fn worktree_why<'a>(code: Option<&str>, reason: Option<&'a str>) -> &'a str {
    match code {
        Some("conflicts") => tr("chat-timeline-worktree-why-conflicts"),
        Some("child_dirty") => tr("chat-timeline-worktree-why-child-dirty"),
        Some("root_dirty") => tr("chat-timeline-worktree-why-root-dirty"),
        Some("child_busy") => tr("chat-timeline-worktree-why-child-busy"),
        Some("nothing_to_merge") => tr("chat-timeline-worktree-why-nothing-to-merge"),
        Some("git_too_old") => tr("chat-timeline-worktree-why-git-too-old"),
        Some("not_live") => tr("chat-timeline-worktree-why-not-live"),
        _ => reason.unwrap_or(tr("chat-timeline-worktree-why-failed")),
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
