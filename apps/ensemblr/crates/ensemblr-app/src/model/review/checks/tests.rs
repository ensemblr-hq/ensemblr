use ensemblr_client::{ChecksView, ReviewView};
use ensemblr_core::RepoPath;
use ensemblr_core::review::CommitId;
use ensemblr_core::review::pr::{CheckState, PrPill, PrState};

use ensemblr_core::forge::Forge;

use super::testing::{check, gitlab_view, job, view};
use super::{
    ApprovalStanding, BandTone, BandWords, ChecksRow, Expanded, Extra, Fold, Next, Opened, Primary,
    Section, approval_standing, awaiting, band_shows, band_tone, band_words, excerpt, extras,
    forge_of, new_work, next, on_forge, ordered, primary, rows, tally,
};
use crate::command::review::ReviewCommand;
use crate::model::work_state::Busy;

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
    assert_eq!(at(PrState::Merged { at: 1 }, PrPill::Merged), Next::Archive);
    assert_eq!(at(PrState::Closed, PrPill::Closed), Next::Closed);
    assert_eq!(next(&ChecksView::default()), Next::NotGithub);
    let none = ChecksView {
        github: true,
        ..ChecksView::default()
    };
    assert_eq!(next(&none), Next::Create);
    let mut conflicting = view(PrState::Open, PrPill::Ready, Vec::new());
    conflicting.conflicts.against_base = vec![RepoPath::parse("a.rs").unwrap()];
    assert_eq!(next(&conflicting), Next::Resolve);
    assert_eq!(at(PrState::Open, PrPill::Conflicting), Next::Resolve);
}

#[test]
fn work_the_pull_request_lacks_comes_first_and_asks_to_commit_or_push_it() {
    let mut uncommitted = view(PrState::Open, PrPill::Ready, Vec::new());
    uncommitted.git.uncommitted = 2;
    let mut unpushed = view(PrState::Open, PrPill::Conflicting, Vec::new());
    unpushed.git.unpushed = 1;
    let mut draft = view(PrState::Draft, PrPill::Draft, Vec::new());
    draft.git.unpushed = 1;
    let mut both = view(PrState::Open, PrPill::Ready, Vec::new());
    both.git.uncommitted = 1;
    both.git.unpushed = 3;
    let expected = [
        (&uncommitted, Next::CommitPush),
        (&unpushed, Next::Push),
        (&draft, Next::Push),
        (&both, Next::CommitPush),
    ];
    for (checks, action) in expected {
        assert_eq!(next(checks), action, "{:?}", checks.git);
        assert_eq!(band_tone(checks), BandTone::Pending, "{:?}", checks.git);
        // Update PR, which also commits and pushes, moves to the menu.
        assert!(extras(checks).contains(&Extra::Update), "{:?}", checks.git);
    }
    assert!(extras(&uncommitted).contains(&Extra::Run(ReviewCommand::MergePr)));
    // Without a pull request, Create PR stays the action.
    uncommitted.pr = None;
    assert_eq!(next(&uncommitted), Next::Create);
}

#[test]
fn the_bands_words_say_what_its_tone_shows() {
    let mut checks = view(PrState::Open, PrPill::Ready, Vec::new());
    assert_eq!(band_words(&checks), Some(BandWords::Pill(PrPill::Ready)));
    checks.conflicts.in_progress = vec![RepoPath::parse("a.rs").unwrap()];
    assert_eq!(band_words(&checks), Some(BandWords::Conflicts));
    checks.git.unpushed = 1;
    assert_eq!(band_words(&checks), Some(BandWords::Unpushed));
    checks.git.uncommitted = 1;
    assert_eq!(band_words(&checks), Some(BandWords::Uncommitted));
    checks.pr = None;
    assert_eq!(band_words(&checks), Some(BandWords::Uncommitted));
    let mut merged = view(PrState::Merged { at: 1 }, PrPill::Merged, Vec::new());
    merged.git.uncommitted = 1;
    assert_eq!(band_words(&merged), Some(BandWords::Pill(PrPill::Merged)));
    let github = view(PrState::Open, PrPill::Conflicting, Vec::new());
    assert_eq!(band_words(&github), Some(BandWords::Conflicts));
    let level = ChecksView {
        github: true,
        ..ChecksView::default()
    };
    assert_eq!(band_words(&level), None);
}

