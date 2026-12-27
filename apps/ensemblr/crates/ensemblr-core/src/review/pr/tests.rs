use super::{
    Approvals, CHECKS_EXPECTED_MS, Carried, Check, CheckState, FAST, ForgeComment, ForgeThread,
    MergeDetail, MergeStateStatus, Mergeable, PrPill, PrRef, PrSnapshot, PrState, SLOW, TierFacts,
    awaiting_push, carry_mergeable, checking, close_out_due, github_thread_document, pill, tier,
    unsettled,
};
use crate::review::CommitId;
use crate::review::anchor::Side;
use crate::{BranchName, RepoPath};

const NOW: i64 = 1_000_000_000;

fn check(state: CheckState) -> Check {
    Check {
        name: format!("{state:?}"),
        state,
        required: None,
        link: None,
        workflow: None,
    }
}

fn snapshot(state: PrState, checks: Vec<Check>) -> PrSnapshot {
    PrSnapshot {
        pr: PrRef {
            number: 7,
            url: "https://github.com/o/r/pull/7".to_owned(),
            head: BranchName::new("me/x").unwrap(),
            base: BranchName::new("main").unwrap(),
        },
        state,
        title: "Add x".to_owned(),
        body: String::new(),
        head: CommitId::from_bytes([1; 20]),
        base_commit: None,
        mergeable: Mergeable::Mergeable,
        merge_state: MergeStateStatus::Clean,
        review_decision: None,
        checks,
        comments: 0,
        updated_at: 0,
        merge_detail: None,
        approvals: None,
    }
}

#[test]
fn checks_run_while_one_is_pending_the_state_is_unstable_or_checks_are_expected() {
    let pending = snapshot(
        PrState::Open,
        vec![check(CheckState::Pass), check(CheckState::Pending)],
    );
    assert!(checking(&pending, None, false, NOW));

    let mut unstable = snapshot(PrState::Open, vec![check(CheckState::Pass)]);
    unstable.merge_state = MergeStateStatus::Unstable;
    assert!(checking(&unstable, None, false, NOW));

    let empty = snapshot(PrState::Open, Vec::new());
    assert!(checking(&empty, Some(NOW - CHECKS_EXPECTED_MS), false, NOW));
    assert!(!checking(
        &empty,
        Some(NOW - CHECKS_EXPECTED_MS - 1),
        false,
        NOW
    ));
    // A repository that never reported a check is never held back.
    assert!(!checking(&empty, None, false, NOW));

    assert!(!checking(
        &snapshot(PrState::Open, vec![check(CheckState::Pass)]),
        None,
        false,
        NOW
    ));
    let merged = snapshot(PrState::Merged { at: 1 }, vec![check(CheckState::Pending)]);
    assert!(!checking(&merged, None, false, NOW));
}

#[test]
fn an_unknown_mergeability_carries_the_last_verdict_for_the_same_head_for_ten_minutes() {
    let mut next = snapshot(PrState::Open, Vec::new());
    next.mergeable = Mergeable::Unknown;
    let carried = Carried {
        head: next.head,
        mergeable: Mergeable::Conflicting,
        at: NOW - super::CARRY_MERGEABLE_MS,
    };

    assert_eq!(
        carry_mergeable(Some(&carried), &next, NOW),
        Mergeable::Conflicting
    );
    assert_eq!(
        carry_mergeable(Some(&carried), &next, NOW + 1),
        Mergeable::Unknown
    );
    let other_head = Carried {
        head: CommitId::from_bytes([2; 20]),
        ..carried
    };
    assert_eq!(
        carry_mergeable(Some(&other_head), &next, NOW),
        Mergeable::Unknown
    );
    assert_eq!(carry_mergeable(None, &next, NOW), Mergeable::Unknown);

    next.mergeable = Mergeable::Mergeable;
    assert_eq!(
        carry_mergeable(Some(&carried), &next, NOW),
        Mergeable::Mergeable
    );
}

#[test]
fn the_pill_follows_the_state_then_failures_then_checks_then_readiness() {
    assert_eq!(pill(None, false, false), None);
    let cases = [
        (
            PrState::Merged { at: 1 },
            vec![check(CheckState::Fail)],
            true,
            PrPill::Merged,
        ),
        (PrState::Closed, Vec::new(), false, PrPill::Closed),
        (
            PrState::Draft,
            vec![check(CheckState::Fail)],
            false,
            PrPill::Draft,
        ),
        (
            PrState::Open,
            vec![check(CheckState::Fail), check(CheckState::Pending)],
            true,
            PrPill::Failing,
        ),
        (
            PrState::Open,
            vec![check(CheckState::Cancelled)],
            false,
            PrPill::Failing,
        ),
        (
            PrState::Open,
            vec![check(CheckState::Pending)],
            true,
            PrPill::Checking,
        ),
        (
            PrState::Open,
            vec![check(CheckState::Pass)],
            false,
            PrPill::Ready,
        ),
    ];
    for (state, checks, running, expected) in cases {
        let snapshot = snapshot(state, checks);
        assert_eq!(
            pill(Some(&snapshot), running, false),
            Some(expected),
            "{snapshot:?}"
        );
    }

    let mut blocked = snapshot(PrState::Open, vec![check(CheckState::Pass)]);
    blocked.merge_state = MergeStateStatus::Blocked;
    assert_eq!(pill(Some(&blocked), false, false), Some(PrPill::Open));
    let mut unknown = snapshot(PrState::Open, Vec::new());
    unknown.mergeable = Mergeable::Unknown;
    assert_eq!(pill(Some(&unknown), false, false), Some(PrPill::Open));
}

