//! The Checks tab's words: the pull request and its pill, the sections,
//! the checks, the branch, a refresh that failed, and the actions.

use ensemblr_client::{RefreshProblem, ReviewView};
use ensemblr_core::forge::Forge;
use ensemblr_core::review::comment::CommentAuthor;
use ensemblr_core::review::pr::{CheckState, MergeDetail, PrPill};

use ensemblr_lang::Msg;

use crate::model::review::checks::{ApprovalStanding, BandWords, Section, Tally};
use crate::strings::forge::forge_arg;
use crate::strings::{msg, tr, tr_with};

/// A pull request's pill (DL §2.3).
pub(crate) fn pill(pill: PrPill) -> &'static str {
    match pill {
        PrPill::Draft => tr("review-checks-pill-draft"),
        PrPill::Open => tr("review-checks-pill-open"),
        PrPill::Checking => tr("review-checks-pill-checking"),
        PrPill::Failing => tr("review-checks-pill-failing"),
        PrPill::Conflicting => tr("review-checks-pill-conflicting"),
        PrPill::Ready => tr("review-checks-pill-ready"),
        PrPill::Merged => tr("review-checks-pill-merged"),
        PrPill::Closed => tr("review-checks-pill-closed"),
    }
}

/// The PR band's state words: the work the pull request doesn't have
/// yet, as Ensemblr 0.2's header said it, or the pill's.
pub(crate) fn band_words(words: BandWords) -> &'static str {
    match words {
        BandWords::Uncommitted => tr("review-checks-band-uncommitted"),
        BandWords::Unpushed => tr("review-checks-band-unpushed"),
        BandWords::Conflicts => tr("review-checks-band-conflicts"),
        BandWords::Pill(said) => pill(said),
    }
}

/// A section's heading.
pub(crate) fn section(section: Section) -> &'static str {
    match section {
        Section::Checks => tr("review-checks-section-checks"),
        Section::Comments => tr("review-checks-section-comments"),
        Section::Todos => tr("review-checks-section-todos"),
        Section::Branch => tr("review-checks-section-branch"),
        Section::Conflicts => tr("review-checks-section-conflicts"),
    }
}

/// What an empty section says: the Checks section names the forge that
/// reported nothing.
pub(crate) fn empty(section: Section, forge: Option<Forge>) -> String {
    match section {
        Section::Checks => tr_with("review-checks-empty-checks", &[forge_arg(forge)]),
        Section::Comments => tr("review-checks-empty-comments").to_owned(),
        Section::Todos => tr("review-checks-empty-todos").to_owned(),
        Section::Branch => String::new(),
        Section::Conflicts => tr("review-checks-empty-conflicts").to_owned(),
    }
}

/// How the checks stand, in one line: `2 failing · 1 running · 9 passed`.
pub(crate) fn tally(tally: Tally) -> String {
    let mut parts = Vec::new();
    if tally.failing > 0 {
        parts.push(tr_with(
            "review-checks-tally-failing",
            &[("count", tally.failing.into())],
        ));
    }
    if tally.running > 0 {
        parts.push(tr_with(
            "review-checks-tally-running",
            &[("count", tally.running.into())],
        ));
    }
    if tally.passed > 0 {
        parts.push(tr_with(
            "review-checks-tally-passed",
            &[("count", tally.passed.into())],
        ));
    }
    if tally.warning > 0 {
        parts.push(tr_with(
            "review-checks-tally-warning",
            &[("count", tally.warning.into())],
        ));
    }
    if tally.manual > 0 {
        parts.push(tr_with(
            "review-checks-tally-manual",
            &[("count", tally.manual.into())],
        ));
    }
    if tally.skipped > 0 {
        parts.push(tr_with(
            "review-checks-tally-skipped",
            &[("count", tally.skipped.into())],
        ));
    }
    parts.join(" \u{b7} ")
}

/// A check's state, for its tooltip and accessible name.
pub(crate) fn check(state: CheckState) -> &'static str {
    match state {
        CheckState::Pass => tr("review-checks-state-pass"),
        CheckState::Fail => tr("review-checks-state-fail"),
        CheckState::Pending => tr("review-checks-state-pending"),
        CheckState::Skipped => tr("review-checks-state-skipped"),
        CheckState::Warning => tr("review-checks-state-warning"),
        CheckState::Manual => tr("review-checks-state-manual"),
        CheckState::Cancelled => tr("review-checks-state-cancelled"),
    }
}

