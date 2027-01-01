//! A Session's timeline: what it said and did, entry by entry. The daemon
//! keeps it in a local table (`timeline`, never synced: phase 6 Q4) and
//! sends it to clients; text still being written is never an entry, only
//! a live block on the wire (ADR 0108).
//!
//! Phase 5 seeded these kinds; phase 6 refined them, append only: an entry
//! is never changed once written. A tool call and its result are two
//! entries, paired by the call's id; the fields phase 6 added default when
//! a phase 5 row is read. Where a branch at a user prompt forks is the
//! daemon's own table (`branch_points`), not part of the entry.

use std::path::PathBuf;

use ensemblr_base::harness_activity::{BackgroundKind, BackgroundOutcome, BackgroundOutput};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::attachment::Attachment;
use crate::checkpoint::{CheckpointProblem, TurnId};
use crate::failure::{ConnectorTrouble, ContinueBy, FailureDetail, WarningSource};
use crate::message::{PromptId, Token};
use crate::modes::SessionModes;
use crate::permission::{ApprovalAnswer, AskReason, RefuseReason};
use crate::plan::PlanDecision;

pub use ensemblr_base::TurnFailure;

/// An entry's place in its Session's timeline, from 1.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct TimelineSeq(pub u64);

/// One entry of a Session's timeline.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TimelineEntry {
    /// Its place.
    pub seq: TimelineSeq,
    /// The turn it belongs to, from 1: each prompt starts one.
    pub turn: u32,
    /// When the daemon recorded it, in milliseconds since the Unix epoch.
    pub at: i64,
    /// The Subagent call it came from, for a Subagent's own work.
    pub parent_call: Option<String>,
    /// What it is.
    pub kind: EntryKind,
}

