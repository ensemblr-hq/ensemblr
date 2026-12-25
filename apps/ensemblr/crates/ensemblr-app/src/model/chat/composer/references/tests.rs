use ensemblr_core::integrations::{IssueState, LinearIssueId, LinearOrganizationId, TrackerKey};

use super::*;
use crate::model::workspaces::testing::project_id as project;

/// Builds a GitHub row from `number`, `title` and `takers`; returns the fixture issue.
fn github(number: u64, title: &str, takers: Vec<ProjectId>) -> TrackerIssue {
    TrackerIssue {
        key: TrackerKey::Github {
            repo: "acme/app".to_owned(),
            number,
        },
        identifier: format!("#{number}"),
        title: title.to_owned(),
        url: format!("https://github.com/acme/app/issues/{number}"),
        container: None,
        project_name: None,
        priority: 0,
        state: IssueState::Open,
        state_name: String::new(),
        assignee: None,
        viewer: None,
        owner: None,
        account: None,
        takers,
        updated_at: String::new(),
    }
}

/// Builds a Linear row from `identifier`, `title` and `state`; returns the fixture issue.
fn linear(identifier: &str, title: &str, state: IssueState) -> TrackerIssue {
    TrackerIssue {
        key: TrackerKey::Linear {
            organization: LinearOrganizationId::new("org"),
            issue: LinearIssueId::new(identifier),
        },
        identifier: identifier.to_owned(),
        url: format!("https://linear.app/acme/issue/{identifier}"),
        state,
        owner: Some("Acme".to_owned().into()),
        ..github(0, title, Vec::new())
    }
}

fn listed(number: u64, title: &str) -> IssueInfo {
    IssueInfo {
        number,
        title: title.to_owned(),
        url: format!("https://github.com/acme/app/issues/{number}"),
        closed: false,
        updated_at: String::new(),
        forge: None,
    }
}

fn pull(number: u64, title: &str) -> PullRequestInfo {
    PullRequestInfo {
        number,
        title: title.to_owned(),
        author: "someone".to_owned(),
        head: "feature".to_owned(),
        base: "main".to_owned(),
        url: format!("https://github.com/acme/app/pull/{number}"),
        draft: false,
        state: PullRequestState::Open,
        cross_repository: false,
        head_repository: None,
        updated_at: String::new(),
        forge: None,
    }
}

/// The rows' identifiers for `typed`, no Workspace rows.
fn shown(backlog: &[TrackerIssue], found: &Found, typed: &str) -> Vec<String> {
    references(&Own::default(), backlog, found, Some(project(1)), typed)
        .into_iter()
        .map(|row| row.identifier)
        .collect()
}

#[test]
fn the_workspaces_own_rows_come_first_then_issues_then_pull_requests() {
    let backlog = [
        linear("ENG-1", "Elsewhere", IssueState::Unstarted),
        github(7, "Ours", vec![project(1)]),
        github(8, "Another repository's", vec![project(2)]),
        linear("ENG-2", "Done", IssueState::Completed),
    ];
    let found = Found {
        linear: vec![linear("ENG-3", "Mine, started", IssueState::Started)],
        github: vec![listed(6, "Assigned to me"), listed(7, "Ours")],
        pulls: vec![pull(9, "A fix"), pull(10, "This branch's")],
    };
    let own = Own {
        pull: own_pull(10, None, Some(PrPill::Draft), None, &found.pulls),
        issue: own_issue(&Source::Issue {
            title: "Make it".to_owned(),
            url: "https://github.com/acme/app/issues/4".to_owned(),
            tracker: Tracker::Github {
                number: 4,
                id: None,
            },
        }),
    };

    let rows = references(&own, &backlog, &found, Some(project(1)), "");

    let identifiers: Vec<&str> = rows.iter().map(|row| row.identifier.as_str()).collect();
    // #10 is the Workspace's and listed: it shows once, first. #7 is in
    // the Backlog and in the list: it shows once too. ENG-2 is done and
    // still listed; #8 is another repository's and isn't.
    assert_eq!(
        identifiers,
        ["#10", "#4", "#7", "#6", "ENG-1", "ENG-3", "ENG-2", "#9"]
    );
    assert_eq!(rows[0].kind, ReferenceKind::PullRequest(PullState::Draft));
    assert_eq!(rows[7].kind, ReferenceKind::PullRequest(PullState::Open));
}

