use std::path::PathBuf;

use ensemblr_client::integrations::{SourceFreshness, SourceProblem, TrackerSource};
use ensemblr_core::attachment::{Attachment, AttachmentKind};
use ensemblr_core::integrations::{
    IssueState, LinearIssueId, LinearOrganizationId, LinearTeamId, Person, TeamRef, TrackerIssue,
    TrackerKey,
};

use super::{
    AssigneeFilter, Backlog, Filters, Sort, SourceFacet, Team, assignees, banners, offers_teams,
    picker, seed_message, shown, stale, stamp, teams,
};
use crate::model::workspaces::testing::project_id;

/// A Linear issue `ENG-<n>` of priority `priority`, taken by Project 1.
pub(crate) fn linear(n: u32, priority: u8, updated: &str) -> TrackerIssue {
    TrackerIssue {
        key: TrackerKey::Linear {
            organization: LinearOrganizationId::new("org-a"),
            issue: LinearIssueId::new(format!("i-{n}")),
        },
        identifier: format!("ENG-{n}"),
        title: format!("Linear issue {n}"),
        url: format!("https://linear.app/acme/issue/ENG-{n}"),
        container: Some(
            TeamRef {
                id: LinearTeamId::new("t-eng"),
                key: "ENG".to_owned(),
            }
            .into(),
        ),
        project_name: None,
        priority,
        state: IssueState::Unstarted,
        state_name: String::new(),
        assignee: None,
        viewer: None,
        owner: Some("Acme".to_owned().into()),
        account: None,
        takers: vec![project_id(1)],
        updated_at: updated.to_owned(),
    }
}

/// GitHub issue `#<n>` of `o/r`, taken by Project 2.
pub(crate) fn github(n: u64, updated: &str) -> TrackerIssue {
    TrackerIssue {
        key: TrackerKey::Github {
            repo: "o/r".to_owned(),
            number: n,
        },
        identifier: format!("#{n}"),
        title: format!("GitHub issue {n}"),
        url: format!("https://github.com/o/r/issues/{n}"),
        container: None,
        project_name: None,
        priority: 0,
        state: IssueState::Open,
        state_name: String::new(),
        assignee: None,
        viewer: None,
        owner: None,
        account: None,
        takers: vec![project_id(2)],
        updated_at: updated.to_owned(),
    }
}

fn ada() -> Person {
    Person {
        id: "u-ada".to_owned(),
        name: "Ada".to_owned(),
    }
}

fn identifiers(issues: &[TrackerIssue], indexes: &[usize]) -> Vec<String> {
    indexes
        .iter()
        .map(|index| issues[*index].identifier.clone())
        .collect()
}

fn issues() -> Vec<TrackerIssue> {
    let mut assigned = linear(3, 1, "2026-10-21");
    assigned.assignee = Some(ada());
    vec![
        linear(1, 0, "2026-10-25"),
        linear(2, 3, "2026-10-24"),
        assigned,
        github(7, "2026-10-26"),
    ]
}

#[test]
fn the_source_facet_keeps_one_tracker_and_the_sort_puts_urgent_first_and_no_priority_last() {
    let issues = issues();
    let all = shown(&issues, &Filters::default(), None, "");
    assert_eq!(
        identifiers(&issues, &all),
        ["ENG-3", "ENG-2", "#7", "ENG-1"]
    );
    let linear_only = Filters {
        source: SourceFacet::Linear,
        ..Filters::default()
    };
    assert_eq!(
        identifiers(&issues, &shown(&issues, &linear_only, None, "")),
        ["ENG-3", "ENG-2", "ENG-1"]
    );
    let github_by_update = Filters {
        source: SourceFacet::Github,
        sort: Sort::Updated,
        ..Filters::default()
    };
    assert_eq!(
        identifiers(&issues, &shown(&issues, &github_by_update, None, "")),
        ["#7"]
    );
    let by_update = Filters {
        sort: Sort::Updated,
        ..Filters::default()
    };
    assert_eq!(
        identifiers(&issues, &shown(&issues, &by_update, None, "")),
        ["#7", "ENG-1", "ENG-2", "ENG-3"]
    );
}

/// `issue` moved to team `id`, keyed `key`, of `organization`.
fn of(mut issue: TrackerIssue, id: &str, key: &str, organization: &str) -> TrackerIssue {
    issue.container = Some(
        TeamRef {
            id: LinearTeamId::new(id),
            key: key.to_owned(),
        }
        .into(),
    );
    issue.owner = Some(organization.to_owned().into());
    issue
}