/// What an entry is.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum EntryKind {
    /// What the user sent.
    UserPrompt {
        /// The prompt, as the user wrote it: never the turn's preamble,
        /// each attachment's own text in its place.
        text: String,
        /// It was sent into the turn that ran (Steer), rather than
        /// starting one.
        #[serde(default)]
        steered: bool,
        /// The attachments in `text`, in order (phase 8).
        #[serde(default)]
        tokens: Vec<Token>,
        /// The stored text pinned above it (phase 8).
        #[serde(default)]
        tray: Vec<Attachment>,
        /// The Session's linked directories when it was sent (phase 11).
        #[serde(default)]
        linked: Vec<PathBuf>,
        /// The checkpoint taken as its turn started, which a restore puts
        /// back (phase 11); `None` for a Steer, or when none was taken.
        #[serde(default)]
        checkpoint: Option<TurnId>,
        /// The id the client that sent it picked (r12), which it matches
        /// its pending copy by; `None` for a prompt sent without one (an
        /// older client, the CLI, an agent) and before r12.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        prompt_id: Option<PromptId>,
        /// Who armed the Continue at reset that sent it, if any.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        continued_by: Option<ContinueBy>,
    },
    /// A finished block of the answer.
    Text {
        /// The text.
        text: String,
        /// The turn was stopped while this was being written: it is cut off.
        #[serde(default)]
        incomplete: bool,
    },
    /// A finished thinking block.
    Thinking {
        /// The thinking.
        text: String,
        /// The turn was stopped while this was being written.
        #[serde(default)]
        incomplete: bool,
    },
    /// A tool call, with its whole input.
    ToolCall {
        /// The call's id, as the Harness gave it.
        call: String,
        /// The tool.
        tool: String,
        /// Its input.
        input: Value,
    },
    /// A tool call's result.
    ToolResult {
        /// The call's id.
        call: String,
        /// What it returned, cut to [`TOOL_OUTPUT_MAX`] bytes.
        output: String,
        /// Whether it failed or was refused.
        is_error: bool,
        /// Whether `output` was cut.
        truncated: bool,
    },
    /// A Subagent started, from the call that launched it.
    SubagentStarted {
        /// The launching call's id.
        call: String,
        /// What it was asked to do.
        description: String,
    },
    /// A Subagent ended.
    SubagentEnded {
        /// The launching call's id.
        call: String,
        /// How.
        outcome: SubagentOutcome,
        /// What it reported.
        summary: String,
    },
    /// Non-Subagent background work started or ended.
    Background {
        /// The task's Harness id.
        id: String,
        /// What kind of task it was.
        kind: BackgroundKind,
        /// What the task was doing, if recorded.
        #[serde(default)]
        description: String,
        /// The daemon token for the run, if recorded.
        #[serde(default)]
        run: Option<String>,
        /// The lifecycle event.
        phase: BackgroundPhase,
    },
    /// Output printed by a command such as `/usage`.
    CommandOutput {
        /// The command, without its slash, when the Harness names it.
        command: Option<String>,
        /// What it printed, bounded by [`TOOL_OUTPUT_MAX`] bytes.
        markdown: String,
    },
    /// The agent's task list, as it last wrote it.
    TaskList {
        /// The tasks, in order.
        items: Vec<TaskItem>,
    },
    /// The daemon asks the user before a tool runs: the Workspace's
    /// Permission mode didn't settle it (ADR 0109).
    ApprovalRequested {
        /// The request's id, as the Harness gave it.
        request: String,
        /// The tool.
        tool: String,
        /// Its input.
        input: Value,
        /// Why the user is asked.
        #[serde(default)]
        reason: AskReason,
    },
    /// The Harness withdrew its request.
    ApprovalWithdrawn {
        /// The request's id.
        request: String,
    },
    /// The user answered a request.
    ApprovalAnswered {
        /// The request's id.
        request: String,
        /// The answer.
        answer: ApprovalAnswer,
    },
    /// The daemon refused a tool call without asking: the Permission mode
    /// doesn't allow it.
    ToolRefused {
        /// The request's id.
        request: String,
        /// The tool.
        tool: String,
        /// Why.
        reason: RefuseReason,
    },
    /// The agent asks the user Questions and waits.
    QuestionAsked {
        /// The request's id.
        request: String,
        /// The Questions, in order.
        questions: Vec<QuestionItem>,
    },
    /// The user answered the Questions, or declined to.
    QuestionAnswered {
        /// The request's id.
        request: String,
        /// Each Question's answer as the agent got it, in order; `None`
        /// for one left unanswered.
        answers: Vec<Option<String>>,
        /// The user declined to answer.
        declined: bool,
    },
    /// A planning Session submitted its plan, or a revision of it (phase
    /// 11): built from what it submitted, never from its prose.
    Plan {
        /// Its title.
        title: String,
        /// Its file, relative to the worktree.
        path: String,
        /// Its revision, from 1.
        revision: u32,
        /// The plan.
        markdown: String,
    },
    /// The user decided on the plan (phase 11).
    PlanDecided {
        /// What they decided.
        decision: PlanDecision,
    },
    /// Something happened to the Session that isn't the agent's work.
    Notice {
        /// What.
        notice: SessionNotice,
        /// The Harness’s detail about the notice, when available.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        detail: Option<FailureDetail>,
    },
    /// The turn failed, or was interrupted.
    Failure {
        /// Why.
        failure: TurnFailure,
        /// The Harness’s detail about the failure, when available.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        detail: Option<FailureDetail>,
    },
}

/// A lifecycle event for background work.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum BackgroundPhase {
    /// The task started.
    Started,
    /// The task ended.
    Ended {
        /// How it ended.
        outcome: BackgroundOutcome,
        /// What the task reported beyond its name and its outcome; an end
        /// recorded before ADR 0330 holds the Harness's whole sentence.
        summary: String,
        /// What the daemon kept of the run; `None` for an end recorded before
        /// it kept anything (ADR 0330).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        kept: Option<Box<KeptRun>>,
    },
}

