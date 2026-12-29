//! Whether an Environment still vouches for a forge row: held and incoming
//! search hits, saved rows and late write answers all ask the one question,
//! and a saved change keeps who listed each copy.

use ensemblr_client::integrations::{
    ForgeIssueDetail, ForgeIssueList, SourceFreshness, SourceProblem, TrackerSource,
};
use ensemblr_core::forge::Forge;
use ensemblr_core::integrations::{IssueState, Person, TrackerIssue, TrackerKey};

use super::forge_open::ForgeRef;
use super::forge_tests::{at, detail, env, github, list, listing, repository, row, titles};
use super::{AssigneeFilter, IssuesModel};
use crate::model::workspaces::testing::project_id;

/// Answers a new list read of the `n`th Environment with `answer`, and says
/// what the words are to be searched again for.
fn answer(model: &mut IssuesModel, n: u128, answer: ForgeIssueList) -> bool {
    let number = model.forges.begin_read(env(n), false).expect("it is ready");
    model
        .forges
        .take_list(env(n), number, Ok(at(1, answer)))
        .search
}

/// Where the Project on the repository `repo` of `forge` stands; `None` for one
/// whose repository isn't named yet.
fn source(
    forge: Forge,
    repo: Option<&str>,
    refreshing: bool,
    failure: Option<SourceProblem>,
) -> SourceFreshness {
    let (project, repo) = (project_id(1), repo.map(str::to_owned));
    SourceFreshness {
        source: match forge {
            Forge::Github => TrackerSource::Github { project, repo },
            Forge::Gitlab => TrackerSource::Gitlab { project, repo },
        },
        fetched_at: None,
        refreshing,
        failure,
        failure_since: None,
    }
}

/// Closed issue `#1` of the GitHub repository `acme/api`, as `viewer` read it.
fn private(viewer: &str) -> TrackerIssue {
    let mut issue = github("acme/api", 1, 1);
    issue.title = "Private".to_owned();
    issue.state = IssueState::Completed;
    issue.viewer = Some(viewer.to_owned());
    issue
}

/// Closed issue `#2` of the GitLab project `acme/web`, as `viewer` read it.
fn lab(viewer: &str) -> TrackerIssue {
    let mut issue = private(viewer);
    let held = repository(Forge::Gitlab, "acme/web").container;
    issue.key = TrackerKey::Gitlab {
        repo: "gitlab.com/acme/web".to_owned(),
        iid: 2,
    };
    "Lab".clone_into(&mut issue.title);
    issue.url = "https://gitlab.com/acme/web/-/issues/2".to_owned();
    issue.container = Some(held);
    issue
}

/// Both repositories, each read as `viewer` where one is given.
fn both(github: Option<&str>, gitlab: Option<&str>) -> ForgeIssueList {
    let mut held = list(Vec::new());
    for (forge, path, viewer) in [
        (Forge::Github, "acme/api", github),
        (Forge::Gitlab, "acme/web", gitlab),
    ] {
        let mut next = repository(forge, path);
        next.viewer = viewer.map(str::to_owned);
        held.repositories.push(next);
    }
    held
}

/// What a search as `mia` found in both.
fn found() -> ForgeIssueList {
    ForgeIssueList {
        rows: vec![row(private("mia"), "a"), row(lab("mia"), "b")],
        ..both(Some("mia"), Some("mia"))
    }
}

/// A model that listed both repositories as `mia` and found an issue in each.
fn searched() -> IssuesModel {
    let mut model = listing(vec![both(Some("mia"), Some("mia"))]);
    model.set_search("done");
    model.forges.begin_search(&[env(1)]);
    model.forges.take_hits(env(1), Ok(found()));
    assert_eq!(model.forges.rows().len(), 2);
    model
}

#[test]
fn a_sign_out_retires_its_repository_at_once_whatever_else_is_being_read() {
    let out = [
        (
            both(None, Some("mia")),
            Forge::Github,
            "acme/api",
            SourceProblem::GhNotAuthenticated,
            (Forge::Gitlab, "gitlab.com/acme/web"),
            "Lab",
        ),
        (
            both(Some("mia"), None),
            Forge::Gitlab,
            "gitlab.com/acme/web",
            SourceProblem::GlabNotAuthenticated {
                host: "gitlab.com".to_owned(),
            },
            (Forge::Github, "acme/api"),
            "Private",
        ),
    ];
    for (mut list, forge, repo, problem, (other, read), kept) in out {
        let mut model = searched();
        list.sources = vec![
            source(forge, Some(repo), false, Some(problem)),
            source(other, Some(read), true, None),
        ];

        assert!(answer(&mut model, 1, list));
        assert_eq!(titles(&model), [kept]);

        model.forges.take_hits(env(1), Ok(found()));
        assert_eq!(titles(&model), [kept], "a late reply adds nothing back");
    }
}