#[test]
fn every_state_is_listed_from_triage_to_canceled_then_drafts_to_closed_pull_requests() {
    let found = Found {
        linear: vec![
            linear("ENG-6", "Dropped", IssueState::Canceled),
            linear("ENG-5", "Done", IssueState::Completed),
            linear("ENG-4", "Doing", IssueState::Started),
            linear("ENG-3", "To do", IssueState::Unstarted),
            linear("ENG-2", "Someday", IssueState::Backlog),
            linear("ENG-1", "New", IssueState::Triage),
        ],
        github: vec![
            IssueInfo {
                closed: true,
                ..listed(21, "Fixed")
            },
            listed(20, "Reported"),
        ],
        pulls: vec![
            PullRequestInfo {
                state: PullRequestState::Closed,
                ..pull(13, "Abandoned")
            },
            PullRequestInfo {
                state: PullRequestState::Merged,
                ..pull(12, "Shipped")
            },
            pull(11, "Review me"),
            PullRequestInfo {
                draft: true,
                ..pull(10, "Not yet")
            },
            PullRequestInfo {
                state: PullRequestState::Closed,
                draft: true,
                ..pull(14, "A closed draft")
            },
        ],
    };

    let rows = references(&Own::default(), &[], &found, Some(project(1)), "");

    let identifiers: Vec<&str> = rows.iter().map(|row| row.identifier.as_str()).collect();
    // An open GitHub issue stands with the unstarted, a closed one with the
    // completed, each before another Project's Linear issue.
    assert_eq!(
        identifiers,
        [
            "ENG-1", "ENG-2", "#20", "ENG-3", "ENG-4", "#21", "ENG-5", "ENG-6", "#10", "#11",
            "#12", "#13", "#14"
        ]
    );
    let pulls: Vec<ReferenceKind> = rows[8..].iter().map(|row| row.kind).collect();
    assert_eq!(
        pulls,
        [
            PullState::Draft,
            PullState::Open,
            PullState::Merged,
            PullState::Closed,
            PullState::Closed
        ]
        .map(ReferenceKind::PullRequest)
    );
    assert_eq!(rows[5].state, Some(IssueState::Completed));
}

#[test]
fn an_issue_listed_twice_shows_its_copy_updated_last_where_its_best_copy_stands() {
    let updated = |issue: TrackerIssue, at: &str| TrackerIssue {
        updated_at: at.to_owned(),
        ..issue
    };
    // The Backlog still has ENG-7 unstarted; the list `#` asked for says
    // it was completed since. ENG-8 went the other way.
    let backlog = [
        updated(
            linear("ENG-7", "Finished", IssueState::Unstarted),
            "2026-11-01T00:00:00Z",
        ),
        updated(
            linear("ENG-8", "Reopened", IssueState::Started),
            "2026-11-20T00:00:00Z",
        ),
    ];
    let found = Found {
        linear: vec![
            updated(
                linear("ENG-7", "Finished", IssueState::Completed),
                "2026-11-20T00:00:00Z",
            ),
            updated(
                linear("ENG-8", "Reopened", IssueState::Completed),
                "2026-11-01T00:00:00Z",
            ),
            linear("ENG-9", "Doing", IssueState::Started),
        ],
        github: vec![IssueInfo {
            closed: true,
            updated_at: "2026-11-20T00:00:00Z".to_owned(),
            ..listed(4, "Make it")
        }],
        ..Found::default()
    };
    let own = Own {
        pull: None,
        issue: own_issue(&Source::Issue {
            title: "Make it".to_owned(),
            url: "https://github.com/acme/app/issues/4".to_owned(),
            tracker: Tracker::Github {
                number: 4,
                id: None,
            },
        }),
    };

    let rows = references(&own, &backlog, &found, Some(project(1)), "");

    let shown: Vec<(&str, Option<IssueState>)> = rows
        .iter()
        .map(|row| (row.identifier.as_str(), row.state))
        .collect();
    // The Workspace's issue still leads, now with its state.
    assert_eq!(
        shown,
        [
            ("#4", Some(IssueState::Completed)),
            ("ENG-8", Some(IssueState::Started)),
            ("ENG-9", Some(IssueState::Started)),
            ("ENG-7", Some(IssueState::Completed)),
        ]
    );
}

