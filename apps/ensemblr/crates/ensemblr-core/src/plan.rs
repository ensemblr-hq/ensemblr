//! A planning Session's plan (phase 11; Ensemblr 0.2 ADR 0044 §6–7): saved
//! by the daemon to `<worktree>/.context/plans/<YYYYMMDD-HHmm>-<slug>.md`,
//! one file per Session, each revision rewriting it; its review state is a
//! Session record ([`crate::modes::ModeEvent`]).
//!
//! The file's frontmatter keeps Ensemblr 0.2's keys (ADR 0107): `title`,
//! `agentSessionId`, `workspaceId`, `createdAt`, `updatedAt`, `revision`.

use serde::{Deserialize, Serialize};

use crate::id::SessionId;

/// Where plans are saved, relative to the worktree.
pub const PLAN_DIR: &str = ".context/plans";

/// The longest title, in characters.
pub const TITLE_MAX: usize = 80;

/// The longest plan, in characters (phase 12's `exit_plan_mode`, row 54).
pub const PLAN_MAX: usize = 60_000;

/// The longest slug in a plan's file name, in characters.
pub const SLUG_MAX: usize = 48;

/// What the user decided on a plan.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "decision", rename_all = "snake_case")]
pub enum PlanDecision {
    /// Approve: Plan Mode goes off, and a turn implements it.
    Approved,
    /// Refine: the composer unlocks, and the agent revises it.
    Refining,
    /// Hand off: a new Session in the same Workspace implements it.
    HandedOff {
        /// The new Session.
        to: SessionId,
    },
    /// Plan Mode went off while it waited.
    Dismissed,
}

/// Where a Session's plan stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum PlanState {
    /// It waits for the user's review: the Session is Needs you, and its
    /// composer is locked.
    Pending,
    /// The user asked for changes.
    Refining,
    /// The user approved it.
    Approved,
    /// Another Session implements it.
    HandedOff {
        /// That Session.
        to: SessionId,
    },
    /// It was dismissed.
    Dismissed,
}

impl PlanState {
    /// The state `decision` leaves a plan in.
    #[must_use]
    pub const fn of(decision: PlanDecision) -> Self {
        match decision {
            PlanDecision::Approved => Self::Approved,
            PlanDecision::Refining => Self::Refining,
            PlanDecision::HandedOff { to } => Self::HandedOff { to },
            PlanDecision::Dismissed => Self::Dismissed,
        }
    }
}

/// A Session's plan, as its record and its detail hold it: the Markdown
/// stays in the file and in the timeline's `Plan` entry.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct PlanRecord {
    /// The file, relative to the worktree.
    pub path: String,
    /// Its title.
    pub title: String,
    /// Its revision, from 1.
    pub revision: u32,
    /// Where it stands.
    pub state: PlanState,
}

/// A plan's title: `title` when the call named one, else the plan's first
/// Markdown heading, else its first line that isn't blank; trimmed and cut
/// to [`TITLE_MAX`] characters on a character boundary.
#[must_use]
#[expect(
    clippy::unimplemented,
    reason = "phase 11 step 0: Builder B implements"
)]
pub fn title_of(title: Option<&str>, plan: &str) -> String {
    let _ = (title, plan);
    unimplemented!("phase 11, Builder B")
}

/// The file name of a plan first submitted at `stamp` (`YYYYMMDD-HHmm`, the
/// daemon's local time) with `title`: `<stamp>-<slug>.md`, the slug
/// lowercase ASCII letters, digits and `-`, at most [`SLUG_MAX`], `plan`
/// when nothing is left; a name `taken` says is used gets `-2`, `-3` and so
/// on before `.md`.
#[must_use]
#[expect(
    clippy::unimplemented,
    reason = "phase 11 step 0: Builder B implements"
)]
pub fn plan_file_name(stamp: &str, title: &str, taken: impl Fn(&str) -> bool) -> String {
    let _ = (stamp, title, taken("plan.md"));
    unimplemented!("phase 11, Builder B")
}
