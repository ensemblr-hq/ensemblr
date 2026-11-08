//! The Checks tab's rows (plan §1.7): the pull request and what to do
//! next, the title and description, then one group of what blocks it
//! (its checks failing first, the conflicts), the comments unresolved
//! first, the todos, and the branch and the preview folded into details. Its one question is "can this
//! be merged, and if not, what is in the way?", so the pull request's
//! state and its next action lead.

use ensemblr_client::{ChecksView, ReviewView};
use ensemblr_core::review::pr::{Check, CheckState, PrPill, PrState};

/// A section of the tab.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Section {
    /// The checks.
    Checks,
    /// The comments, Ensemblr's and GitHub's.
    Comments,
    /// The user's todos.
    Todos,
    /// The branch, shown open while there is no pull request.
    Branch,
    /// The files that conflict.
    Conflicts,
}

/// The next thing to do with the pull request: the header's one primary.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Next {
    /// The repository isn't on GitHub: nothing.
    NotGithub,
    /// No pull request yet, or the last was merged or closed.
    Create,
    /// A draft: take it out of draft first.
    MarkReady,
    /// Its checks still run: wait, or merge anyway from the dialog.
    Wait,
    /// A check failed: ask the agent to fix it.
    Fix,
    /// It conflicts with its base: resolve that first.
    Resolve,
    /// Ready to merge: the one blue (DL §2.3).
    Merge,
}

/// One row of the tab.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ChecksRow {
    /// The pull request, its pill and next action; or why there is none.
    Pull,
    /// The title and description editor.
    Editor,
    /// A section's heading.
    Heading(Section),
    /// A check, by its index in the snapshot's checks.
    Check(usize),
    /// One of Ensemblr's comments, by its index in the review.
    Comment(usize),
    /// One of GitHub's threads, by its index in the review.
    Github(usize),
    /// A todo, by its index.
    Todo(usize),
    /// Where a new todo is written.
    NewTodo,
    /// The branch: uncommitted, unpushed, upstream, ahead and behind.
    Branch,
    /// A conflicted file, by its index in the in-progress list then the
    /// against-base list.
    Conflict(usize),
    /// The deployment preview's link.
    Preview,
    /// A section with nothing in it, with its one sentence.
    Empty(Section),
    /// A count that stands for rows folded under it: passed checks, or
    /// resolved threads.
    Fold(Fold),
}

/// What a fold holds, and how many.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Fold {
    /// Passed and skipped checks.
    Passed(usize),
    /// Resolved threads.
    Resolved(usize),
    /// The branch, and the deployment preview when there is one.
    Details {
        /// Whether a preview is folded here too.
        preview: bool,
    },
}

/// Which folds the user opened: closed, the tab leads with what still
/// needs work.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Opened {
    /// The passed checks.
    pub(crate) passed: bool,
    /// The resolved threads.
    pub(crate) resolved: bool,
    /// The branch and the preview.
    pub(crate) details: bool,
}

/// How a pull request's checks stand.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Tally {
    /// Failed or cancelled.
    pub(crate) failing: u32,
    /// Queued or running.
    pub(crate) running: u32,
    /// Passed.
    pub(crate) passed: u32,
    /// Skipped.
    pub(crate) skipped: u32,
}

/// `checks`, tallied.
pub(crate) fn tally(checks: &[Check]) -> Tally {
    checks.iter().fold(Tally::default(), |mut tally, check| {
        match check.state {
            CheckState::Fail | CheckState::Cancelled => tally.failing += 1,
            CheckState::Pending => tally.running += 1,
            CheckState::Pass => tally.passed += 1,
            CheckState::Skipped => tally.skipped += 1,
        }
        tally
    })
}

/// The order checks show in: failing first, then running, passed,
/// skipped; by name within each.
pub(crate) fn ordered(checks: &[Check]) -> Vec<usize> {
    let rank = |state: CheckState| match state {
        CheckState::Fail | CheckState::Cancelled => 0,
        CheckState::Pending => 1,
        CheckState::Pass => 2,
        CheckState::Skipped => 3,
    };
    let mut order: Vec<(usize, &Check)> = checks.iter().enumerate().collect();
    order.sort_by(|(_, a), (_, b)| {
        rank(a.state)
            .cmp(&rank(b.state))
            .then_with(|| a.name.cmp(&b.name))
    });
    order.into_iter().map(|(index, _)| index).collect()
}