/// What the timeline keeps of a background task that ended, so its row still
/// says it once the Harness forgot the task.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeptRun {
    /// The command it ran, when known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub command: Option<String>,
    /// The command's exit code, when the Harness reported one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exit_code: Option<i32>,
    /// How long it ran, in milliseconds, when its start is known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub duration_ms: Option<u64>,
    /// The end of what it printed, at most [`BACKGROUND_OUTPUT_MAX`] bytes of
    /// plain text, empty when it printed nothing; `None` when it couldn't be
    /// read.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub output: Option<BackgroundOutput>,
}

/// One Question the agent asks.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuestionItem {
    /// Its short label, possibly empty.
    pub header: String,
    /// The Question.
    pub question: String,
    /// More than one option may be picked.
    pub multi_select: bool,
    /// The options offered, in order; the user may also answer in their
    /// own words.
    pub options: Vec<QuestionChoice>,
}

/// One option of a Question.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuestionChoice {
    /// What it says.
    pub label: String,
    /// What it means, possibly empty.
    pub description: String,
    /// A mockup, snippet or comparison to show beside it, in Markdown or as a
    /// drawing. A Question that waits carries it; the history leaves it out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preview: Option<String>,
}

/// What a [`EntryKind::Notice`] says (ADR 0115: a code).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "code", rename_all = "snake_case")]
pub enum SessionNotice {
    /// The Harness compacted the conversation to free its context window.
    Compacted,
    /// The Harness confirmed a new or edited goal.
    GoalSet {
        /// The goal's objective.
        objective: String,
    },
    /// The goal was cleared.
    GoalCleared,
    /// The goal was reached.
    GoalReached,
    /// The goal was paused.
    GoalPaused,
    /// The goal resumed.
    GoalResumed,
    /// A message wasn't sent: it opens with a bundled Factory command the
    /// Harness didn't load in this Session.
    CommandUnavailable {
        /// The command, without its slash.
        command: String,
    },
    /// A queued message wasn't sent: the Session plans and its Harness has no
    /// connection to Ensemblr's plan tool. The queue is held.
    PlanToolDisconnected,
    /// A Steer the Harness couldn't take went into the queue instead.
    SteerQueued,
    /// The turn ended because its plan was submitted (phase 11).
    PlanSubmitted,
    /// The turn's checkpoint wasn't recorded; the turn went ahead.
    CheckpointFailed {
        /// Why.
        problem: CheckpointProblem,
    },
    /// The user put the Workspace's files back to how they were before the
    /// turn whose checkpoint is `turn`.
    CheckpointRestored {
        /// The checkpoint.
        turn: TurnId,
    },
    /// The Session's linked directories changed, and the Harness has them
    /// from this turn on.
    LinkedDirectoriesApplied,
    /// The Session's modes changed.
    ModesChanged {
        /// Its modes now.
        modes: SessionModes,
        /// Its modes before, so the divider names only what changed: an
        /// entry recorded before it was kept reads both off.
        #[serde(default)]
        before: SessionModes,
    },
    /// The Harness could not compact the conversation.
    CompactionFailed,
    /// A Connector failed to start or needs sign-in.
    ConnectorDown {
        /// Which Connector.
        name: String,
        /// Why the Connector is down.
        trouble: ConnectorTrouble,
    },
    /// The Harness reported a warning that did not fail the turn.
    HarnessWarning {
        /// What produced the warning.
        source: WarningSource,
        /// The name reported by the source, when available.
        #[serde(default)]
        name: Option<String>,
    },
}

/// The most of a tool's output an entry keeps, in bytes (16 KiB). Cut on a
/// character boundary.
pub const TOOL_OUTPUT_MAX: usize = 16 * 1024;

/// The most of a finished background task's output an entry keeps, in bytes
/// (8 KiB): its end, cut on a character boundary.
pub const BACKGROUND_OUTPUT_MAX: usize = 8 * 1024;