#[test]
fn the_band_is_amber_while_checks_run_or_work_waits_and_red_when_blocked() {
    let at = |state, pill| band_tone(&view(state, pill, Vec::new()));
    assert_eq!(at(PrState::Open, PrPill::Checking), BandTone::Pending);
    assert_eq!(at(PrState::Open, PrPill::Failing), BandTone::Blocked);
    assert_eq!(at(PrState::Open, PrPill::Ready), BandTone::Ready);
    assert_eq!(at(PrState::Open, PrPill::Open), BandTone::Neutral);
    assert_eq!(at(PrState::Draft, PrPill::Draft), BandTone::Neutral);
    assert_eq!(
        at(PrState::Merged { at: 1 }, PrPill::Merged),
        BandTone::Merged
    );
    let mut unpushed = view(PrState::Open, PrPill::Ready, Vec::new());
    unpushed.git.unpushed = 1;
    assert_eq!(band_tone(&unpushed), BandTone::Pending);
    let mut conflicting = view(PrState::Open, PrPill::Ready, Vec::new());
    conflicting.conflicts.against_base = vec![RepoPath::parse("a.rs").unwrap()];
    assert_eq!(band_tone(&conflicting), BandTone::Blocked);
    conflicting.pr = None;
    assert_eq!(band_tone(&conflicting), BandTone::Blocked);
    assert_eq!(
        at(PrState::Open, PrPill::Conflicting),
        BandTone::Blocked,
        "GitHub's own verdict"
    );
}

#[test]
fn the_band_hides_without_a_pr_or_work_to_make_one_from() {
    let level = ChecksView {
        github: true,
        ..ChecksView::default()
    };
    assert!(!band_shows(&level));
    let mut dirty = level.clone();
    dirty.git.uncommitted = 1;
    assert!(band_shows(&dirty));
    let mut ahead = level.clone();
    ahead.git.ahead = 2;
    assert!(band_shows(&ahead));
    let merged = view(PrState::Merged { at: 1 }, PrPill::Merged, Vec::new());
    assert!(band_shows(&merged));
    assert!(!band_shows(&ChecksView::default()));
}

#[test]
fn the_menu_holds_what_the_bands_button_does_not() {
    let ready = view(PrState::Open, PrPill::Ready, Vec::new());
    assert_eq!(
        extras(&ready),
        [Extra::Update, Extra::Run(ReviewCommand::ReviewChanges)]
    );
    let draft = view(PrState::Draft, PrPill::Draft, Vec::new());
    assert!(extras(&draft).contains(&Extra::Run(ReviewCommand::MergePr)));
    let none = ChecksView {
        github: true,
        ..ChecksView::default()
    };
    assert_eq!(
        extras(&none),
        [
            Extra::Run(ReviewCommand::CreateDraftPr),
            Extra::Run(ReviewCommand::CreatePrManually),
        ]
    );
    assert_eq!(extras(&ChecksView::default()), Vec::<Extra>::new());
}

/// A merged pull request whose head the worktree still sits on, with
/// nothing uncommitted: nothing a fresh pull request could hold.
fn merged_and_clean() -> ChecksView {
    let mut merged = view(PrState::Merged { at: 1 }, PrPill::Merged, Vec::new());
    merged.git.head = merged.pr.as_ref().map(|pr| pr.head);
    merged
}

#[test]
fn a_merged_pr_with_nothing_new_offers_no_fresh_pr() {
    let merged = merged_and_clean();
    assert_eq!(next(&merged), Next::Archive);
    assert!(!new_work(&merged));
    assert_eq!(extras(&merged), Vec::<Extra>::new());
}