/// What to do next with `checks`' pull request.
pub(crate) fn next(checks: &ChecksView) -> Next {
    if !checks.github {
        return Next::NotGithub;
    }
    let conflicting =
        !checks.conflicts.in_progress.is_empty() || !checks.conflicts.against_base.is_empty();
    match (&checks.pr, checks.pill) {
        (None, _) | (_, Some(PrPill::Merged | PrPill::Closed)) => Next::Create,
        (Some(pr), _) if matches!(pr.state, PrState::Merged { .. } | PrState::Closed) => {
            Next::Create
        }
        (_, Some(PrPill::Draft)) => Next::MarkReady,
        _ if conflicting => Next::Resolve,
        (_, Some(PrPill::Failing)) => Next::Fix,
        (_, Some(PrPill::Checking)) => Next::Wait,
        _ => Next::Merge,
    }
}

/// The tab's rows, for `checks` and `review`, with the folds `open` opened.
pub(crate) fn rows(checks: &ChecksView, review: &ReviewView, open: Opened) -> Vec<ChecksRow> {
    let mut rows = vec![ChecksRow::Pull];
    if checks.github && editable(checks) {
        rows.push(ChecksRow::Editor);
    }
    if checks.pr.is_some() {
        rows.push(ChecksRow::Heading(Section::Checks));
        let listed = checks.pr.as_ref().map_or(&[][..], |pr| &pr.checks[..]);
        if listed.is_empty() {
            rows.push(ChecksRow::Empty(Section::Checks));
        }
        let (quiet, loud): (Vec<usize>, Vec<usize>) =
            ordered(listed).into_iter().partition(|&index| {
                listed.get(index).is_some_and(|check| {
                    matches!(check.state, CheckState::Pass | CheckState::Skipped)
                })
            });
        rows.extend(loud.into_iter().map(ChecksRow::Check));
        folded(
            &mut rows,
            Fold::Passed(quiet.len()),
            open.passed,
            quiet,
            ChecksRow::Check,
        );
    }
    // One top group says what is in the way: the checks, failing first,
    // and the conflicts. The unresolved review comments come next, then
    // the user's own todos, and the branch and its preview last, folded
    // into details.
    let conflicts = checks.conflicts.in_progress.len() + checks.conflicts.against_base.len();
    if conflicts > 0 {
        rows.push(ChecksRow::Heading(Section::Conflicts));
        rows.extend((0..conflicts).map(ChecksRow::Conflict));
    }
    let preview = checks.deployment.is_some();
    let details = |rows: &mut Vec<ChecksRow>| {
        rows.push(ChecksRow::Branch);
        if preview {
            rows.push(ChecksRow::Preview);
        }
    };
    // Without a pull request the branch is what to act on: it leads, open.
    if checks.pr.is_none() {
        rows.push(ChecksRow::Heading(Section::Branch));
        details(&mut rows);
    }
    comments(review, open, &mut rows);
    rows.push(ChecksRow::Heading(Section::Todos));
    rows.extend((0..review.todos.len()).map(ChecksRow::Todo));
    rows.push(ChecksRow::NewTodo);
    if checks.pr.is_some() {
        rows.push(ChecksRow::Fold(Fold::Details { preview }));
        if open.details {
            details(&mut rows);
        }
    }
    rows
}

/// The one thread opened to its whole body and its actions; every other
/// shows as a compact row. Opening one closes the last.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Expanded<T>(Option<T>);

impl<T> Default for Expanded<T> {
    fn default() -> Self {
        Self(None)
    }
}

impl<T: PartialEq> Expanded<T> {
    /// Opens `thread`, or closes it when it is the open one.
    pub(crate) fn toggle(&mut self, thread: T) {
        self.0 = if self.0.as_ref() == Some(&thread) {
            None
        } else {
            Some(thread)
        };
    }

    /// Whether `thread` is the open one.
    pub(crate) fn is(&self, thread: &T) -> bool {
        self.0.as_ref() == Some(thread)
    }
}

