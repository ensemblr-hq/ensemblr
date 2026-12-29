use std::collections::BTreeSet;

use ensemblr_core::ProjectId;
use ensemblr_core::forge::{Forge, ForgeRepo};
use ensemblr_core::integrations::{IssueState, Person};

use super::{Lists, MOST_ROWS, bounded};
use crate::integrations::forge_issues::index::{Index, Repository};
use crate::integrations::forge_issues::refresh::Snapshot;
use crate::integrations::forge_issues::rows::Issue;

/// The login every list here is read as.
const VIEWER: &str = "a-user-with-a-long-login-name";

/// `count` repositories of `forge` with long names, each read by `projects`
/// Projects.
fn repositories(forge: Forge, count: u128, projects: u128) -> Index {
    let host = match forge {
        Forge::Github => "github.com",
        Forge::Gitlab => "gitlab.com",
    };
    Index::new((0..count * projects).map(|n| {
        let path = format!(
            "an-organisation-with-a-long-name/repository-number-{:04}",
            n % count
        );
        let repo = ForgeRepo::new(forge, host, &path);
        (ProjectId::from_uuid(uuid::Uuid::from_u128(n + 1)), repo)
    }))
}

/// Issue `number` of `repository`, its title `title` and updated at `second`
/// seconds past a fixed hour, given to twenty people.
fn issue(repository: &Repository, number: u64, title: &str, second: usize) -> Issue {
    Issue {
        number,
        id: Some(format!("I_kwDODKw3uc8AAAABtjRu{number}")),
        title: title.to_owned(),
        url: format!("{}/issues/{number}", repository.repo.web_url),
        updated_at: format!("2026-12-29T{:02}:{:02}:00Z", second / 60, second % 60),
        state: IssueState::Open,
        assignees: (0..20)
            .map(|n| Person {
                id: format!("{VIEWER}-{n}"),
                name: format!("A Person With A Long Name {n}"),
            })
            .collect(),
    }
}

#[test]
fn a_hundred_full_repositories_stay_well_under_the_frame_limit() {
    let index = repositories(Forge::Github, 100, 1);
    let lists = Lists::default();
    let title = "ä".repeat(256);
    for repository in index.repositories() {
        lists.checked(&repository.id(), &Ok(VIEWER.to_owned()));
        let issues = (1..=100)
            .map(|number| issue(repository, number, &title, 0))
            .collect();
        lists.apply(repository, VIEWER, 0, Ok((issues, false)));
    }

    let list = lists.compose(&Snapshot {
        index,
        ..Snapshot::default()
    });

    assert_eq!(list.rows.len(), MOST_ROWS);
    assert_eq!(list.cut.len(), 20, "the repositories that lost rows");
    let size = serde_json::to_vec(&list).unwrap().len();
    assert!(size < 13 * 1024 * 1024, "{size}");
}

/// A search over many GitLab projects, each with its hundred hits and the one
/// the number names, keeps the newest that fit the frame and marks every
/// repository it left a hit of out.
#[test]
fn many_long_search_hits_keep_the_newest_that_fit_a_frame() {
    let index = repositories(Forge::Gitlab, 80, 30);
    let title = "a long title ".repeat(20);
    let mut rows = Vec::new();
    for (place, repository) in index.repositories().iter().enumerate() {
        for number in 1..=101 {
            let second = if place < 40 { 1 } else { 2 };
            rows.push(issue(repository, number, &title, second).row(repository, VIEWER));
        }
    }
    let found = rows.len();
    let mut cut = BTreeSet::new();

    bounded(&mut rows, &mut cut);

    assert!(rows.len() < found.min(MOST_ROWS), "{}", rows.len());
    let kept = |id: &str| {
        let held = rows.iter().filter_map(|row| row.issue.container.as_ref());
        held.filter(|container| container.id == id).count()
    };
    let short: BTreeSet<_> = index
        .repositories()
        .iter()
        .map(Repository::id)
        .filter(|id| kept(id) < 101)
        .collect();
    assert_eq!(cut, short, "every repository that lost a hit is named");
    let newest = rows
        .iter()
        .filter(|row| row.issue.updated_at.ends_with("02:00Z"));
    assert_eq!(newest.count(), 40 * 101, "every newer hit stays");
    let size = serde_json::to_vec(&rows).unwrap().len();
    assert!(size <= 12 * 1024 * 1024, "{size}");
}
