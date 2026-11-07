//! The Checks tab's words: the pull request and its pill, the sections,
//! the checks, the branch, a refresh that failed, and the actions.

use ensemblr_client::{RefreshProblem, ReviewView};
use ensemblr_core::review::comment::CommentAuthor;
use ensemblr_core::review::pr::{CheckState, PrPill};

use crate::model::review::checks::{Section, Tally};

/// A pull request's pill (DL §2.3).
pub(crate) const fn pill(pill: PrPill) -> &'static str {
    match pill {
        PrPill::Draft => "Draft",
        PrPill::Open => "Open",
        PrPill::Checking => "Checks running",
        PrPill::Failing => "Checks failing",
        PrPill::Ready => "Ready to merge",
        PrPill::Merged => "Merged",
        PrPill::Closed => "Closed",
    }
}

/// A section's heading.
pub(crate) const fn section(section: Section) -> &'static str {
    match section {
        Section::Checks => "Checks",
        Section::Comments => "Comments",
        Section::Todos => "Your todos",
        Section::Branch => "Branch",
        Section::Conflicts => "Conflicts",
    }
}

/// What an empty section says.
pub(crate) const fn empty(section: Section) -> &'static str {
    match section {
        Section::Checks => "GitHub reports no checks on this pull request.",
        Section::Comments => "No comments yet. Click a line's number in a diff to leave one.",
        Section::Todos => "Nothing to do.",
        Section::Branch => "",
        Section::Conflicts => "Nothing conflicts.",
    }
}

/// How the checks stand, in one line: `2 failing · 1 running · 9 passed`.
pub(crate) fn tally(tally: Tally) -> String {
    let parts = [
        (tally.failing, "failing"),
        (tally.running, "running"),
        (tally.passed, "passed"),
        (tally.skipped, "skipped"),
    ];
    parts
        .iter()
        .filter(|(count, _)| *count > 0)
        .map(|(count, what)| format!("{count} {what}"))
        .collect::<Vec<_>>()
        .join(" \u{b7} ")
}

/// A check's state, for its tooltip and accessible name.
pub(crate) const fn check(state: CheckState) -> &'static str {
    match state {
        CheckState::Pass => "Passed",
        CheckState::Fail => "Failed",
        CheckState::Pending => "Running",
        CheckState::Skipped => "Skipped",
        CheckState::Cancelled => "Cancelled",
    }
}

/// A check row's accessible name: its name and state.
pub(crate) fn check_label(name: &str, state: CheckState) -> String {
    format!("{name}: {}", check(state))
}

/// The pull request's line under its title: `#482 · head → base`.
pub(crate) fn branches(number: u64, head: &str, base: &str) -> String {
    format!("#{number} \u{b7} {head} \u{2192} {base}")
}

/// No pull request yet.
pub(crate) const NO_PR: &str = "No pull request yet.";
/// What the editor is for, with no pull request.
pub(crate) const NO_PR_NEXT: &str =
    "Write a title and description, or leave them empty and the agent writes them.";
/// The repository isn't on GitHub.
pub(crate) const NOT_GITHUB: &str =
    "This repository isn't on GitHub, so there's no pull request to follow.";
/// The tab is on its way.
pub(crate) const LOADING: &str = "Asking GitHub…";

/// The title field.
pub(crate) const TITLE_PLACEHOLDER: &str = "Title";
/// The description field.
pub(crate) const BODY_PLACEHOLDER: &str = "Description";

/// Why GitHub couldn't be asked, and since when the last good answer is
/// all there is: the tab never shows stale green.
pub(crate) fn refresh_failed(problem: RefreshProblem, since: &str) -> String {
    let why = match problem {
        RefreshProblem::GhUnavailable => "GitHub's CLI, gh, isn't installed or won't start",
        RefreshProblem::GhNotAuthenticated => "gh isn't signed in; run gh auth login",
        RefreshProblem::GhRateLimited { .. } => "GitHub is limiting requests",
        RefreshProblem::GhFailed => "gh failed, and Ensemblr's log says why",
    };
    format!("Can't ask GitHub: {why}. First failed {since}; what shows may be out of date.")
}