/// A compact thread row's excerpt: the comment's words run together on
/// one line, its line breaks and runs of spaces closed up; the row wraps
/// it to three lines and cuts the rest with an ellipsis.
pub(crate) fn excerpt(body: &str) -> String {
    body.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Whether the title and description can be written: no pull request
/// yet, or an open one to update.
fn editable(checks: &ChecksView) -> bool {
    checks
        .pr
        .as_ref()
        .is_none_or(|pr| matches!(pr.state, PrState::Draft | PrState::Open))
}

/// The comments: unresolved Ensemblr's, unresolved GitHub's, then the
/// resolved of each, struck through.
fn comments(review: &ReviewView, open: Opened, rows: &mut Vec<ChecksRow>) {
    rows.push(ChecksRow::Heading(Section::Comments));
    let local = |resolved: bool| {
        review
            .comments
            .iter()
            .enumerate()
            .filter(move |(_, view)| view.comment.resolved.is_some() == resolved)
            .map(|(index, _)| ChecksRow::Comment(index))
    };
    let github = |resolved: bool| {
        review
            .github
            .threads
            .iter()
            .enumerate()
            .filter(move |(_, thread)| thread.resolved == resolved)
            .map(|(index, _)| ChecksRow::Github(index))
    };
    let before = rows.len();
    rows.extend(local(false));
    rows.extend(github(false));
    let resolved: Vec<ChecksRow> = local(true).chain(github(true)).collect();
    let count = resolved.len();
    folded(
        rows,
        Fold::Resolved(count),
        open.resolved,
        resolved,
        |row| row,
    );
    if rows.len() == before {
        rows.push(ChecksRow::Empty(Section::Comments));
    }
}

/// `items` under a count row for `fold`, shown only while `open`; nothing
/// when there are none.
fn folded<T>(
    rows: &mut Vec<ChecksRow>,
    fold: Fold,
    open: bool,
    items: Vec<T>,
    row: impl Fn(T) -> ChecksRow,
) {
    if items.is_empty() {
        return;
    }
    rows.push(ChecksRow::Fold(fold));
    if open {
        rows.extend(items.into_iter().map(row));
    }
}

/// How many threads are unresolved: Add all to chat takes ten of them.
pub(crate) fn unresolved(review: &ReviewView) -> usize {
    review
        .comments
        .iter()
        .filter(|view| view.comment.resolved.is_none())
        .count()
        + review
            .github
            .threads
            .iter()
            .filter(|thread| !thread.resolved)
            .count()
}

#[cfg(any(test, feature = "ui-snapshots"))]
#[cfg_attr(
    any(test, feature = "ui-snapshots"),
    expect(clippy::unwrap_used, reason = "literal snapshot fixtures are valid")
)]
pub(crate) mod testing {
    use ensemblr_client::ChecksView;
    use ensemblr_core::BranchName;
    use ensemblr_core::review::CommitId;
    use ensemblr_core::review::pr::{
        Check, CheckState, MergeStateStatus, Mergeable, PrPill, PrRef, PrSnapshot, PrState,
    };

    /// A check called `name` in `state`.
    pub(crate) fn check(name: &str, state: CheckState) -> Check {
        Check {
            name: name.to_owned(),
            state,
            required: None,
            link: Some(format!(
                "https://github.com/ensemblr/ensemblr/actions/runs/1849{}",
                name.len()
            )),
            workflow: Some("CI".to_owned()),
        }
    }