#[test]
fn a_closed_pr_archives_and_keeps_a_fresh_pr_in_the_menu() {
    let closed = view(PrState::Closed, PrPill::Closed, Vec::new());
    assert_eq!(next(&closed), Next::Closed);
    assert_eq!(
        extras(&closed),
        [
            Extra::Create,
            Extra::Run(ReviewCommand::CreateDraftPr),
            Extra::Run(ReviewCommand::CreatePrManually),
        ]
    );
    // Not Continue: the daemon refuses it unless merged (ADR 0156).
    assert_eq!(
        primary(Next::Closed, false, None),
        Some(Primary::Act(Next::Closed))
    );
}

#[test]
fn a_merged_pr_offers_a_fresh_pr_for_new_work() {
    let fresh = [
        Extra::Create,
        Extra::Run(ReviewCommand::CreateDraftPr),
        Extra::Run(ReviewCommand::CreatePrManually),
    ];
    let mut uncommitted = merged_and_clean();
    uncommitted.git.uncommitted = 2;
    let mut committed = merged_and_clean();
    committed.git.head = Some(CommitId::from_bytes([9; 20]));
    // A HEAD that couldn't be read may hold work: the rows stay.
    let mut unread = merged_and_clean();
    unread.git.head = None;
    for merged in [uncommitted, committed, unread] {
        assert!(new_work(&merged), "{:?}", merged.git);
        assert_eq!(extras(&merged), fresh, "{:?}", merged.git);
    }
}

#[test]
fn while_agents_work_a_spinner_holds_the_action_and_pr_changes_wait() {
    assert_eq!(
        primary(Next::Merge, false, None),
        Some(Primary::Act(Next::Merge))
    );
    assert_eq!(
        primary(Next::Merge, true, None),
        Some(Primary::AgentsWorking)
    );
    assert_eq!(
        primary(Next::Archive, true, None),
        Some(Primary::AgentsWorking)
    );
    assert_eq!(primary(Next::NotGithub, true, None), None);
    for extra in [
        Extra::Update,
        Extra::Create,
        Extra::Run(ReviewCommand::MergePr),
        Extra::Run(ReviewCommand::CreateDraftPr),
    ] {
        assert!(extra.waits(true), "{extra:?}");
        assert!(!extra.waits(false), "{extra:?}");
    }
    assert!(!Extra::Run(ReviewCommand::ReviewChanges).waits(true));
}

#[test]
fn while_the_workspace_itself_is_busy_its_spinner_holds_the_action() {
    assert_eq!(
        primary(Next::Archive, false, Some(Busy::Continuing)),
        Some(Primary::Busy(Busy::Continuing))
    );
    // What the user asked for wins over the agents' turn.
    assert_eq!(
        primary(Next::Merge, true, Some(Busy::Archiving)),
        Some(Primary::Busy(Busy::Archiving))
    );
    assert_eq!(primary(Next::NotGithub, false, Some(Busy::Deleting)), None);
}

#[test]
fn sections_show_in_order_and_an_empty_one_says_so() {
    let mut checks = view(PrState::Open, PrPill::Ready, Vec::new());
    checks.deployment = Some("https://preview.example".to_owned());
    checks.conflicts.against_base = vec![RepoPath::parse("a.rs").unwrap()];
    let rows = rows(&checks, &ReviewView::default(), Opened::default());
    assert_eq!(
        rows,
        [
            ChecksRow::Pull,
            ChecksRow::Editor,
            ChecksRow::Heading(Section::Branch),
            ChecksRow::Branch,
            ChecksRow::Preview,
            ChecksRow::Heading(Section::Conflicts),
            ChecksRow::Conflict(0),
            ChecksRow::Heading(Section::Checks),
            ChecksRow::Empty(Section::Checks),
            ChecksRow::Heading(Section::Comments),
            ChecksRow::Empty(Section::Comments),
            ChecksRow::Heading(Section::Todos),
            ChecksRow::NewTodo,
        ]
    );
}

#[test]
fn without_a_pull_request_git_status_shows_and_no_checks() {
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
    assert!(!rows.contains(&ChecksRow::Heading(Section::Checks)));
}