/// A check row's accessible name: its name and state.
pub(crate) fn check_label(name: &str, state: CheckState) -> String {
    tr_with(
        "review-checks-check-label",
        &[("name", name.into()), ("state", check(state).into())],
    )
}

/// The pull request's line under its title: `#482 · head → base`, or
/// `!482 · head → base` on GitLab.
pub(crate) fn branches(number: u64, head: &str, base: &str, forge: Option<Forge>) -> String {
    tr_with(
        "review-checks-branches",
        &[
            forge_arg(forge),
            ("number", number.into()),
            ("head", head.into()),
            ("base", base.into()),
        ],
    )
}

/// The repository is on no forge: the Checks tab's first line.
pub(crate) const NO_FORGE: Msg = msg("review-checks-no-forge");

/// The tab is on its way, asking `forge`.
pub(crate) fn loading(forge: Option<Forge>) -> String {
    tr_with("review-checks-loading", &[forge_arg(forge)])
}

/// The line under the Checks heading while the forge hasn't reported the
/// pushed head: the checks on show are the previous run's.
pub(crate) const PREVIOUS_RUN: Msg = msg("review-checks-previous-run");

/// A merge request's approvals, the unknown said as unknown.
pub(crate) fn approvals(standing: ApprovalStanding) -> String {
    match standing {
        ApprovalStanding::Approved => tr("review-checks-approvals-approved").to_owned(),
        ApprovalStanding::Missing(count) => tr_with(
            "review-checks-approvals-missing",
            &[("count", count.into())],
        ),
        ApprovalStanding::Unknown => tr("review-checks-approvals-unknown").to_owned(),
    }
}

/// What GitLab says of a merge request's merge (`detailed_merge_status`).
pub(crate) fn merge_detail(detail: &MergeDetail) -> String {
    match detail {
        MergeDetail::NeedsRebase => tr("review-checks-detail-needs-rebase").to_owned(),
        MergeDetail::Draft => tr("review-checks-detail-draft").to_owned(),
        MergeDetail::ChecksRunning => tr("review-checks-detail-checks-running").to_owned(),
        MergeDetail::ChecksMustPass => tr("review-checks-detail-checks-must-pass").to_owned(),
        MergeDetail::NotApproved => tr("review-checks-detail-not-approved").to_owned(),
        MergeDetail::ChangesRequested => tr("review-checks-detail-changes-requested").to_owned(),
        MergeDetail::DiscussionsUnresolved => {
            tr("review-checks-detail-discussions-unresolved").to_owned()
        }
        MergeDetail::Policy => tr("review-checks-detail-policy").to_owned(),
        MergeDetail::Conflict => tr("review-checks-detail-conflict").to_owned(),
        MergeDetail::Checking => tr("review-checks-detail-checking").to_owned(),
        MergeDetail::Mergeable => tr("review-checks-detail-mergeable").to_owned(),
        MergeDetail::Other(status) => tr_with(
            "review-checks-detail-other",
            &[("status", status.as_str().into())],
        ),
    }
}

/// The title field.
pub(crate) const TITLE_PLACEHOLDER: Msg = msg("review-checks-title-placeholder");
/// The description field.
pub(crate) const BODY_PLACEHOLDER: Msg = msg("review-checks-body-placeholder");

/// Why the forge couldn't be asked, and since when the last good answer is
/// all there is: the tab never shows stale green. The problem says which
/// forge's CLI failed.
pub(crate) fn refresh_failed(problem: &RefreshProblem, since: &str) -> String {
    let forge = match problem {
        RefreshProblem::GhUnavailable
        | RefreshProblem::GhNotAuthenticated
        | RefreshProblem::GhRateLimited { .. }
        | RefreshProblem::GhFailed => Forge::Github,
        RefreshProblem::GlabUnavailable
        | RefreshProblem::GlabNotAuthenticated { .. }
        | RefreshProblem::GlabRateLimited { .. }
        | RefreshProblem::GlabFailed => Forge::Gitlab,
    };
    let args = &[forge_arg(Some(forge)), ("since", since.into())];
    match problem {
        RefreshProblem::GhUnavailable | RefreshProblem::GlabUnavailable => {
            tr_with("review-checks-refresh-failed-unavailable", args)
        }
        RefreshProblem::GhNotAuthenticated | RefreshProblem::GlabNotAuthenticated { .. } => {
            tr_with("review-checks-refresh-failed-not-authenticated", args)
        }
        RefreshProblem::GhRateLimited { .. } | RefreshProblem::GlabRateLimited { .. } => {
            tr_with("review-checks-refresh-failed-rate-limited", args)
        }
        RefreshProblem::GhFailed | RefreshProblem::GlabFailed => {
            tr_with("review-checks-refresh-failed-failed", args)
        }
    }
}