    /// A pull request in `state` with `checks`, its pill `pill`.
    pub(crate) fn view(state: PrState, pill: PrPill, checks: Vec<Check>) -> ChecksView {
        ChecksView {
            github: true,
            pr: Some(PrSnapshot {
                pr: PrRef {
                    number: 482,
                    url: "https://github.com/ensemblr/ensemblr/pull/482".to_owned(),
                    head: BranchName::new("phil/review-diff").unwrap(),
                    base: BranchName::new("main").unwrap(),
                },
                state,
                title: "Diff view: split, wrap and inline comments".to_owned(),
                body: "Adds the code surface.".to_owned(),
                head: CommitId::from_bytes([7; 20]),
                mergeable: Mergeable::Mergeable,
                merge_state: MergeStateStatus::Clean,
                review_decision: None,
                checks,
                comments: 3,
                updated_at: 1_792_000_000_000,
            }),
            pill: Some(pill),
            checking: pill == PrPill::Checking,
            ..ChecksView::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use ensemblr_client::{ChecksView, ReviewView};
    use ensemblr_core::RepoPath;
    use ensemblr_core::review::pr::{CheckState, PrPill, PrState};

    use super::testing::{check, view};
    use super::{
        ChecksRow, Expanded, Fold, Next, Opened, Section, excerpt, next, ordered, rows, tally,
    };

    #[test]
    fn failing_checks_lead_and_are_tallied() {
        let checks = vec![
            check("lint", CheckState::Pass),
            check("test (linux)", CheckState::Fail),
            check("build", CheckState::Pending),
            check("docs", CheckState::Skipped),
            check("bench", CheckState::Cancelled),
        ];
        assert_eq!(ordered(&checks), [4, 1, 2, 0, 3]);
        let tally = tally(&checks);
        assert_eq!(
            (tally.failing, tally.running, tally.passed, tally.skipped),
            (2, 1, 1, 1)
        );
    }

    #[test]
    fn the_next_action_follows_the_pill() {
        let at = |state, pill| next(&view(state, pill, Vec::new()));
        assert_eq!(at(PrState::Open, PrPill::Ready), Next::Merge);
        assert_eq!(at(PrState::Draft, PrPill::Draft), Next::MarkReady);
        assert_eq!(at(PrState::Open, PrPill::Failing), Next::Fix);
        assert_eq!(at(PrState::Open, PrPill::Checking), Next::Wait);
        assert_eq!(at(PrState::Merged { at: 1 }, PrPill::Merged), Next::Create);
        assert_eq!(next(&ChecksView::default()), Next::NotGithub);
        let none = ChecksView {
            github: true,
            ..ChecksView::default()
        };
        assert_eq!(next(&none), Next::Create);
        let mut conflicting = view(PrState::Open, PrPill::Ready, Vec::new());
        conflicting.conflicts.against_base = vec![RepoPath::parse("a.rs").unwrap()];
        assert_eq!(next(&conflicting), Next::Resolve);
    }

    #[test]
    fn sections_show_in_order_and_an_empty_one_says_so() {
        let checks = view(PrState::Open, PrPill::Ready, Vec::new());
        let rows = rows(&checks, &ReviewView::default(), Opened::default());
        assert_eq!(
            rows,
            [
                ChecksRow::Pull,
                ChecksRow::Editor,
                ChecksRow::Heading(Section::Checks),
                ChecksRow::Empty(Section::Checks),
                ChecksRow::Heading(Section::Comments),
                ChecksRow::Empty(Section::Comments),
                ChecksRow::Heading(Section::Todos),
                ChecksRow::NewTodo,
                ChecksRow::Fold(Fold::Details { preview: false }),
            ]
        );
    }

    #[test]
    fn the_branch_and_preview_fold_into_details_under_a_pull_request() {
        let mut checks = view(PrState::Open, PrPill::Ready, Vec::new());
        checks.deployment = Some("https://preview.example".to_owned());
        let closed = rows(&checks, &ReviewView::default(), Opened::default());
        assert_eq!(
            closed.last(),
            Some(&ChecksRow::Fold(Fold::Details { preview: true }))
        );
        assert!(!closed.contains(&ChecksRow::Branch) && !closed.contains(&ChecksRow::Preview));
        let open = Opened {
            details: true,
            ..Opened::default()
        };
        let opened = rows(&checks, &ReviewView::default(), open);
        assert!(opened.ends_with(&[
            ChecksRow::Fold(Fold::Details { preview: true }),
            ChecksRow::Branch,
            ChecksRow::Preview,
        ]));
    }

    #[test]
    fn without_a_pull_request_the_branch_leads_open() {
        let checks = ChecksView {
            github: true,
            ..ChecksView::default()
        };
        let rows = rows(&checks, &ReviewView::default(), Opened::default());
        assert_eq!(
            rows[..4],
            [
                ChecksRow::Pull,
                ChecksRow::Editor,
                ChecksRow::Heading(Section::Branch),
                ChecksRow::Branch,
            ]
        );
        assert!(
            !rows
                .iter()
                .any(|row| matches!(row, ChecksRow::Fold(Fold::Details { .. })))
        );
    }

    #[test]
    fn a_merged_pull_request_has_no_editor() {
        let checks = view(PrState::Merged { at: 1 }, PrPill::Merged, Vec::new());
        assert!(
            !rows(&checks, &ReviewView::default(), Opened::default()).contains(&ChecksRow::Editor)
        );
    }

    #[test]
    fn passed_checks_and_resolved_threads_fold_under_their_counts() {
        let checks = view(
            PrState::Open,
            PrPill::Open,
            vec![
                check("lint", CheckState::Pass),
                check("test", CheckState::Fail),
                check("docs", CheckState::Skipped),
            ],
        );
        let closed = rows(&checks, &ReviewView::default(), Opened::default());
        assert!(closed.contains(&ChecksRow::Check(1)));
        assert!(closed.contains(&ChecksRow::Fold(Fold::Passed(2))));
        assert!(!closed.contains(&ChecksRow::Check(0)));
        let open = Opened {
            passed: true,
            ..Opened::default()
        };
        let opened = rows(&checks, &ReviewView::default(), open);
        assert!(opened.contains(&ChecksRow::Check(0)) && opened.contains(&ChecksRow::Check(2)));
    }

    #[test]
    fn threads_show_compact_and_open_one_at_a_time() {
        let mut expanded = Expanded::default();
        assert!(!expanded.is(&1) && !expanded.is(&2));
        expanded.toggle(1);
        assert!(expanded.is(&1));
        expanded.toggle(2);
        assert!(expanded.is(&2) && !expanded.is(&1));
        expanded.toggle(2);
        assert_eq!(expanded, Expanded::default());
    }

    #[test]
    fn a_compact_thread_runs_its_lines_together() {
        assert_eq!(
            excerpt("\n  Use the shared Lru here.\n\nAnd   more."),
            "Use the shared Lru here. And more."
        );
        assert_eq!(excerpt(""), "");
    }
}