#[test]
fn a_merged_pull_request_has_no_editor() {
    let checks = view(PrState::Merged { at: 1 }, PrPill::Merged, Vec::new());
    assert!(!rows(&checks, &ReviewView::default(), Opened::default()).contains(&ChecksRow::Editor));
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

#[test]
fn warning_and_manual_checks_are_tallied_apart_from_skipped() {
    let checks = vec![
        check("lint", CheckState::Skipped),
        check("flaky", CheckState::Warning),
        check("deploy", CheckState::Manual),
        check("test", CheckState::Fail),
    ];
    let tally = tally(&checks);
    assert_eq!((tally.skipped, tally.warning, tally.manual), (1, 1, 1));
    assert_eq!(ordered(&checks), [3, 1, 2, 0]);
}

#[test]
fn a_gitlab_pipeline_lists_its_loud_checks_under_their_stages() {
    let mut review = gitlab_view(
        PrState::Open,
        PrPill::Failing,
        vec![
            job("compile", CheckState::Pass, "build"),
            job("unit", CheckState::Fail, "test"),
            job("lint", CheckState::Warning, "build"),
            job("e2e", CheckState::Pending, "test"),
        ],
    );
    review.pill = Some(PrPill::Failing);
    let listed = rows(&review, &ReviewView::default(), Opened::default());
    let stages: Vec<&ChecksRow> = listed
        .iter()
        .filter(|row| matches!(row, ChecksRow::Stage(_) | ChecksRow::Staged(_)))
        .collect();
    assert_eq!(
        stages,
        [
            &ChecksRow::Stage("build".to_owned()),
            &ChecksRow::Staged(2),
            &ChecksRow::Stage("test".to_owned()),
            &ChecksRow::Staged(1),
            &ChecksRow::Staged(3),
        ]
    );
    assert!(listed.contains(&ChecksRow::Fold(Fold::Passed(1))));
}

#[test]
fn github_checks_stay_one_flat_list() {
    let review = view(
        PrState::Open,
        PrPill::Failing,
        vec![
            check("a", CheckState::Fail),
            check("b", CheckState::Pending),
        ],
    );
    let listed = rows(&review, &ReviewView::default(), Opened::default());
    assert!(
        listed
            .iter()
            .all(|row| !matches!(row, ChecksRow::Stage(_) | ChecksRow::Staged(_)))
    );
}

#[test]
fn a_gitlab_project_is_on_a_forge_even_without_the_github_flag() {
    let review = gitlab_view(PrState::Open, PrPill::Ready, Vec::new());
    assert!(!review.github);
    assert!(on_forge(&review));
    assert_eq!(forge_of(Some(&review)), Some(Forge::Gitlab));
    assert!(band_shows(&review));
    assert_ne!(next(&review), Next::NotGithub);
    assert_eq!(forge_of(None), None);
}

#[test]
fn unknown_approvals_are_unknown_not_zero() {
    use ensemblr_core::review::pr::Approvals;
    let standing = |approved, left| approval_standing(Approvals { approved, left });
    assert_eq!(standing(true, Some(0)), ApprovalStanding::Approved);
    assert_eq!(standing(false, Some(2)), ApprovalStanding::Missing(2));
    assert_eq!(standing(false, None), ApprovalStanding::Unknown);
}

#[test]
fn checks_wait_on_a_push_the_forge_hasnt_reported_yet() {
    let mut review = view(
        PrState::Open,
        PrPill::Checking,
        vec![check("a", CheckState::Pass)],
    );
    assert!(!awaiting(&review));
    review.pushed_head = Some(CommitId::from_bytes([9; 20]));
    assert!(awaiting(&review));
    let listed = rows(&review, &ReviewView::default(), Opened::default());
    assert!(listed.contains(&ChecksRow::Previous));
    review.pushed_head = review.pr.as_ref().map(|pr| pr.head);
    assert!(!awaiting(&review));
    let settled = rows(&review, &ReviewView::default(), Opened::default());
    assert!(!settled.contains(&ChecksRow::Previous));
}