/// The button that makes a pull request, or a merge request on GitLab.
pub(crate) fn create_pr(forge: Option<Forge>) -> String {
    tr_with("review-checks-create-pr", &[forge_arg(forge)])
}

/// The open pull request, with the editor's words.
pub(crate) fn update_pr(forge: Option<Forge>) -> String {
    tr_with("review-checks-update-pr", &[forge_arg(forge)])
}
/// Out of draft.
pub(crate) const MARK_READY: Msg = msg("review-checks-mark-ready");
/// The merge dialog.
pub(crate) const MERGE: Msg = msg("review-checks-merge");
/// The failing checks, to the agent: the band says they fail beside it.
pub(crate) const FIX: Msg = msg("review-checks-fix");
/// The conflicts, to the agent.
pub(crate) const RESOLVE: Msg = msg("review-checks-resolve");
/// Ask the forge now.
pub(crate) const REFRESH: Msg = msg("review-checks-refresh");
/// The island while the forge is being asked.
pub(crate) const UPDATING: Msg = msg("review-checks-updating");
/// The island on no forge, or on one that never answered, over the line or the
/// banner that says why.
pub(crate) const NOTHING_TO_CHECK: Msg = msg("review-checks-nothing");
/// When the forge last answered, `ago` as `strings::review::ago` says it.
pub(crate) fn updated(ago: &str) -> String {
    tr_with("review-checks-updated", &[("ago", ago.into())])
}
pub(crate) const EDIT_PR: Msg = msg("review-checks-edit-pr");
/// The pull request on its forge, as a tooltip and as a menu row.
pub(crate) fn open_on_forge(forge: Option<Forge>) -> String {
    tr_with("review-checks-open-on-forge", &[forge_arg(forge)])
}

/// The pull request's tooltip: its `state` in words, then the way to its
/// forge.
pub(crate) fn state_open_on_forge(state: &str, forge: Option<Forge>) -> String {
    tr_with(
        "review-checks-state-open-on-forge",
        &[forge_arg(forge), ("state", state.into())],
    )
}
/// The status band's menu of the actions its button doesn't show.
pub(crate) const MORE_ACTIONS: Msg = msg("review-checks-more-actions");
/// The band's button and its menu's row for Update pull request.
pub(crate) fn short_update_pr(forge: Option<Forge>) -> String {
    tr_with("review-checks-short-update-pr", &[forge_arg(forge)])
}
/// The spinner in the action's place while the Workspace's agents work.
pub(crate) const AGENTS_WORKING: Msg = msg("review-checks-agents-working");
/// A merged PR's first action (ADR 0156).
pub(crate) const CONTINUE: Msg = msg("review-checks-continue");
/// Continue, in its tooltip.
pub(crate) const CONTINUE_TIP: Msg = msg("review-checks-continue-tip");

/// The PR band's preview chip, in its tooltip: the provider by name where
/// its URL says which.
pub(crate) fn open_preview(provider: crate::model::review::deployment::Provider) -> &'static str {
    use crate::model::review::deployment::Provider;
    match provider {
        Provider::Vercel => tr("review-checks-open-vercel-preview"),
        Provider::Netlify => tr("review-checks-open-netlify-preview"),
        Provider::Other => OPEN_PREVIEW.get(),
    }
}