fn ops() -> Team {
    Team {
        id: LinearTeamId::new("t-ops").to_string(),
        label: "OPS".to_owned(),
    }
}

#[test]
fn the_team_facet_keeps_one_teams_linear_issues_and_drops_githubs() {
    let mut issues = issues();
    issues.push(of(linear(9, 2, "2026-10-20"), "t-ops", "OPS", "Acme"));
    let ops_only = Filters::default().with_team(Some(ops()));
    assert_eq!(
        identifiers(&issues, &shown(&issues, &ops_only, None, "")),
        ["ENG-9"]
    );
    let every = ops_only.with_team(None);
    assert_eq!(shown(&issues, &every, None, "").len(), issues.len());
}

#[test]
fn choosing_githubs_issues_lets_the_team_go_and_hides_the_facet() {
    let chosen = Filters::default().with_team(Some(ops()));
    let github = chosen.with_source(SourceFacet::Github);
    assert_eq!(github.team, None);
    assert_eq!(chosen.with_source(SourceFacet::Linear).team, Some(ops()));
    let mut two = issues();
    two.push(of(linear(9, 2, "2026-10-20"), "t-ops", "OPS", "Acme"));
    assert!(!offers_teams(&teams(&two), &github));
}

#[test]
fn the_teams_are_listed_once_each_by_key_and_a_shared_key_names_its_organization() {
    let issues = vec![
        linear(1, 0, "2026-10-25"),
        linear(2, 0, "2026-10-24"),
        of(linear(3, 0, "2026-10-23"), "t-ops", "OPS", "Acme"),
        of(linear(4, 0, "2026-10-22"), "t-eng-b", "ENG", "Beta"),
        github(7, "2026-10-26"),
    ];
    let labels: Vec<String> = teams(&issues).into_iter().map(|team| team.label).collect();
    assert_eq!(labels, ["ENG \u{b7} Acme", "ENG \u{b7} Beta", "OPS"]);
}

#[test]
fn the_team_facet_shows_with_two_teams_or_one_chosen_and_hides_with_one() {
    let one = teams(&issues());
    assert_eq!(one.len(), 1);
    assert!(!offers_teams(&one, &Filters::default()));
    assert!(offers_teams(
        &[],
        &Filters::default().with_team(Some(ops()))
    ));
    let mut two = issues();
    two.push(of(linear(9, 2, "2026-10-20"), "t-ops", "OPS", "Acme"));
    assert!(offers_teams(&teams(&two), &Filters::default()));
    assert!(!offers_teams(
        &teams(&[github(7, "2026-10-26")]),
        &Filters::default()
    ));
}

/// A user id means one account: the same id on another instance isn't Me.
#[test]
fn me_is_the_assignee_who_is_that_rows_viewer_and_no_one_elses() {
    let held = |n: u32, assignee: &str, viewer: &str| TrackerIssue {
        assignee: Some(Person {
            id: assignee.to_owned(),
            name: assignee.to_owned(),
        }),
        viewer: Some(viewer.to_owned()),
        ..linear(n, 0, "2026-10-20")
    };
    let issues = [held(1, "u-9", "u-7"), held(2, "u-9", "u-9")];
    let mine = Filters {
        assignee: AssigneeFilter::Me,
        ..Filters::default()
    };
    assert_eq!(
        identifiers(&issues, &shown(&issues, &mine, None, "")),
        ["ENG-2"]
    );
}

#[test]
fn the_assignee_filter_keeps_mine_nobodys_or_one_persons() {
    let mut issues = issues();
    for issue in &mut issues {
        issue.viewer = Some("u-ada".to_owned());
    }
    let only = |assignee| Filters {
        assignee,
        ..Filters::default()
    };
    assert_eq!(
        identifiers(
            &issues,
            &shown(&issues, &only(AssigneeFilter::Me), None, "")
        ),
        ["ENG-3"]
    );
    assert_eq!(
        shown(&issues, &only(AssigneeFilter::Unassigned), None, "").len(),
        3
    );
    assert_eq!(
        identifiers(
            &issues,
            &shown(
                &issues,
                &only(AssigneeFilter::Person("u-ada".to_owned())),
                None,
                ""
            )
        ),
        ["ENG-3"]
    );
    assert_eq!(assignees(&issues), [ada()]);
}

