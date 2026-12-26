//! The wizard's GitHub side (phase 15 plan §1.6, §2.5): the owners with
//! their blocks, the repositories newest first, and Quick start making a
//! local repository with one empty commit and publishing it, or keeping it
//! local with a notice when publishing fails. `gh` is a fake that logs its
//! arguments.
#![expect(
    clippy::unwrap_used,
    reason = "the helpers outside #[test] functions fail the test on a broken fixture"
)]

use std::ffi::OsString;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;

use ensemblr_core::forge::Forge;
use ensemblr_core::paths::Places;
use ensemblr_daemon::Config;
use ensemblr_daemon::testing::InProcess;
use ensemblr_protocol::settings::{
    ForgeOwner, ForgeOwnerKind, ForgeVisibility, OwnerBlock, PublishProblem, SettingsNotice,
    SettingsRequest, SettingsResponse,
};
use ensemblr_protocol::{Failure, Notice, Request, Response};

/// A `gh` that answers the owners' and repositories' calls from fixtures,
/// logs every call to `log`, and fails `repo create` when `refuse` is
/// beside it.
const FAKE_GH: &str = r#"#!/bin/sh
here="$(dirname "$0")"
printf '%s\n' "$*" >> "$here/log"
case "$1 $2 $3" in
  "api user ") echo '{"login":"octocat","id":1}' ;;
  "api --paginate user/memberships/orgs")
    echo '[{"organization":{"login":"zeta-admins"},"role":"admin","state":"active"},
           {"organization":{"login":"Acme"},"role":"member","state":"active"},
           {"organization":{"login":"saml-corp"},"role":"member","state":"active"},
           {"organization":{"login":"invited"},"role":"member","state":"pending"}]' ;;
  "api orgs/Acme ") echo '{"login":"Acme","members_can_create_repositories":false}' ;;
  "api orgs/saml-corp ") echo 'gh: Resource protected by organization SAML enforcement (HTTP 403)' >&2; exit 1 ;;
  "api user/repos?affiliation=owner,collaborator,organization_member&sort=updated&per_page=100&page=1 ")
    printf '[{"full_name":"octocat/old","description":"","private":false,"updated_at":"2025-01-01T00:00:00Z"},
             {"full_name":"octocat/new","description":"Fresh","private":true,"updated_at":"2026-10-01T00:00:00Z"}'
    i=0
    while [ $i -lt 98 ]; do
      printf ',{"full_name":"Acme/filler-%s","description":null,"private":true,"updated_at":"2024-01-01T00:00:00Z"}' $i
      i=$((i + 1))
    done
    echo ']' ;;
  "api user/repos?affiliation=owner,collaborator,organization_member&sort=updated&per_page=100&page=2 ")
    echo '[{"full_name":"Acme/platform","description":"Org repo","private":true,"updated_at":"2026-11-01T00:00:00Z"}]' ;;
  "repo list Acme")
    echo '[{"nameWithOwner":"Acme/platform","description":"Org repo","isPrivate":true,"updatedAt":"2026-11-01T00:00:00Z"}]' ;;
  "repo create "*)
    if [ -f "$here/refuse" ]; then echo 'HTTP 422: name already exists' >&2; exit 1; fi
    exit 0 ;;
  *) echo "fake gh: $*" >&2; exit 2 ;;
esac
"#;

/// Git with an identity and no user config.
const GIT_ENV: [(&str, &str); 6] = [
    ("GIT_CONFIG_GLOBAL", "/dev/null"),
    ("GIT_CONFIG_NOSYSTEM", "1"),
    ("GIT_AUTHOR_NAME", "Ensemblr Tests"),
    ("GIT_AUTHOR_EMAIL", "tests@ensemblr.invalid"),
    ("GIT_COMMITTER_NAME", "Ensemblr Tests"),
    ("GIT_COMMITTER_EMAIL", "tests@ensemblr.invalid"),
];