/// A row of the band's ⋮ menu, in the menus' Title Case, short.
pub(crate) fn menu_row(extra: crate::model::review::checks::Extra, forge: Option<Forge>) -> String {
    use crate::command::CommandId;
    use crate::command::review::ReviewCommand;
    use crate::model::review::checks::Extra;
    match extra {
        Extra::Update => short_update_pr(forge),
        Extra::Create => tr_with("review-checks-menu-create-pr", &[forge_arg(forge)]),
        Extra::Run(ReviewCommand::CreateDraftPr) => {
            tr_with("review-checks-menu-create-draft-pr", &[forge_arg(forge)])
        }
        Extra::Run(ReviewCommand::CreatePrManually) => {
            tr_with("review-checks-menu-create-pr-on-forge", &[forge_arg(forge)])
        }
        Extra::Run(command) => {
            crate::strings::commands::label(CommandId::Review(command)).to_owned()
        }
    }
}
/// The comments, to the chat.
pub(crate) const ADD_ALL: Msg = msg("review-checks-add-all");
pub(crate) const PUSH: Msg = msg("review-checks-push");
pub(crate) const COMMIT_PUSH: Msg = msg("review-checks-commit-push");
/// The deployment preview.
pub(crate) const PREVIEW: Msg = msg("review-checks-preview");
/// The preview's link.
pub(crate) const OPEN_PREVIEW: Msg = msg("review-checks-open-preview");

/// The new todo's field.
pub(crate) const TODO_PLACEHOLDER: Msg = msg("review-checks-todo-placeholder");
/// A todo's toggle, while it isn't done.
pub(crate) const TODO_DONE: Msg = msg("review-checks-todo-done");
/// A todo's toggle, once it is done.
pub(crate) const TODO_UNDONE: Msg = msg("review-checks-todo-undone");
/// A todo's remove button.
pub(crate) const REMOVE_TODO: Msg = msg("review-checks-remove-todo");

/// The branch's facts.
pub(crate) fn uncommitted(files: u32) -> String {
    match files {
        0 => tr("review-checks-uncommitted-none").to_owned(),
        files => tr_with("review-checks-uncommitted", &[("count", files.into())]),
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
    /// The user's todos not done yet.
    pub(crate) open_todos: usize,
    /// Threads not resolved.
    pub(crate) unresolved: usize,
}

/// The merge decision in one place, under the pull request's title: what
/// blocks it or what it merges, then what it leaves open. Local work the
/// merge won't carry is Git status's.
pub(crate) fn merge_summary(facts: &MergeFacts<'_>) -> (String, Option<String>) {
    let failing = facts.checks.failing as usize;
    let running = facts.checks.running as usize;
    let verdict = if facts.conflicts > 0 {
        tr_with(
            "review-checks-merge-blocked-conflicts",
            &[("count", facts.conflicts.into())],
        )
    } else if failing > 0 {
        tr_with(
            "review-checks-merge-blocked-failing",
            &[("count", failing.into())],
        )
    } else if running > 0 {
        tr_with("review-checks-merge-waiting", &[("count", running.into())])
    } else {
        tr_with(
            "review-checks-merge-merges",
            &[("count", facts.ahead.into()), ("base", facts.base.into())],
        )
    };
    let left = [
        (facts.open_todos > 0).then(|| {
            tr_with(
                "review-checks-merge-open-todos",
                &[("count", facts.open_todos.into())],
            )
        }),
        (facts.unresolved > 0).then(|| {
            tr_with(
                "review-checks-merge-unresolved-comments",
                &[("count", facts.unresolved.into())],
            )
        }),
    ];
    let left: Vec<String> = left.into_iter().flatten().collect();
    let details = (!left.is_empty()).then(|| left.join(" \u{b7} "));
    (verdict, details)
}

/// Commits the upstream doesn't have.
pub(crate) fn unpushed(commits: u32, upstream: Option<&str>) -> String {
    match (upstream, commits) {
        (None, _) => tr("review-checks-unpushed-never").to_owned(),
        (Some(upstream), 0) => tr_with(
            "review-checks-unpushed-up-to-date",
            &[("upstream", upstream.into())],
        ),
        (Some(upstream), commits) => tr_with(
            "review-checks-unpushed",
            &[("count", commits.into()), ("upstream", upstream.into())],
        ),
    }
}

/// The branch against its base.
pub(crate) fn against(base: &str, ahead: u32, behind: u32) -> String {
    tr_with(
        "review-checks-against",
        &[
            ("ahead", ahead.into()),
            ("behind", behind.into()),
            ("base", base.into()),
        ],
    )
}

/// A conflict's kind, after its file.
pub(crate) fn conflict(in_progress: bool) -> &'static str {
    if in_progress {
        tr("review-checks-conflict-unmerged")
    } else {
        tr("review-checks-conflict-with-base")
    }
}