#[test]
fn a_conflict_github_reports_comes_before_failing_checks_but_not_before_a_draft() {
    let mut conflicting = snapshot(PrState::Open, vec![check(CheckState::Fail)]);
    conflicting.mergeable = Mergeable::Conflicting;
    assert_eq!(
        pill(Some(&conflicting), true, false),
        Some(PrPill::Conflicting)
    );
    let mut dirty = snapshot(PrState::Open, vec![check(CheckState::Pass)]);
    dirty.merge_state = MergeStateStatus::Dirty;
    assert_eq!(pill(Some(&dirty), false, false), Some(PrPill::Conflicting));
    conflicting.state = PrState::Draft;
    assert_eq!(pill(Some(&conflicting), false, false), Some(PrPill::Draft));
}

#[test]
fn an_open_pull_request_is_unsettled_until_github_has_worked_out_its_merge() {
    let settled = snapshot(PrState::Open, Vec::new());
    assert!(!unsettled(&settled));
    let mut state = settled.clone();
    state.merge_state = MergeStateStatus::Unknown;
    assert!(unsettled(&state));
    let mut mergeable = settled.clone();
    mergeable.mergeable = Mergeable::Unknown;
    assert!(unsettled(&mergeable));
    mergeable.state = PrState::Merged { at: 1 };
    assert!(!unsettled(&mergeable));
}

#[test]
fn only_a_pull_request_recorded_open_and_seen_merged_is_due_a_close_out() {
    let merged = PrState::Merged { at: 5 };
    assert!(close_out_due(Some(&PrState::Open), &merged));
    assert!(close_out_due(Some(&PrState::Draft), &merged));
    assert!(!close_out_due(None, &merged));
    assert!(!close_out_due(Some(&PrState::Merged { at: 4 }), &merged));
    assert!(!close_out_due(Some(&PrState::Closed), &merged));
    assert!(!close_out_due(Some(&PrState::Open), &PrState::Closed));
    assert!(!close_out_due(Some(&PrState::Open), &PrState::Open));
}

fn facts() -> TierFacts {
    TierFacts {
        forge: true,
        upstream: true,
        awaiting_head: false,
        archived: false,
        state: Some(PrState::Open),
        checking: false,
        unsettled: false,
        pushed_at: None,
        now: NOW,
    }
}

#[test]
fn the_tier_is_fast_while_checks_run_or_after_a_push_and_slow_otherwise() {
    assert_eq!(tier(&facts()), Some(SLOW));
    assert_eq!(
        tier(&TierFacts {
            state: Some(PrState::Draft),
            ..facts()
        }),
        Some(SLOW)
    );
    assert_eq!(
        tier(&TierFacts {
            state: None,
            ..facts()
        }),
        Some(SLOW)
    );
    assert_eq!(
        tier(&TierFacts {
            checking: true,
            ..facts()
        }),
        Some(FAST)
    );
    assert_eq!(
        tier(&TierFacts {
            unsettled: true,
            ..facts()
        }),
        Some(FAST)
    );
    let pushed = |at| TierFacts {
        pushed_at: Some(at),
        state: None,
        ..facts()
    };
    assert_eq!(tier(&pushed(NOW - CHECKS_EXPECTED_MS)), Some(FAST));
    assert_eq!(tier(&pushed(NOW - CHECKS_EXPECTED_MS - 1)), Some(SLOW));
}

#[test]
fn nothing_is_timed_without_an_upstream_once_merged_or_closed_archived_or_off_github() {
    for facts in [
        TierFacts {
            upstream: false,
            ..facts()
        },
        TierFacts {
            state: Some(PrState::Merged { at: 1 }),
            checking: true,
            ..facts()
        },
        TierFacts {
            state: Some(PrState::Closed),
            ..facts()
        },
        TierFacts {
            archived: true,
            checking: true,
            ..facts()
        },
        TierFacts {
            forge: false,
            ..facts()
        },
    ] {
        assert_eq!(tier(&facts), None, "{facts:?}");
    }
}