/// The buttons.
pub(crate) const CREATE_PR: &str = "Create pull request";
/// A draft instead.
pub(crate) const CREATE_DRAFT: &str = "Create draft";
/// On GitHub's own page.
pub(crate) const CREATE_MANUALLY: &str = "Create on GitHub";
/// The open pull request, with the editor's words.
pub(crate) const UPDATE_PR: &str = "Update pull request";
/// Out of draft.
pub(crate) const MARK_READY: &str = "Mark ready";
/// The merge dialog.
pub(crate) const MERGE: &str = "Merge…";
/// A Review Session.
pub(crate) const REVIEW: &str = "Review";
/// The failing checks, to the agent.
pub(crate) const FIX: &str = "Fix errors";
/// The conflicts, to the agent.
pub(crate) const RESOLVE: &str = "Resolve conflicts";
/// Ask GitHub now.
pub(crate) const REFRESH: &str = "Refresh";
pub(crate) const EDIT_PR: &str = "Edit title and description";
/// The pull request on GitHub.
pub(crate) const OPEN_ON_GITHUB: &str = "Open on GitHub";
/// A check's page.
pub(crate) const DETAILS: &str = "Details";
/// The comments, to the chat.
pub(crate) const ADD_ALL: &str = "Add all to chat";
/// Push.
pub(crate) const PUSH: &str = "Push branch";
/// Commit and push.
pub(crate) const COMMIT_PUSH: &str = "Commit and push";
/// The deployment preview.
pub(crate) const PREVIEW: &str = "Preview";
/// The preview's link.
pub(crate) const OPEN_PREVIEW: &str = "Open preview";

/// The new todo's field.
pub(crate) const TODO_PLACEHOLDER: &str = "Add a todo";
/// A todo's remove button.
pub(crate) const REMOVE_TODO: &str = "Remove";

/// The branch's facts.
pub(crate) fn uncommitted(files: u32) -> String {
    match files {
        0 => "Nothing uncommitted".to_owned(),
        1 => "1 file uncommitted".to_owned(),
        files => format!("{files} files uncommitted"),
    }
}

/// What a merge decision rests on, counted.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct MergeFacts<'a> {
    /// Commits ahead of the base, and the base.
    pub(crate) ahead: u32,
    pub(crate) base: &'a str,
    /// The checks.
    pub(crate) checks: Tally,
    /// Files that conflict.
    pub(crate) conflicts: usize,
    /// Local work a merge won't carry.
    pub(crate) uncommitted: u32,
    pub(crate) unpushed: u32,
    /// The user's todos not done yet.
    pub(crate) open_todos: usize,
    /// Threads not resolved.
    pub(crate) unresolved: usize,
}

/// The merge decision in one place, above the pull request's actions:
/// what blocks it or what it merges, then what it leaves open.
pub(crate) fn merge_summary(facts: &MergeFacts<'_>) -> (String, Option<String>) {
    let plural = |n: usize, one: &str, many: &str| {
        if n == 1 {
            format!("1 {one}")
        } else {
            format!("{n} {many}")
        }
    };
    let failing = facts.checks.failing as usize;
    let running = facts.checks.running as usize;
    let verdict = if facts.conflicts > 0 {
        format!(
            "Blocked by {}",
            plural(facts.conflicts, "conflicting file", "conflicting files")
        )
    } else if failing > 0 {
        format!(
            "Blocked by {}",
            plural(failing, "failing check", "failing checks")
        )
    } else if running > 0 {
        format!(
            "Waiting for {}",
            plural(running, "running check", "running checks")
        )
    } else {
        format!(
            "Merges {} into {}",
            plural(facts.ahead as usize, "commit", "commits"),
            facts.base
        )
    };
    let left = [
        excluded_parts(facts.uncommitted, facts.unpushed)
            .map(|parts| format!("leaves out {parts}")),
        (facts.open_todos > 0).then(|| plural(facts.open_todos, "open todo", "open todos")),
        (facts.unresolved > 0).then(|| {
            plural(
                facts.unresolved,
                "unresolved comment",
                "unresolved comments",
            )
        }),
    ];
    let left: Vec<String> = left.into_iter().flatten().collect();
    let details = (!left.is_empty()).then(|| {
        let line = left.join(" \u{b7} ");
        let mut chars = line.chars();
        chars.next().map_or_else(String::new, |first| {
            first.to_uppercase().chain(chars).collect()
        })
    });
    (verdict, details)
}

/// Local work a merge won't carry, `None` when there is none:
/// `3 uncommitted files and 1 unpushed commit`.
fn excluded_parts(files: u32, commits: u32) -> Option<String> {
    let files = match files {
        0 => None,
        1 => Some("1 uncommitted file".to_owned()),
        n => Some(format!("{n} uncommitted files")),
    };
    let commits = match commits {
        0 => None,
        1 => Some("1 unpushed commit".to_owned()),
        n => Some(format!("{n} unpushed commits")),
    };
    let parts: Vec<String> = [files, commits].into_iter().flatten().collect();
    (!parts.is_empty()).then(|| parts.join(" and "))
}

/// What the pull request leaves out, beside its merge controls: local work
/// a merge won't carry; `None` when there is none.
pub(crate) fn excluded(files: u32, commits: u32) -> Option<String> {
    excluded_parts(files, commits).map(|parts| format!("Not in this merge: {parts}."))
}