#[test]
fn digits_find_that_number_then_numbers_that_start_with_them_then_text() {
    let found = Found {
        github: vec![listed(420, "Four twenty"), listed(42, "Slow search")],
        pulls: vec![pull(142, "Bump"), pull(42, "Fix 42"), pull(4, "Tiny")],
        linear: vec![linear("ENG-42", "Linear", IssueState::Started)],
    };
    // Issue #42 and PR #42 (same number, different pages), then #420,
    // then the rows that only hold "42", issues before pull requests.
    assert_eq!(
        shown(&[], &found, "42"),
        ["#42", "#42", "#420", "ENG-42", "#142"]
    );
}

#[test]
fn a_linear_key_finds_linear_identifiers_first() {
    let found = Found {
        linear: vec![
            linear("ENG-120", "Later", IssueState::Started),
            linear("ENG-12", "Crash", IssueState::Started),
            linear("DES-5", "Engine sounds", IssueState::Started),
        ],
        pulls: vec![pull(3, "ENG-12 follow-up")],
        ..Found::default()
    };
    assert_eq!(shown(&[], &found, "eng-12"), ["ENG-12", "ENG-120", "#3"]);
    // A team key alone lists its issues, then other rows that hold it.
    assert_eq!(
        shown(&[], &found, "ENG"),
        ["ENG-120", "ENG-12", "DES-5", "#3"]
    );
}

#[test]
fn other_text_matches_identifiers_and_titles() {
    let backlog = [
        linear("ENG-12", "Crash on start", IssueState::Started),
        github(42, "Slow search", vec![project(1)]),
    ];
    let found = Found {
        pulls: vec![pull(43, "Speed up search")],
        ..Found::default()
    };
    assert_eq!(shown(&backlog, &found, "slow search"), ["#42"]);
    assert_eq!(shown(&backlog, &found, "SEARCH"), ["#42", "#43"]);
    assert_eq!(shown(&backlog, &found, "on start"), ["ENG-12"]);
    assert_eq!(
        shown(&backlog, &found, "nothing like it"),
        Vec::<String>::new()
    );
}

#[test]
fn a_search_answer_adds_to_what_was_found_and_replaces_the_same_page() {
    let opened = Found {
        github: vec![listed(1, "Old title"), listed(2, "Two")],
        ..Found::default()
    };
    let hits = Found {
        github: vec![listed(1, "New title"), listed(3, "Three")],
        ..Found::default()
    };
    let merged = opened.merged(hits);
    let titles: Vec<&str> = merged
        .github
        .iter()
        .map(|issue| issue.title.as_str())
        .collect();
    assert_eq!(titles, ["Two", "New title", "Three"]);
}

#[test]
fn a_late_answer_keeps_the_copy_updated_last_whichever_came_first() {
    let at = |pull: PullRequestInfo, state, updated: &str| PullRequestInfo {
        state,
        updated_at: updated.to_owned(),
        ..pull
    };
    let merged_now = || Found {
        pulls: vec![at(
            pull(150, "Ship it"),
            PullRequestState::Merged,
            "2026-11-20T00:00:00Z",
        )],
        ..Found::default()
    };
    let open_before = || Found {
        pulls: vec![at(
            pull(150, "Ship it"),
            PullRequestState::Open,
            "2026-11-10T00:00:00Z",
        )],
        ..Found::default()
    };
    for found in [
        merged_now().merged(open_before()),
        open_before().merged(merged_now()),
    ] {
        let states: Vec<PullRequestState> = found.pulls.iter().map(|pull| pull.state).collect();
        assert_eq!(states, [PullRequestState::Merged]);
    }
}