impl EntryKind {
    /// The code the `timeline` table's `kind` column holds: the serde tag.
    #[must_use]
    pub const fn code(&self) -> &'static str {
        match self {
            Self::UserPrompt { .. } => "user_prompt",
            Self::Text { .. } => "text",
            Self::Thinking { .. } => "thinking",
            Self::ToolCall { .. } => "tool_call",
            Self::ToolResult { .. } => "tool_result",
            Self::SubagentStarted { .. } => "subagent_started",
            Self::SubagentEnded { .. } => "subagent_ended",
            Self::Background { .. } | Self::CommandOutput { .. } | Self::TaskList { .. } => {
                self.activity_code()
            }
            Self::ApprovalRequested { .. } => "approval_requested",
            Self::ApprovalWithdrawn { .. } => "approval_withdrawn",
            Self::ApprovalAnswered { .. } => "approval_answered",
            Self::ToolRefused { .. } => "tool_refused",
            Self::QuestionAsked { .. } => "question_asked",
            Self::QuestionAnswered { .. } => "question_answered",
            Self::Plan { .. } => "plan",
            Self::PlanDecided { .. } => "plan_decided",
            Self::Notice { .. } => "notice",
            Self::Failure { .. } => "failure",
        }
    }

    /// Returns the storage tag for the background, command output, or task
    /// list variant selected by `code`.
    const fn activity_code(&self) -> &'static str {
        match self {
            Self::Background { .. } => "background",
            Self::CommandOutput { .. } => "command_output",
            _ => "task_list",
        }
    }
}

/// How a Subagent ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SubagentOutcome {
    /// It finished.
    Completed,
    /// It was stopped.
    Stopped,
    /// It failed.
    Failed,
}

/// One task of a task list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TaskItem {
    /// What it is.
    pub content: String,
    /// Where it stands.
    pub status: TaskStatus,
    /// What the agent shows while it works on it, "Writing the parser".
    pub active_form: String,
}

/// Where a task stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TaskStatus {
    /// Not started.
    Pending,
    /// Under way.
    InProgress,
    /// Done.
    Completed,
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::{EntryKind, TimelineEntry, TimelineSeq, TurnFailure};

    /// The row of a background task that ended before the daemon kept anything
    /// of it (ADR 0330) still reads, and is written back as it was.
    #[test]
    fn an_end_recorded_before_its_run_was_kept_still_reads() {
        let old = json!({
            "type": "background", "id": "b1", "kind": "shell", "description": "Run the suite",
            "run": null,
            "phase": {"type": "ended", "outcome": "completed", "summary": "All passed"},
        });

        let kind: EntryKind = serde_json::from_value(old.clone()).unwrap();

        assert!(matches!(&kind, EntryKind::Background {
            phase: super::BackgroundPhase::Ended { kept: None, summary, .. }, ..
        } if summary == "All passed"));
        assert_eq!(serde_json::to_value(&kind).unwrap(), old);
    }

    #[test]
    fn an_entry_is_written_with_its_kind_tagged_by_type() {
        let entry = TimelineEntry {
            seq: TimelineSeq(3),
            turn: 1,
            at: 1_700_000_000_000,
            parent_call: Some("call-2".to_owned()),
            kind: EntryKind::Failure {
                failure: TurnFailure::Crash { exit: Some(101) },
                detail: None,
            },
        };

        let json = serde_json::to_value(&entry).unwrap();

        assert_eq!(
            json,
            json!({
                "seq": 3, "turn": 1, "at": 1_700_000_000_000_i64, "parent_call": "call-2",
                "kind": {"type": "failure", "failure": {"code": "crash", "exit": 101}},
            })
        );
        assert_eq!(json["kind"]["type"], entry.kind.code());
        assert_eq!(
            serde_json::from_value::<TimelineEntry>(json).unwrap(),
            entry
        );
    }

    #[test]
    fn a_phase_5_entry_reads_with_the_fields_phase_6_added_defaulted() {
        let row = json!({
            "seq": 1, "turn": 1, "at": 0, "parent_call": null,
            "kind": {"type": "text", "text": "Done."},
        });

        let entry = serde_json::from_value::<TimelineEntry>(row).unwrap();

        assert_eq!(
            entry.kind,
            EntryKind::Text {
                text: "Done.".to_owned(),
                incomplete: false
            }
        );
    }
}