/// A daemon under `directory` running the fake `gh`, which it returns.
fn daemon(directory: &Path) -> (InProcess, PathBuf) {
    let bin = directory.join("bin");
    fs::create_dir_all(&bin).unwrap();
    let gh = bin.join("gh");
    fs::write(&gh, FAKE_GH).unwrap();
    fs::set_permissions(&gh, fs::Permissions::from_mode(0o755)).unwrap();
    let daemon = InProcess::open(Config {
        gh,
        harnesses: false,
        git_env: GIT_ENV
            .iter()
            .map(|(name, value)| (OsString::from(name), OsString::from(value)))
            .collect(),
        ..Config::new(Places::under(&directory.join("dirs"))).without_file_watching()
    })
    .unwrap();
    (daemon, bin)
}

async fn settings(
    daemon: &InProcess,
    request: SettingsRequest,
) -> Result<SettingsResponse, Failure> {
    match daemon.request(Request::Settings(request)).await? {
        Response::Settings(response) => Ok(response),
        other => panic!("{other:?}"),
    }
}

/// The request for GitHub's owners.
///
/// Takes nothing and returns it.
fn list_owners() -> SettingsRequest {
    SettingsRequest::ListForgeOwners {
        forge: Forge::Github,
        host: "github.com".to_owned(),
    }
}

/// The request for GitHub's repositories of `owner`, or all the user
/// reaches when `None`. Returns it.
fn list_repositories(owner: Option<&str>) -> SettingsRequest {
    SettingsRequest::ListForgeRepositories {
        forge: Forge::Github,
        host: "github.com".to_owned(),
        owner: owner.map(str::to_owned),
    }
}

#[tokio::test]
async fn the_owners_are_the_user_then_the_organizations_with_their_blocks() {
    let directory = tempfile::tempdir().unwrap();
    let (daemon, _) = daemon(directory.path());

    let answer = settings(&daemon, list_owners()).await.unwrap();

    let SettingsResponse::ForgeOwners { owners, last } = answer else {
        panic!("{answer:?}");
    };
    let owner = |login: &str, kind, blocked| ForgeOwner {
        name: login.to_owned(),
        path: login.to_owned(),
        kind,
        blocked,
    };
    assert_eq!(
        owners,
        [
            owner("octocat", ForgeOwnerKind::User, None),
            owner("Acme", ForgeOwnerKind::Group, Some(OwnerBlock::OwnersOnly)),
            owner(
                "saml-corp",
                ForgeOwnerKind::Group,
                Some(OwnerBlock::NoAccess)
            ),
            owner("zeta-admins", ForgeOwnerKind::Group, None),
        ]
    );
    assert_eq!(last, None);
    daemon.close();
}

#[tokio::test]
async fn the_repositories_include_the_organizations_newest_first() {
    let directory = tempfile::tempdir().unwrap();
    let (daemon, _) = daemon(directory.path());

    let answer = settings(&daemon, list_repositories(None)).await.unwrap();

    let SettingsResponse::ForgeRepositories { repositories } = answer else {
        panic!("{answer:?}");
    };
    let names: Vec<&str> = repositories
        .iter()
        .map(|repository| repository.path.as_str())
        .collect();
    assert_eq!(names.len(), 101, "both pages are read");
    assert_eq!(names[..3], ["Acme/platform", "octocat/new", "octocat/old"]);
    assert_eq!(repositories[1].visibility, ForgeVisibility::Private);
    assert_eq!(repositories[1].description.as_deref(), Some("Fresh"));
    assert_eq!(repositories[2].description, None);
    daemon.close();
}

#[tokio::test]
async fn an_owners_repositories_come_from_gh_repo_list() {
    let directory = tempfile::tempdir().unwrap();
    let (daemon, _) = daemon(directory.path());

    let answer = settings(&daemon, list_repositories(Some("Acme")))
        .await
        .unwrap();

    let SettingsResponse::ForgeRepositories { repositories } = answer else {
        panic!("{answer:?}");
    };
    assert_eq!(repositories.len(), 1);
    assert_eq!(repositories[0].path, "Acme/platform");
    daemon.close();
}