#[test]
fn a_github_thread_document_names_its_place_status_link_and_every_comment() {
    let thread = ForgeThread {
        path: Some(RepoPath::parse("src/main.rs").unwrap()),
        line: Some(4),
        original_line: Some(2),
        side: Side::New,
        resolved: false,
        outdated: false,
        comments: vec![
            ForgeComment {
                login: "hubot".to_owned(),
                body: "Rename this.".to_owned(),
                url: "https://github.com/o/r/pull/7#discussion_r123".to_owned(),
                at: 1,
            },
            ForgeComment {
                login: "octocat".to_owned(),
                body: "Done.".to_owned(),
                url: "https://github.com/o/r/pull/7#discussion_r124".to_owned(),
                at: 2,
            },
        ],
    };

    let document = github_thread_document(&thread);

    assert_eq!(document.file_name, "github-main.rs-L5-123.md");
    let markdown = &document.markdown;
    assert!(
        markdown.starts_with("# GitHub review thread on `src/main.rs:5`\n"),
        "{markdown}"
    );
    assert!(markdown.contains("- Status: unresolved\n"));
    assert!(markdown.contains("- Link: https://github.com/o/r/pull/7#discussion_r123\n"));
    assert!(markdown.contains("## @hubot\n\nRename this.\n"));
    assert!(markdown.ends_with("## @octocat\n\nDone.\n"));

    let whole = ForgeThread {
        path: None,
        line: None,
        original_line: None,
        comments: Vec::new(),
        ..thread
    };
    assert_eq!(
        github_thread_document(&whole).file_name,
        "github-pull-request-thread.md"
    );
}

#[test]
fn a_gitlab_discussion_is_named_for_gitlab() {
    let thread = ForgeThread {
        path: None,
        line: None,
        original_line: None,
        side: Side::New,
        resolved: true,
        outdated: false,
        comments: vec![ForgeComment {
            login: "tanuki".to_owned(),
            body: "Squash these.".to_owned(),
            url: "https://git.example.test/a/b/c/-/merge_requests/3#note_55".to_owned(),
            at: 1,
        }],
    };

    let document = github_thread_document(&thread);

    assert_eq!(document.file_name, "gitlab-merge-request-55.md");
    assert!(
        document.markdown.starts_with(
            "# GitLab review thread on the merge request\n\n- Status: resolved on GitLab\n"
        ),
        "{}",
        document.markdown
    );
}

#[test]
fn a_push_not_yet_reported_counts_as_checking_whatever_the_old_head_said() {
    let failed = snapshot(PrState::Open, vec![check(CheckState::Fail)]);
    let pushed = Some(CommitId::from_bytes([2; 20]));
    assert!(awaiting_push(&failed, pushed));
    assert!(!awaiting_push(&failed, Some(failed.head)));
    assert!(!awaiting_push(&failed, None));
    let merged = snapshot(PrState::Merged { at: 1 }, Vec::new());
    assert!(!awaiting_push(&merged, pushed));

    assert_eq!(pill(Some(&failed), false, false), Some(PrPill::Failing));
    assert_eq!(pill(Some(&failed), true, true), Some(PrPill::Checking));
    assert!(checking(&failed, None, true, NOW));
    assert!(!checking(&merged, None, true, NOW));
    assert_eq!(
        tier(&TierFacts {
            awaiting_head: true,
            ..facts()
        }),
        Some(FAST)
    );
}

#[test]
fn a_warning_and_a_manual_job_stand_in_no_merges_way() {
    assert!(!super::failed(&check(CheckState::Warning)));
    assert!(!super::failed(&check(CheckState::Manual)));
    assert!(super::failed(&check(CheckState::Cancelled)));
    let json = serde_json::to_string(&CheckState::Warning).unwrap();
    assert_eq!(json, "\"warning\"");
}

#[test]
fn a_snapshot_written_before_gitlab_reads_and_writes_the_same_bytes() {
    let old = serde_json::to_value(snapshot(PrState::Open, vec![check(CheckState::Pass)])).unwrap();
    assert!(old.get("merge_detail").is_none() && old.get("approvals").is_none());
    assert!(old.get("base_commit").is_none());
    let back: PrSnapshot = serde_json::from_value(old.clone()).unwrap();
    assert_eq!(serde_json::to_value(&back).unwrap(), old);

    let mut next = back;
    next.merge_detail = Some(MergeDetail::Other("blocked_status".to_owned()));
    next.approvals = Some(Approvals {
        approved: false,
        left: None,
    });
    let json = serde_json::to_value(&next).unwrap();
    assert_eq!(json["merge_detail"]["status"], "other");
    assert_eq!(serde_json::from_value::<PrSnapshot>(json).unwrap(), next);
}

#[test]
fn a_change_belongs_to_a_repository_when_its_page_is_the_forges_page_for_its_number() {
    use crate::forge::{Forge, ForgeRepo};

    let github = ForgeRepo::new(Forge::Github, "github.com", "O/R");
    let pr = snapshot(PrState::Open, Vec::new()).pr;
    assert!(pr.belongs_to(&github));
    assert!(!pr.belongs_to(&ForgeRepo::new(Forge::Github, "github.com", "o/other")));
    let gitlab = ForgeRepo::new(Forge::Gitlab, "gitlab.com", "g/s/p");
    let mr = PrRef {
        url: "https://gitlab.com/g/s/p/-/merge_requests/7".to_owned(),
        ..pr
    };
    assert!(mr.belongs_to(&gitlab));
    assert!(!mr.belongs_to(&github));
}