/// Commits the upstream doesn't have.
pub(crate) fn unpushed(commits: u32, upstream: Option<&str>) -> String {
    match (upstream, commits) {
        (None, _) => "Not pushed yet".to_owned(),
        (Some(upstream), 0) => format!("Up to date with {upstream}"),
        (Some(upstream), 1) => format!("1 commit not pushed to {upstream}"),
        (Some(upstream), commits) => format!("{commits} commits not pushed to {upstream}"),
    }
}

/// The branch against its base.
pub(crate) fn against(base: &str, ahead: u32, behind: u32) -> String {
    format!("{ahead} ahead, {behind} behind {base}")
}

/// A conflict's kind, after its file.
pub(crate) const fn conflict(in_progress: bool) -> &'static str {
    if in_progress {
        "Unmerged"
    } else {
        "Conflicts with the base"
    }
}

/// Who wrote a comment: You, the agent's Session, or @login.
pub(crate) fn author(author: &CommentAuthor, session: Option<&str>) -> String {
    match author {
        CommentAuthor::User => "You".to_owned(),
        CommentAuthor::Agent { .. } => session.unwrap_or("Agent").to_owned(),
        CommentAuthor::Github { login, .. } => format!("@{login}"),
    }
}

/// A comment's place, under its author: `src/main.rs:42`, or the file.
pub(crate) fn place(path: &str, line: Option<u32>) -> String {
    line.map_or_else(|| path.to_owned(), |line| format!("{path}:{}", line + 1))
}

/// An outdated comment's pill.
pub(crate) const OUTDATED: &str = "Outdated";
/// A resolved thread's pill.
pub(crate) const RESOLVED: &str = "Resolved";

/// How many threads are unresolved, for the Comments heading.
pub(crate) fn unresolved(review: &ReviewView) -> String {
    let count = crate::model::review::checks::unresolved(review);
    if count == 0 {
        String::new()
    } else {
        format!("{count} unresolved")
    }
}

/// A fold's count row.
pub(crate) fn fold(fold: crate::model::review::checks::Fold) -> String {
    use crate::model::review::checks::Fold;
    match fold {
        Fold::Passed(1) => "1 passed or skipped".to_owned(),
        Fold::Passed(count) => format!("{count} passed or skipped"),
        Fold::Resolved(1) => "1 resolved thread".to_owned(),
        Fold::Resolved(count) => format!("{count} resolved threads"),
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_merge_says_what_local_work_it_leaves_out() {
        assert_eq!(super::excluded(0, 0), None);
        assert_eq!(
            super::excluded(3, 1).as_deref(),
            Some("Not in this merge: 3 uncommitted files and 1 unpushed commit.")
        );
    }

    use crate::model::review::checks::Tally;

    #[test]
    fn the_merge_summary_says_what_blocks_then_what_stays_open() {
        let facts = super::MergeFacts {
            ahead: 6,
            base: "main",
            checks: Tally {
                passed: 6,
                skipped: 1,
                ..Tally::default()
            },
            uncommitted: 3,
            unpushed: 2,
            open_todos: 2,
            unresolved: 4,
            ..super::MergeFacts::default()
        };
        assert_eq!(
            super::merge_summary(&facts),
            (
                "Merges 6 commits into main".to_owned(),
                Some(
                    "Leaves out 3 uncommitted files and 2 unpushed commits \u{b7} 2 open todos \u{b7} 4 unresolved comments"
                        .to_owned()
                )
            )
        );
        let failing = super::MergeFacts {
            checks: Tally {
                failing: 1,
                running: 2,
                ..Tally::default()
            },
            ..super::MergeFacts::default()
        };
        assert_eq!(
            super::merge_summary(&failing),
            ("Blocked by 1 failing check".to_owned(), None)
        );
        let conflicted = super::MergeFacts {
            conflicts: 2,
            ..failing
        };
        assert_eq!(
            super::merge_summary(&conflicted).0,
            "Blocked by 2 conflicting files"
        );
    }

    use super::{tally, unpushed};

    #[test]
    fn a_tally_names_only_what_there_is() {
        let some = Tally {
            failing: 2,
            running: 0,
            passed: 9,
            skipped: 0,
        };
        assert_eq!(tally(some), "2 failing \u{b7} 9 passed");
        assert_eq!(tally(Tally::default()), "");
    }

    #[test]
    fn the_branch_says_where_it_stands_against_its_upstream() {
        assert_eq!(unpushed(0, None), "Not pushed yet");
        assert_eq!(unpushed(0, Some("origin/x")), "Up to date with origin/x");
        assert_eq!(
            unpushed(2, Some("origin/x")),
            "2 commits not pushed to origin/x"
        );
    }
}