#[test]
fn the_workspaces_pull_request_comes_from_its_source_when_not_listed() {
    let source = Source::PullRequest {
        number: 5,
        url: "https://github.com/acme/app/pull/5".to_owned(),
        title: "Adopted".to_owned(),
        head: ensemblr_core::BranchName::new("adopted").expect("a branch name"),
        from: None,
    };
    let merged = own_pull(5, None, Some(PrPill::Merged), Some(&source), &[]).unwrap();
    assert_eq!(merged.kind, ReferenceKind::PullRequest(PullState::Merged));
    assert_eq!(merged.title, "Adopted");
    assert_eq!(own_pull(6, None, None, Some(&source), &[]), None);
}

#[test]
fn a_pick_attaches_a_link_to_its_page_named_as_its_chip_reads() {
    let attached = |row: &Reference| {
        let attachment = row.attachment();
        (
            attachment.kind,
            attachment.name,
            attachment.path,
            attachment.bytes,
        )
    };
    let found = Found {
        pulls: vec![pull(3, "Tidy")],
        ..Found::default()
    };
    let rows = references(&Own::default(), &[], &found, None, "");
    assert_eq!(
        attached(&rows[0]),
        (
            AttachmentKind::PullRequest,
            "PR #3".to_owned(),
            "https://github.com/acme/app/pull/3".into(),
            0
        )
    );
    let issue = [linear("ENG-1", "Fix", IssueState::Backlog)];
    let rows = references(&Own::default(), &issue, &Found::default(), None, "");
    assert_eq!(
        attached(&rows[0]),
        (
            AttachmentKind::LinearIssue,
            "ENG-1".to_owned(),
            "https://linear.app/acme/issue/ENG-1".into(),
            0
        )
    );
    let issue = Reference::of_issue(&github(8, "Crash", Vec::new())).attachment();
    assert_eq!(
        (issue.kind, issue.name.as_str()),
        (AttachmentKind::GithubIssue, "#8")
    );
}

#[test]
fn a_gitlab_merge_request_reads_bang_iid_and_attaches_as_a_merge_request() {
    let found = Found {
        pulls: vec![PullRequestInfo {
            forge: Some(Forge::Gitlab),
            url: "https://gitlab.com/acme/app/-/merge_requests/3".to_owned(),
            ..pull(3, "Tidy")
        }],
        ..Found::default()
    };
    let rows = references(&Own::default(), &[], &found, None, "");
    assert_eq!(rows[0].kind, ReferenceKind::MergeRequest(PullState::Open));
    assert_eq!(rows[0].identifier, "!3");
    assert_eq!(rows[0].number(), Some("3"));
    let attached = rows[0].attachment();
    assert_eq!(
        (attached.kind, attached.name.as_str()),
        (AttachmentKind::MergeRequest, "MR !3")
    );
}

#[test]
fn a_gitlab_issue_reads_hash_iid_and_attaches_as_a_gitlab_issue() {
    let issue = IssueInfo {
        forge: Some(Forge::Gitlab),
        ..listed(8, "Crash")
    };
    let row = Reference::of_github(&issue);
    assert_eq!(row.kind, ReferenceKind::GitlabIssue);
    assert_eq!(row.identifier, "#8");
    assert_eq!(row.attachment().kind, AttachmentKind::GitlabIssue);
}

#[test]
fn the_workspaces_own_merge_request_on_gitlab_reads_bang_iid() {
    let pulls = [PullRequestInfo {
        forge: Some(Forge::Gitlab),
        ..pull(5, "Tidy")
    }];
    let own = own_pull(5, Some(Forge::Gitlab), Some(PrPill::Merged), None, &pulls).unwrap();
    assert_eq!(own.kind, ReferenceKind::MergeRequest(PullState::Merged));
    assert_eq!(own.identifier, "!5");
}

/// Verifies the Kaneo reference kind's serde tag; takes no inputs and returns nothing.
#[test]
fn kaneo_reference_kind_round_trips() {
    let encoded = serde_json::to_string(&ReferenceKind::KaneoIssue).unwrap();
    assert_eq!(encoded, "\"kaneo_issue\"");
    assert_eq!(
        serde_json::from_str::<ReferenceKind>(&encoded).unwrap(),
        ReferenceKind::KaneoIssue
    );
}
