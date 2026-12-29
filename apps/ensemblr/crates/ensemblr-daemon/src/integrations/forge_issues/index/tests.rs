//! The repository index: grouping, what it takes and what it refuses.

use std::path::Path;

use ensemblr_core::forge::{Forge, ForgeRepo};
use ensemblr_core::integrations::TrackerKey;
use ensemblr_core::layers::PersonalSettings;
use ensemblr_core::{Project, ProjectId, ProjectName};

use super::Index;
use crate::control::ops::workspace::tests::open_harnessless;
use crate::git::read::tests::git;
use crate::integrations::forge_issues::refresh::named;
use crate::shared::Shared;
use crate::state::ProjectEntry;
use crate::state::lock;
use crate::store::ProjectPlace;

/// The Project numbered `n`.
fn project(n: u128) -> ProjectId {
    ProjectId::from_uuid(uuid::Uuid::from_u128(n))
}

/// Two clones of one GitHub repository and a GitLab one in a subgroup.
fn index() -> Index {
    let github = |path| ForgeRepo::new(Forge::Github, "github.com", path);
    Index::new([
        (project(2), github("Acme/Widgets")),
        (project(1), github("acme/widgets")),
        (
            project(3),
            ForgeRepo::new(Forge::Gitlab, "git.example.test", "acme/tools/api"),
        ),
    ])
}

#[test]
fn clones_of_one_repository_are_one_with_all_their_projects() {
    let index = index();

    let ids: Vec<_> = index
        .repositories()
        .iter()
        .map(super::Repository::id)
        .collect();
    assert_eq!(
        ids,
        ["git.example.test/acme/tools/api", "github.com/acme/widgets"]
    );
    let widgets = index.repository("GITHUB.com/Acme/Widgets").unwrap();
    assert_eq!(widgets.projects, [project(1), project(2)]);
    let listed = index.repositories()[0].listed(None);
    assert_eq!(listed.forge, Forge::Gitlab);
    let container = listed.container;
    assert_eq!(
        (container.key.as_str(), container.name.as_str()),
        ("acme/tools/api", "api")
    );
}

#[test]
fn a_github_repository_off_github_com_is_left_out() {
    let enterprise = ForgeRepo::new(Forge::Github, "github.example.test", "acme/widgets");

    let index = Index::new([(project(1), enterprise)]);

    assert_eq!(index.repositories(), []);
    let page = "https://github.example.test/acme/widgets/issues/1";
    assert!(index.issue(page).is_none());
}

#[test]
fn an_issue_key_finds_the_projects_on_its_repository() {
    let index = index();
    let github = |repo: &str| TrackerKey::Github {
        repo: repo.to_owned(),
        number: 42,
    };
    let gitlab = |repo: &str| TrackerKey::Gitlab {
        repo: repo.to_owned(),
        iid: 42,
    };

    assert_eq!(
        index.takers(&github("ACME/widgets")),
        [project(1), project(2)]
    );
    assert_eq!(
        index.takers(&gitlab("git.example.test/acme/tools/api")),
        [project(3)]
    );
    assert_eq!(index.takers(&github("acme/other")), []);
    assert_eq!(index.takers(&gitlab("github.com/acme/widgets")), []);
}

#[test]
fn an_issue_page_of_a_known_repository_is_taken_in_each_of_its_forms() {
    let index = index();
    for url in [
        "https://github.com/acme/widgets/issues/42",
        "https://GitHub.com/Acme/Widgets/issues/42",
        "https://git.example.test/acme/tools/api/-/issues/42",
        "https://git.example.test/acme/tools/api/-/work_items/42",
        "https://git.example.test/acme/tools/api/issues/42",
    ] {
        assert_eq!(
            index.issue(url).map(|(_, number)| number),
            Some(42),
            "{url}"
        );
    }
}

#[test]
fn any_other_address_is_refused() {
    let index = index();
    for url in [
        "https://github.com/acme/other/issues/42",
        "https://github.com.example.test/acme/widgets/issues/42",
        "https://example.test/github.com/acme/widgets/issues/42",
        "https://user@github.com/acme/widgets/issues/42",
        "https://github.com@example.test/acme/widgets/issues/42",
        "https://github.com:443/acme/widgets/issues/42",
        "https://github.com\\@example.test/acme/widgets/issues/42",
        "http://github.com/acme/widgets/issues/42",
        "ssh://github.com/acme/widgets/issues/42",
        "https://github.com//acme/widgets/issues/42",
        "https://github.com/acme/widgets/issues/42/",
        "https://github.com/acme/widgets/issues/42?tab=1",
        "https://github.com/acme/widgets/issues/42#note",
        "https://github.com/acme/widgets/issues/042",
        "https://github.com/acme/widgets/issues/+42",
        "https://github.com/acme/widgets/issues/0",
        "https://github.com/acme%2Fwidgets/issues/42",
        "https://github.com/acme/other/../widgets/issues/42",
        "https://github.com/acme/widgets/pull/42",
        "https://github.com/acme/widgets/-/issues/42",
        "https://git.example.test/acme/tools/api/-/merge_requests/42",
        "-R https://github.com/acme/widgets/issues/42",
        "",
    ] {
        assert!(index.issue(url).is_none(), "{url}");
    }
}

/// Makes a checkout at `top/name` with `origin` when given, and records it in
/// `shared` as the Project numbered `n`.
fn add(shared: &Shared, top: &Path, n: u128, name: &str, origin: Option<&str>) {
    let path = top.join(name);
    git(top, &["init", "--quiet", name]);
    if let Some(origin) = origin {
        git(&path, &["remote", "add", "origin", origin]);
    }
    shared.state.records_mut().projects.insert(
        project(n),
        ProjectEntry {
            project: Project {
                id: project(n),
                name: ProjectName::new(name).unwrap(),
                remote: None,
            },
            place: ProjectPlace {
                path,
                slug: name.to_owned(),
                cloned: false,
            },
            personal: PersonalSettings::default(),
        },
    );
}

#[tokio::test]
async fn every_projects_remote_is_read() {
    let temp = tempfile::tempdir().unwrap();
    let shared = open_harnessless(temp.path());
    let top = temp.path();
    add(
        &shared,
        top,
        1,
        "web",
        Some("https://github.com/acme/widgets.git"),
    );
    add(
        &shared,
        top,
        2,
        "ssh",
        Some("git@github.com:acme/widgets.git"),
    );
    add(
        &shared,
        top,
        3,
        "lab",
        Some("https://gitlab.com/acme/tools/api.git"),
    );
    add(&shared, top, 4, "alone", None);

    let page = "https://github.com/acme/renamed/issues/7";
    lock(&shared.integrations.forge_issues.aliases).insert(
        "https://github.com/acme/renamed".to_owned(),
        "github.com/acme/widgets".to_owned(),
    );

    let index = named(&shared, |_| false).await;
    assert!(
        index.issue(page).is_some(),
        "a fresh naming takes the alias"
    );
    let index = named(&shared, |_| false).await;
    assert!(index.issue(page).is_some(), "so does a held one");

    let found: Vec<_> = index
        .repositories()
        .iter()
        .map(|repository| (repository.id(), repository.projects.clone()))
        .collect();
    assert_eq!(
        found,
        [
            (
                "github.com/acme/widgets".to_owned(),
                vec![project(1), project(2)]
            ),
            ("gitlab.com/acme/tools/api".to_owned(), vec![project(3)]),
        ]
    );
}