#[tokio::test]
async fn quick_start_makes_a_project_and_publishes_it() {
    let directory = tempfile::tempdir().unwrap();
    let (daemon, bin) = daemon(directory.path());
    let parent = directory.path().join("code");

    let answer = settings(
        &daemon,
        SettingsRequest::CreateProject {
            name: "fresh-app".to_owned(),
            parent: Some(parent.clone()),
            owner: Some("Acme".to_owned()),
            forge: None,
        },
    )
    .await
    .unwrap();
    let owners = settings(&daemon, list_owners()).await.unwrap();

    let SettingsResponse::ProjectCreated { project, notices } = answer else {
        panic!("{answer:?}");
    };
    assert_eq!(project.name.as_str(), "fresh-app");
    assert_eq!(notices, []);
    let commits = Command::new("git")
        .args(["-C"])
        .arg(parent.join("fresh-app"))
        .args(["rev-list", "--count", "HEAD"])
        .output()
        .unwrap();
    assert_eq!(String::from_utf8_lossy(&commits.stdout).trim(), "1");
    let branch = Command::new("git")
        .args(["-C"])
        .arg(parent.join("fresh-app"))
        .args(["branch", "--show-current"])
        .output()
        .unwrap();
    assert_eq!(String::from_utf8_lossy(&branch.stdout).trim(), "master");
    let log = fs::read_to_string(bin.join("log")).unwrap();
    assert!(
        log.contains("repo create Acme/fresh-app --private --source . --push"),
        "{log}"
    );
    assert!(matches!(
        owners,
        SettingsResponse::ForgeOwners { last: Some(last), .. } if last == "Acme"
    ));
    daemon.close();
}

#[tokio::test]
async fn quick_start_without_a_parent_uses_the_root_chosen_since_the_start() {
    let directory = tempfile::tempdir().unwrap();
    let (daemon, _) = daemon(directory.path());
    let root = directory.path().join("chosen");
    settings(&daemon, SettingsRequest::SetRoot { path: root.clone() })
        .await
        .unwrap();

    let answer = settings(
        &daemon,
        SettingsRequest::CreateProject {
            name: "moved".to_owned(),
            parent: None,
            owner: None,
            forge: None,
        },
    )
    .await
    .unwrap();

    assert!(
        matches!(answer, SettingsResponse::ProjectCreated { .. }),
        "{answer:?}"
    );
    assert!(root.join("repos/moved/.git").is_dir());
    daemon.close();
}

#[tokio::test]
async fn a_failed_publish_keeps_the_local_project_with_a_notice() {
    let directory = tempfile::tempdir().unwrap();
    let (daemon, bin) = daemon(directory.path());
    fs::write(bin.join("refuse"), "").unwrap();
    let parent = directory.path().join("code");
    fs::create_dir_all(parent.join("taken")).unwrap();

    let answer = settings(
        &daemon,
        SettingsRequest::CreateProject {
            name: "kept".to_owned(),
            parent: Some(parent.clone()),
            owner: Some("octocat".to_owned()),
            forge: None,
        },
    )
    .await
    .unwrap();
    let taken = settings(
        &daemon,
        SettingsRequest::CreateProject {
            name: "taken".to_owned(),
            parent: Some(parent.clone()),
            owner: None,
            forge: None,
        },
    )
    .await;
    let invalid = settings(
        &daemon,
        SettingsRequest::CreateProject {
            name: "no/slashes".to_owned(),
            parent: None,
            owner: None,
            forge: None,
        },
    )
    .await;

    let SettingsResponse::ProjectCreated { notices, .. } = answer else {
        panic!("{answer:?}");
    };
    assert_eq!(
        notices,
        [Notice::Settings(SettingsNotice::PublishSkipped {
            reason: PublishProblem::Failed
        })]
    );
    assert!(parent.join("kept/.git").is_dir());
    assert!(
        matches!(taken, Err(Failure::DestinationExists { .. })),
        "{taken:?}"
    );
    assert!(
        matches!(invalid, Err(Failure::InvalidName { .. })),
        "{invalid:?}"
    );
    daemon.close();
}
