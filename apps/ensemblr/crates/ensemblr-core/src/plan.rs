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
    /// Plan Mode went off while it waited or was being refined.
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
pub fn title_of(title: Option<&str>, plan: &str) -> String {
    let named = title.map(str::trim).filter(|title| !title.is_empty());
    let heading = || {
        plan.lines()
            .map(str::trim)
            .find_map(|line| line.strip_prefix('#'))
            .map(|line| line.trim_start_matches('#').trim())
            .filter(|heading| !heading.is_empty())
    };
    let first = || plan.lines().map(str::trim).find(|line| !line.is_empty());
    let title = named.or_else(heading).or_else(first).unwrap_or_default();
    title
        .chars()
        .take(TITLE_MAX)
        .collect::<String>()
        .trim_end()
        .to_owned()
}

/// The file name of a plan first submitted at `stamp` (`YYYYMMDD-HHmm`, the
/// daemon's local time) with `title`: `<stamp>-<slug>.md`, the slug
/// lowercase ASCII letters, digits and `-`, at most [`SLUG_MAX`], `plan`
/// when nothing is left; a name `taken` says is used gets `-2`, `-3` and so
/// on before `.md`.
#[must_use]
pub fn plan_file_name(stamp: &str, title: &str, taken: impl Fn(&str) -> bool) -> String {
    let mut slug = String::new();
    for character in title.chars() {
        if character.is_ascii_alphanumeric() {
            slug.push(character.to_ascii_lowercase());
        } else if !slug.is_empty() && !slug.ends_with('-') {
            slug.push('-');
        }
    }
    slug.truncate(SLUG_MAX);
    let slug = match slug.trim_end_matches('-') {
        "" => "plan",
        slug => slug,
    };
    let first = format!("{stamp}-{slug}.md");
    if !taken(&first) {
        return first;
    }
    (2..=u32::MAX)
        .map(|count| format!("{stamp}-{slug}-{count}.md"))
        .find(|name| !taken(name))
        .unwrap_or(first)
}

#[cfg(test)]
mod tests {
    use super::{TITLE_MAX, plan_file_name, title_of};

    #[test]
    fn a_title_is_the_named_one_else_the_first_heading_else_the_first_line() {
        let plan = "\n  Intro words\n## Sort the receipts\n# Later";

        assert_eq!(title_of(Some("  Named "), plan), "Named");
        assert_eq!(title_of(Some(" "), plan), "Sort the receipts");
        assert_eq!(title_of(None, "\n\n  First line\nsecond"), "First line");
        assert_eq!(title_of(None, ""), "");
        let long = "é".repeat(TITLE_MAX + 5);
        assert_eq!(title_of(None, &long).chars().count(), TITLE_MAX);
    }

    #[test]
    fn a_plans_file_is_its_stamp_and_slug_and_a_clash_counts_up() {
        let free = |_: &str| false;

        assert_eq!(
            plan_file_name("20261025-1400", "Sort the Receipts: v2!", free),
            "20261025-1400-sort-the-receipts-v2.md"
        );
        assert_eq!(
            plan_file_name("20261025-1400", "¿Qué?", free),
            "20261025-1400-qu.md"
        );
        assert_eq!(
            plan_file_name("20261025-1400", "!!!", free),
            "20261025-1400-plan.md"
        );
        let long = plan_file_name("20261025-1400", &"word ".repeat(30), free);
        assert!(long.len() <= "20261025-1400-.md".len() + 48 && !long.contains("-.md"));
        let taken = |name: &str| name.ends_with("-x.md") || name.ends_with("-x-2.md");
        assert_eq!(
            plan_file_name("20261025-1400", "x", taken),
            "20261025-1400-x-3.md"
        );
    }
}