#[test]
fn a_project_facet_keeps_the_issues_its_repository_takes_and_the_text_filters() {
    let issues = issues();
    let facet = shown(&issues, &Filters::default(), Some(project_id(2)), "");
    assert_eq!(identifiers(&issues, &facet), ["#7"]);
    let typed = shown(&issues, &Filters::default(), None, "eng-2");
    assert_eq!(identifiers(&issues, &typed), ["ENG-2"]);
    let titled = shown(&issues, &Filters::default(), None, "github");
    assert_eq!(identifiers(&issues, &titled), ["#7"]);
}

#[test]
fn the_picker_lists_the_picked_repositorys_issues_by_priority_then_update() {
    let issues = issues();
    let rows = picker(&issues, project_id(1), "", &AssigneeFilter::Anyone);
    assert_eq!(identifiers(&issues, &rows), ["ENG-3", "ENG-2", "ENG-1"]);
    let searched = picker(&issues, project_id(1), "issue 1", &AssigneeFilter::Anyone);
    assert_eq!(identifiers(&issues, &searched), ["ENG-1"]);
    assert_eq!(
        picker(&issues, project_id(3), "", &AssigneeFilter::Anyone),
        Vec::<usize>::new()
    );
    let mut both = linear(9, 2, "2026-10-01");
    both.takers.push(project_id(2));
    assert_eq!(
        destinations(&both, &[project_id(2), project_id(3), project_id(1)]),
        [project_id(2), project_id(1)]
    );
}

fn destinations(
    issue: &TrackerIssue,
    projects: &[ensemblr_core::ProjectId],
) -> Vec<ensemblr_core::ProjectId> {
    projects
        .iter()
        .copied()
        .filter(|project| issue.takers.contains(project))
        .collect()
}

fn source(
    project: u128,
    fetched_at: Option<i64>,
    failure: Option<SourceProblem>,
) -> SourceFreshness {
    SourceFreshness {
        source: TrackerSource::Github {
            project: project_id(project),
            repo: Some(format!("o/r{project}")),
        },
        fetched_at,
        refreshing: false,
        failure_since: failure.as_ref().map(|_| 5),
        failure,
    }
}

#[test]
fn sources_failing_alike_fold_into_one_banner_and_the_stamp_is_the_oldest_answer() {
    let freshness = [
        source(1, Some(30), Some(SourceProblem::GhNotAuthenticated)),
        source(2, Some(10), None),
        source(3, Some(20), Some(SourceProblem::GhNotAuthenticated)),
        source(4, Some(40), Some(SourceProblem::GhRateLimited)),
    ];
    let name = |source: &TrackerSource| match source {
        TrackerSource::Github { repo, .. } | TrackerSource::Gitlab { repo, .. } => {
            repo.clone().unwrap_or_default()
        }
        TrackerSource::Kaneo { .. } => String::new(),
        TrackerSource::Linear { account } => account.to_string(),
    };
    let folded = banners(&freshness, name);
    assert_eq!(folded.len(), 2);
    assert_eq!(folded[0].problem, SourceProblem::GhNotAuthenticated);
    assert_eq!(folded[0].sources, ["o/r1", "o/r3"]);
    assert_eq!(folded[1].sources, ["o/r4"]);
    assert_eq!(stamp(&freshness), Some(10));
    assert!(stale(&freshness));
    assert_eq!(stamp(&[source(1, None, None)]), None);
    assert!(!stale(&[source(1, Some(1), None)]));
}

#[test]
fn deltas_change_issues_in_place_and_drop_a_gone_selection() {
    let mut backlog = Backlog::default();
    backlog.reset(issues(), vec![source(1, Some(1), None)]);
    let first = backlog.revision();
    let gone = backlog.issues()[0].key.clone();
    backlog.selected = Some(gone.clone());
    let mut renamed = github(7, "2026-10-27");
    renamed.title = "Renamed".to_owned();

    backlog.apply(
        vec![renamed.clone(), github(8, "2026-10-27")],
        &[gone],
        Some(vec![source(1, Some(9), None)]),
    );

    assert!(backlog.revision() > first);
    assert_eq!(backlog.issues().len(), 4);
    assert_eq!(backlog.issue(&renamed.key).unwrap().title, "Renamed");
    assert_eq!(backlog.selected, None);
    assert_eq!(backlog.freshness()[0].fetched_at, Some(9));
}