#[cfg(test)]
mod phase_23_tests {
    use serde_json::json;

    use super::{
        ConnectorTrouble, ContinueBy, EntryKind, FailureDetail, SessionNotice, TimelineEntry,
        TurnFailure, WarningSource,
    };
    use crate::failure::{CancelledBy, DetailSource, Limit};

    #[test]
    fn turn_failure_codes_round_trip_with_their_details() {
        let detail = FailureDetail::new(DetailSource::Provider, "Busy", Some(503)).map(|detail| {
            FailureDetail {
                cut: true,
                ..detail
            }
        });
        for failure in [
            TurnFailure::AccountBlocked,
            TurnFailure::ProviderUnavailable,
            TurnFailure::InvalidRequest,
            TurnFailure::ModelUnavailable,
            TurnFailure::ContextFull,
            TurnFailure::LimitReached {
                limit: Limit::Output,
            },
            TurnFailure::LimitReached {
                limit: Limit::Turns,
            },
            TurnFailure::LimitReached {
                limit: Limit::Spend,
            },
            TurnFailure::LimitReached {
                limit: Limit::Attempts,
            },
            TurnFailure::Cancelled {
                by: CancelledBy::Harness,
            },
            TurnFailure::Cancelled {
                by: CancelledBy::Hook,
            },
        ] {
            let entry = EntryKind::Failure {
                failure,
                detail: detail.clone(),
            };
            let value = serde_json::to_value(&entry).unwrap();
            assert_eq!(serde_json::from_value::<EntryKind>(value).unwrap(), entry);
        }
    }

    #[test]
    fn notice_codes_round_trip_with_their_details() {
        let warnings = [
            WarningSource::Hook,
            WarningSource::Extension,
            WarningSource::Config,
            WarningSource::Harness,
        ]
        .into_iter()
        .map(|source| SessionNotice::HarnessWarning {
            source,
            name: Some("Check".to_owned()),
        });
        let connector = [ConnectorTrouble::Failed, ConnectorTrouble::NeedsSignIn]
            .into_iter()
            .map(|trouble| SessionNotice::ConnectorDown {
                name: "Calendar".to_owned(),
                trouble,
            });
        let detail = FailureDetail::new(DetailSource::Harness, "Failed", None);
        for notice in std::iter::once(SessionNotice::CompactionFailed)
            .chain(warnings)
            .chain(connector)
        {
            let entry = EntryKind::Notice {
                notice,
                detail: detail.clone(),
            };
            let value = serde_json::to_value(&entry).unwrap();
            assert_eq!(serde_json::from_value::<EntryKind>(value).unwrap(), entry);
        }
    }

    #[test]
    fn old_timeline_entries_default_new_fields_and_continues_round_trip() {
        let value = json!({
            "seq": 1, "turn": 1, "at": 0, "parent_call": null,
            "kind": {"type": "user_prompt", "text": "Continue"},
        });
        let old = serde_json::from_value::<TimelineEntry>(value.clone()).unwrap();
        assert!(matches!(
            old.kind,
            EntryKind::UserPrompt {
                continued_by: None,
                ..
            }
        ));
        for by in [ContinueBy::User, ContinueBy::Afk] {
            let mut value = value.clone();
            value["kind"]["continued_by"] = serde_json::to_value(by).unwrap();
            let current = serde_json::from_value::<TimelineEntry>(value).unwrap();
            assert!(
                matches!(current.kind, EntryKind::UserPrompt { continued_by: Some(sender), .. } if sender == by)
            );
            let encoded = serde_json::to_value(&current).unwrap();
            assert_eq!(
                serde_json::from_value::<TimelineEntry>(encoded).unwrap(),
                current
            );
        }

        let old_notice = json!({"type":"notice", "notice":{"code":"compacted"}});
        assert_eq!(
            serde_json::from_value::<EntryKind>(old_notice).unwrap(),
            EntryKind::Notice {
                notice: SessionNotice::Compacted,
                detail: None
            },
        );
    }
}