#[test]
fn a_repository_whose_sign_in_is_not_known_keeps_what_was_found() {
    let unknown = [
        (true, None),
        (false, Some(SourceProblem::GhRateLimited)),
        (false, Some(SourceProblem::GhFailed)),
    ];
    for (refreshing, failure) in unknown {
        let mut model = searched();
        let mut later = both(None, Some("mia"));
        later.sources = vec![source(Forge::Github, Some("acme/api"), refreshing, failure)];

        answer(&mut model, 1, later);
        model.forges.take_hits(env(1), Ok(found()));

        assert_eq!(model.forges.rows().len(), 2);
    }
}

#[test]
fn a_repository_is_gone_once_nothing_is_left_to_name_or_read() {
    let mut only_lab = both(Some("mia"), Some("mia"));
    only_lab.repositories.remove(0);
    let unnamed = |refreshing, failure| source(Forge::Github, None, refreshing, failure);
    let cases = [
        (Vec::new(), 1),
        (vec![unnamed(true, None)], 2),
        (vec![unnamed(false, Some(SourceProblem::GhFailed))], 2),
        (
            vec![unnamed(false, Some(SourceProblem::GhNotAuthenticated))],
            1,
        ),
    ];
    for (sources, left) in cases {
        let mut model = searched();
        let mut later = only_lab.clone();
        later.sources = sources;

        answer(&mut model, 1, later.clone());
        model.forges.take_hits(env(1), Ok(found()));

        assert_eq!(model.forges.rows().len(), left, "{:?}", later.sources);
    }
}

/// The person `id`.
fn person(id: &str) -> Person {
    Person {
        id: id.to_owned(),
        name: id.to_owned(),
    }
}

/// `acme/api#1` of day `day`, titled `title`, as `viewer` of Project `project`
/// sees it with `assignees`.
fn seen(
    (viewer, project): (&str, u128),
    (title, day): (&str, u8),
    assignees: &[&str],
) -> TrackerIssue {
    let mut issue = github("acme/api", 1, day);
    title.clone_into(&mut issue.title);
    issue.viewer = Some(viewer.to_owned());
    issue.takers = vec![project_id(project)];
    let chosen = assignees.iter().find(|id| **id == viewer);
    issue.assignee = chosen.or_else(|| assignees.first()).map(|id| person(id));
    issue
}

/// What Mia's Environment answers to a save that left `assignees`.
fn answered(title: &str, day: u8, assignees: &[&str]) -> ForgeIssueDetail {
    let mut held = detail(seen(("mia", 1), (title, day), assignees), "node-1", "");
    held.assignees = assignees.iter().map(|id| person(id)).collect();
    held
}

/// The list of the one row `issue`, its repository read as the issue was.
fn lists(issue: TrackerIssue) -> ForgeIssueList {
    let viewer = issue.viewer.clone();
    let mut held = list(vec![row(issue, "node-1")]);
    held.repositories[0].viewer = viewer;
    held
}

/// Jo on this Machine and Mia on the other, both holding Mia's issue, which
/// Mia's listing wins while only she has it.
fn two_listings() -> IssuesModel {
    let copy = |who| lists(seen(who, ("Old", 1), &["mia"]));
    let mut model = listing(vec![copy(("jo", 2)), copy(("mia", 1))]);
    model.assignee = AssigneeFilter::Me;
    assert_eq!(chosen(&model).0, 2);
    model
}

/// The chosen copy's Environment, viewer, Projects and assignee.
fn chosen(model: &IssuesModel) -> (u128, String, Vec<u128>, String) {
    let row = &model.forges.rows()[0];
    let n = (1..=2)
        .find(|n| env(*n) == row.env)
        .expect("one of the two");
    let projects = (1..=2)
        .filter(|n| row.issue.takers.contains(&project_id(*n)))
        .collect();
    let assignee = row.issue.assignee.as_ref().map(|person| person.id.clone());
    (
        n,
        row.issue.viewer.clone().unwrap_or_default(),
        projects,
        assignee.unwrap_or_default(),
    )
}

#[test]
fn a_saved_title_changes_each_copy_and_nothing_about_who_listed_it() {
    let mut model = two_listings();

    model
        .forges
        .take_saved(env(2), &answered("New", 3, &["mia"]));

    assert_eq!(titles(&model), ["New"]);
    assert_eq!(
        chosen(&model),
        (2, "mia".to_owned(), vec![1], "mia".to_owned())
    );
    let newest = lists(seen(("jo", 2), ("New", 3), &["mia"]));
    answer(&mut model, 1, newest);
    assert_eq!(
        chosen(&model),
        (2, "mia".to_owned(), vec![1], "mia".to_owned())
    );
}