#[test]
fn a_complete_list_of_sources_replaces_the_held_ones_and_none_keeps_them() {
    let mut backlog = Backlog::default();
    backlog.reset(
        issues(),
        vec![
            source(1, Some(1), Some(SourceProblem::GhNotAuthenticated)),
            source(2, Some(1), None),
        ],
    );

    backlog.apply(Vec::new(), &[], None);
    assert_eq!(backlog.freshness().len(), 2);

    backlog.apply(Vec::new(), &[], Some(vec![source(2, Some(3), None)]));
    assert_eq!(backlog.freshness(), [source(2, Some(3), None)]);
    assert!(!stale(backlog.freshness()));

    backlog.apply(Vec::new(), &[], Some(Vec::new()));
    assert_eq!(backlog.freshness(), []);
}

#[test]
fn a_seed_puts_the_prompt_then_the_issue_as_a_token() {
    let attachment = Attachment {
        kind: AttachmentKind::Issue,
        name: "issue-ENG-1.md".to_owned(),
        path: PathBuf::from(".context/attachments/abc/issue-ENG-1.md"),
        bytes: 40,
        preview: None,
    };
    let seeded = seed_message("Work on ENG-1: Fix it.", std::slice::from_ref(&attachment));
    assert_eq!(seeded.text, "Work on ENG-1: Fix it.\n\nissue-ENG-1.md");
    assert_eq!(seeded.tokens.len(), 1);
    assert_eq!(seeded.tokens[0].attachment, attachment);
    assert!(seeded.check().is_ok());
}

#[test]
fn repository_default_prefers_the_facet_then_the_workspace_then_the_first_taker() {
    let first = project_id(1);
    let workspace = project_id(2);
    let facet = project_id(3);
    let unrelated = project_id(4);
    let takers = [first, workspace, facet];

    assert_eq!(
        super::preferred_repository(&takers, Some(facet), Some(workspace)),
        Some(facet)
    );
    assert_eq!(
        super::preferred_repository(&takers, Some(unrelated), Some(workspace)),
        Some(workspace)
    );
    assert_eq!(
        super::preferred_repository(&takers, None, Some(unrelated)),
        Some(first)
    );
    assert_eq!(
        super::preferred_repository(&[], Some(facet), Some(workspace)),
        None
    );
}

#[test]
fn an_issue_hidden_by_search_or_assignee_cannot_be_created() {
    let issue = linear(1, 0, "2026-10-25");
    let key = issue.key.clone();
    let issues = [issue, linear(2, 0, "2026-10-25")];
    for (search, filter, visible) in [
        ("ENG-1", AssigneeFilter::Anyone, true),
        ("ENG-2", AssigneeFilter::Anyone, false),
        ("", AssigneeFilter::Person(ada().id), false),
    ] {
        let indexes = picker(&issues, project_id(1), search, &filter);
        let rows: Vec<_> = indexes
            .into_iter()
            .map(|index| issues[index].clone())
            .collect();
        assert_eq!(
            super::visible_selection(&rows, Some(&key)).is_some(),
            visible
        );
    }
}

#[test]
fn dropping_an_issue_creates_directly_only_with_a_matching_facet_or_a_sole_taker() {
    let first = project_id(1);
    let facet = project_id(2);
    let unrelated = project_id(3);
    assert_eq!(
        super::drop_repository(&[first, facet], Some(facet)),
        Some(facet)
    );
    assert_eq!(
        super::drop_repository(&[first, facet], Some(unrelated)),
        None
    );
    assert_eq!(
        super::drop_repository(&[first], Some(unrelated)),
        Some(first)
    );
    assert_eq!(super::drop_repository(&[], Some(facet)), None);
}

#[test]
fn a_gitlab_source_that_answered_shows_no_banner_and_its_failures_fold_by_glab_problem() {
    let gitlab = |project: u128, failure: Option<SourceProblem>| SourceFreshness {
        source: TrackerSource::Gitlab {
            project: project_id(project),
            repo: Some(format!("gitlab.com/g/p{project}")),
        },
        fetched_at: Some(1),
        refreshing: false,
        failure_since: failure.as_ref().map(|_| 5),
        failure,
    };
    let name = |source: &TrackerSource| match source {
        TrackerSource::Github { repo, .. } | TrackerSource::Gitlab { repo, .. } => {
            repo.clone().unwrap_or_default()
        }
        TrackerSource::Kaneo { .. } => String::new(),
        TrackerSource::Linear { account } => account.to_string(),
    };
    assert_eq!(banners(&[gitlab(1, None)], name), Vec::new());
    let folded = banners(
        &[
            gitlab(1, Some(SourceProblem::GlabMissing)),
            gitlab(2, Some(SourceProblem::GlabMissing)),
        ],
        name,
    );
    assert_eq!(folded.len(), 1);
    assert_eq!(folded[0].sources.len(), 2);
}