/// Who wrote a comment: You, the agent's Session, or @login.
pub(crate) fn author(author: &CommentAuthor, session: Option<&str>) -> String {
    match author {
        CommentAuthor::User => tr("review-checks-author-you").to_owned(),
        CommentAuthor::Agent { .. } => session
            .unwrap_or_else(|| tr("review-checks-author-agent"))
            .to_owned(),
        CommentAuthor::Github { login, .. } => format!("@{login}"),
    }
}

/// A comment's place, under its author: `src/main.rs:42`, or the file.
pub(crate) fn place(path: &str, line: Option<u32>) -> String {
    line.map_or_else(|| path.to_owned(), |line| format!("{path}:{}", line + 1))
}

/// An outdated comment's pill.
pub(crate) const OUTDATED: Msg = msg("review-checks-outdated");
/// A resolved thread's pill.
pub(crate) const RESOLVED: Msg = msg("review-checks-resolved");

/// How many threads are unresolved, for the Comments heading.
pub(crate) fn unresolved(review: &ReviewView) -> String {
    let count = crate::model::review::checks::unresolved(review);
    if count == 0 {
        String::new()
    } else {
        tr_with("review-checks-unresolved", &[("count", count.into())])
    }
}

/// A fold's count row.
pub(crate) fn fold(fold: crate::model::review::checks::Fold) -> String {
    use crate::model::review::checks::Fold;
    match fold {
        Fold::Passed(count) => tr_with("review-checks-fold-passed", &[("count", count.into())]),
        Fold::Resolved(count) => tr_with("review-checks-fold-resolved", &[("count", count.into())]),
    }
}

#[cfg(test)]
mod tests {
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
            open_todos: 2,
            unresolved: 4,
            ..super::MergeFacts::default()
        };
        assert_eq!(
            super::merge_summary(&facts),
            (
                "Merges 6 commits into main".to_owned(),
                Some("2 open todos \u{b7} 4 unresolved comments".to_owned())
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

    use super::{approvals, branches, refresh_failed, tally, unpushed};
    use crate::model::review::checks::ApprovalStanding;
    use ensemblr_client::RefreshProblem;
    use ensemblr_core::forge::Forge;

    #[test]
    fn warning_and_manual_checks_have_their_own_tally_parts() {
        let some = Tally {
            warning: 2,
            manual: 1,
            skipped: 3,
            ..Tally::default()
        };
        assert_eq!(
            tally(some),
            "2 allowed to fail \u{b7} 1 manual \u{b7} 3 skipped"
        );
    }

    #[test]
    fn unknown_approvals_say_unknown() {
        assert_eq!(approvals(ApprovalStanding::Unknown), "Approvals: unknown");
        assert_eq!(
            approvals(ApprovalStanding::Missing(2)),
            "2 approvals missing"
        );
        assert_eq!(approvals(ApprovalStanding::Missing(0)), "Not approved yet");
        assert_eq!(approvals(ApprovalStanding::Approved), "Approved");
    }

    #[test]
    fn the_forge_picks_the_noun_and_the_number_mark() {
        assert_eq!(
            branches(482, "feat", "main", Some(Forge::Gitlab)),
            "!482 \u{b7} feat \u{2192} main"
        );
        assert_eq!(
            branches(482, "feat", "main", Some(Forge::Github)),
            "#482 \u{b7} feat \u{2192} main"
        );
        assert_eq!(super::create_pr(Some(Forge::Gitlab)), "Create MR");
        assert_eq!(super::create_pr(None), "Create PR");
        assert_eq!(super::open_on_forge(Some(Forge::Gitlab)), "Open on GitLab");
        assert_eq!(super::open_on_forge(None), "Open on the forge");
    }

    #[test]
    fn a_glab_refresh_failure_names_gitlab_and_glab() {
        assert!(
            refresh_failed(
                &RefreshProblem::GlabNotAuthenticated {
                    host: String::new()
                },
                "4 min ago"
            )
            .starts_with("Can't ask GitLab: glab isn't signed in")
        );
        assert!(
            refresh_failed(&RefreshProblem::GhNotAuthenticated, "4 min ago")
                .starts_with("Can't ask GitHub: gh isn't signed in")
        );
    }

    #[test]
    fn a_tally_names_only_what_there_is() {
        let some = Tally {
            failing: 2,
            running: 0,
            passed: 9,
            skipped: 0,
            warning: 0,
            manual: 0,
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