#[test]
fn a_saved_assignment_is_chosen_anew_for_each_listings_viewer() {
    let mut model = two_listings();
    let jo = |assignee: &str| (1, "jo".to_owned(), vec![2], assignee.to_owned());

    model
        .forges
        .take_saved(env(2), &answered("Old", 3, &["jo"]));
    assert_eq!(chosen(&model), jo("jo"));

    model
        .forges
        .take_saved(env(2), &answered("Old", 4, &["mia", "jo"]));
    assert_eq!(chosen(&model), jo("jo"), "both are mine, this Machine wins");

    let reopened = ForgeRef {
        url: github("acme/api", 1, 1).url,
        id: Some("node-1".to_owned()),
    };
    let row = model.forges.row_of(&reopened).expect("listed");
    assert_eq!((row.env, row.issue.viewer.as_deref()), (env(1), Some("jo")));
    assert_eq!(model.forges.candidates(&reopened)[0], env(1));
}

#[test]
fn a_write_nobody_vouches_for_any_more_never_enters_the_list() {
    let mine = list(Vec::new());
    let mut signed_out = mine.clone();
    signed_out.repositories = vec![repository(Forge::Github, "acme/api")];
    signed_out.sources = vec![source(
        Forge::Github,
        Some("acme/api"),
        false,
        Some(SourceProblem::GhNotAuthenticated),
    )];
    let mut another = signed_out.clone();
    another.repositories[0].viewer = Some("bo".to_owned());
    another.sources = Vec::new();
    for later in [signed_out, another] {
        let held = lists(seen(("mia", 1), ("Old", 1), &[]));
        let mut model = listing(vec![held]);
        model.forges.take_saved(env(1), &answered("Kept", 2, &[]));
        answer(&mut model, 1, later.clone());

        model.forges.take_saved(env(1), &answered("Late", 3, &[]));
        assert_eq!(model.forges.rows().len(), 0);

        answer(&mut model, 1, later);
        assert_eq!(model.forges.rows().len(), 0, "nor after the next poll");
    }
}

#[test]
fn an_environment_still_naming_repositories_is_searched_again_as_they_are_named() {
    let naming = |mut list: ForgeIssueList| {
        list.sources = vec![source(Forge::Gitlab, None, true, None)];
        list
    };
    let mut model = listing(vec![naming(list(Vec::new()))]);
    assert_eq!(model.forges.searchable(|_| false), [env(1)]);

    let one = list(vec![row(github("acme/api", 1, 1), "a")]);
    assert!(answer(&mut model, 1, naming(one.clone())), "one was named");
    assert!(!answer(&mut model, 1, naming(one.clone())), "nothing new");
    let mut renamed = naming(one);
    renamed.rows[0].issue.title = "Edited".to_owned();
    assert!(
        !answer(&mut model, 1, renamed.clone()),
        "only a row changed"
    );

    renamed
        .repositories
        .push(repository(Forge::Gitlab, "acme/web"));
    renamed.sources = Vec::new();
    assert!(answer(&mut model, 1, renamed));
    assert_eq!(model.forges.searchable(|_| false), []);
}

#[test]
fn another_projects_unnamed_source_keeps_nothing() {
    for (refreshing, failure) in [(true, None), (false, Some(SourceProblem::GhFailed))] {
        let mut model = searched();
        let mut later = both(Some("mia"), Some("mia"));
        later.repositories.remove(0);
        let mut theirs = source(Forge::Gitlab, None, refreshing, failure);
        theirs.source = TrackerSource::Gitlab {
            project: project_id(2),
            repo: None,
        };
        later.sources = vec![theirs];

        assert!(answer(&mut model, 1, later));
        model.forges.take_hits(env(1), Ok(found()));

        assert_eq!(titles(&model), ["Lab"]);
    }
}

#[test]
fn a_search_that_names_another_user_reads_the_list_once() {
    let mut signed_out = both(None, Some("mia"));
    let problem = Some(SourceProblem::GhNotAuthenticated);
    signed_out.sources = vec![source(Forge::Github, Some("acme/api"), false, problem)];
    for theirs in [both(Some("bo"), Some("mia")), signed_out] {
        let mut model = searched();
        let mine = both(Some("mia"), Some("mia"));
        assert!(!model.forges.take_hits(env(1), Ok(mine)));

        assert!(model.forges.take_hits(env(1), Ok(theirs.clone())));
        assert!(!model.forges.take_hits(env(1), Ok(theirs)));
    }
}

#[test]
fn an_older_search_never_brings_back_the_user_the_list_replaced() {
    let mut model = searched();
    answer(&mut model, 1, both(Some("bo"), Some("mia")));

    assert!(model.forges.take_hits(env(1), Ok(found())));

    assert_eq!(titles(&model), ["Lab"]);
    assert!(!model.forges.take_hits(env(1), Ok(found())));
}
