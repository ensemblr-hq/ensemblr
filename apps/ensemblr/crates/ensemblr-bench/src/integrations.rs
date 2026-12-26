//! Phase 14's addition to the real-window bench: 500 cached Tracker
//! issues across three fake Linear accounts and ten fake GitHub
//! repositories. The existing 30-second Board step judges them with the
//! normal frame budgets. Both services stay local and every extra Project
//! has no Workspace or Session, so ADR 0108's 50-agent load is unchanged.

use std::fs;
use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};

use ensemblr_client::Client;
use ensemblr_core::integrations::IssueSource;
use ensemblr_core::product::Product;
use ensemblr_linear::fake::{FakeLinear, Issue, Organization, Team};

use crate::BenchError;
use crate::setup;

const LINEAR_ACCOUNTS: usize = 3;
const LINEAR_ISSUES_PER_ACCOUNT: usize = 100;
const REPOSITORIES: usize = 10;
const ISSUES_PER_REPOSITORY: usize = 20;
const EXPECTED_LINEAR: usize = LINEAR_ACCOUNTS * LINEAR_ISSUES_PER_ACCOUNT;
const EXPECTED_GITHUB: usize = REPOSITORIES * ISSUES_PER_REPOSITORY;
const EXPECTED: usize = EXPECTED_LINEAR + EXPECTED_GITHUB;

/// The fake Linear and the three organizations the measured daemon signs
/// in to. Keeping this value alive keeps the server alive through the
/// daemon's measured restart.
#[derive(Debug)]
pub(crate) struct Fixture {
    fake: FakeLinear,
    organizations: Vec<String>,
}

impl Fixture {
    /// Starts and seeds the fake Linear.
    pub(crate) async fn start() -> Result<Self, BenchError> {
        let fake = FakeLinear::start()
            .await
            .map_err(|error| BenchError::Setup(format!("starting fake Linear: {error}")))?;
        let organizations: Vec<String> = (0..LINEAR_ACCOUNTS)
            .map(|index| format!("bench-org-{}", index + 1))
            .collect();
        for (index, id) in organizations.iter().enumerate() {
            fake.seed(organization(index, id));
        }
        Ok(Self {
            fake,
            organizations,
        })
    }

    /// The variables that point a fake-Harness daemon at this server.
    pub(crate) fn variables(&self) -> Vec<(String, String)> {
        let environment = Product::built().channel.spec().environment;
        let endpoints = self.fake.endpoints();
        let base = endpoints
            .authorize
            .trim_end_matches("/oauth/authorize")
            .to_owned();
        let client = endpoints.client_id.unwrap_or_default();
        vec![
            (environment.fake_linear.to_owned(), base),
            (environment.fake_linear_client.to_owned(), client),
        ]
    }

    /// Signs the measured daemon into each organization through the same
    /// PKCE path as a user, with the fake playing the browser.
    pub(crate) async fn sign_in(&self, client: &Client) -> Result<(), BenchError> {
        for organization in &self.organizations {
            self.fake.sign_in_to(organization);
            let started = client.linear_sign_in().await.map_err(|error| {
                BenchError::Setup(format!("starting fake Linear sign-in: {error}"))
            })?;
            let (signed, browsed) = tokio::join!(
                client.await_linear_sign_in(started.attempt),
                self.fake.browse(&started.url)
            );
            let status = browsed.map_err(|error| {
                BenchError::Setup(format!("browsing fake Linear sign-in: {error}"))
            })?;
            if status != 200 {
                return Err(BenchError::Setup(format!(
                    "fake Linear callback answered {status}, expected 200"
                )));
            }
            signed.map_err(|error| {
                BenchError::Setup(format!("finishing fake Linear sign-in: {error}"))
            })?;
        }
        Ok(())
    }
}

fn organization(index: usize, id: &str) -> Organization {
    let number = index + 1;
    let team = format!("bench-team-{number}");
    let key = format!("B{number}");
    let issues = (1..=LINEAR_ISSUES_PER_ACCOUNT)
        .map(|issue| Issue {
            id: format!("bench-linear-{number}-{issue}"),
            identifier: format!("{key}-{issue}"),
            team_id: team.clone(),
            title: format!("Cached Linear issue {issue} in account {number}"),
            state_type: "unstarted".to_owned(),
            state_name: None,
            project: None,
            priority: u8::try_from(issue % 5).unwrap_or_default(),
            updated_at: format!("2026-10-27T08:{:02}:00.000Z", issue % 60),
        })
        .collect();
    Organization {
        id: id.to_owned(),
        name: format!("Bench {number}"),
        url_key: format!("bench-{number}"),
        viewer: (
            format!("bench-viewer-{number}"),
            format!("Bench viewer {number}"),
        ),
        teams: vec![Team {
            id: team,
            key,
            name: format!("Bench team {number}"),
        }],
        issues,
    }
}

/// `gh`'s phase 14 surface. It derives deterministic issues from the
/// `--repo bench/pN` argument and never reaches GitHub.
const GH: &str = r#"#!/bin/sh
if [ "$1 $2" = "api user" ]; then echo bench; exit 0; fi
if [ "$1 $2" = "issue list" ]; then
  repo=""
  while [ "$#" -gt 0 ]; do
    if [ "$1" = "--repo" ]; then repo="$2"; shift 2; continue; fi
    shift
  done
  prefix=${repo##*/}
  printf '['
  n=1
  while [ "$n" -le 20 ]; do
    [ "$n" -eq 1 ] || printf ','
    printf '{"number":%s,"title":"Cached issue %s in %s","url":"https://github.com/%s/issues/%s","labels":[],"updatedAt":"2026-10-27T09:%02d:00Z","author":{"login":"bench"}}' "$n" "$n" "$prefix" "$repo" "$n" "$((n % 60))"
    n=$((n + 1))
  done
  printf ']\n'
  exit 0
fi
exit 2
"#;

/// Adds the cached Backlog fixture before the load starts.
pub(crate) async fn seed_if_app(
    app: bool,
    client: &Client,
    load_repositories: &[PathBuf],
    root: &Path,
) -> Result<(), BenchError> {
    if !app {
        return Ok(());
    }
    install_gh(root)?;
    let repositories = repositories(load_repositories, root).await?;
    for (index, repository) in repositories.iter().enumerate() {
        let remote = format!("https://github.com/bench/p{index}.git");
        let _removed = setup::git(repository, &["remote", "remove", "origin"]).await;
        setup::git(repository, &["remote", "add", "origin", &remote]).await?;
        client
            .add_project(repository.clone())
            .await
            .map_err(|error| BenchError::Setup(format!("adding a Backlog Project: {error}")))?;
    }
    client
        .refresh_trackers(true)
        .await
        .map_err(|error| BenchError::Setup(format!("refreshing the Backlog fixture: {error}")))?;
    let feed = client
        .subscribe_trackers()
        .await
        .map_err(|error| BenchError::Setup(format!("reading the Backlog fixture: {error}")))?;
    let linear = feed
        .issues()
        .iter()
        .filter(|issue| issue.key.source() == IssueSource::Linear)
        .count();
    let github = feed
        .issues()
        .iter()
        .filter(|issue| issue.key.source() == IssueSource::Github)
        .count();
    if (linear, github) != (EXPECTED_LINEAR, EXPECTED_GITHUB) {
        return Err(BenchError::Setup(format!(
            "the Backlog fixture has {linear} Linear and {github} GitHub issues, expected {EXPECTED_LINEAR} and {EXPECTED_GITHUB} ({EXPECTED} total)"
        )));
    }
    Ok(())
}

fn install_gh(root: &Path) -> Result<(), BenchError> {
    let path = root.join("bin/gh");
    fs::write(&path, GH).map_err(|error| setup::setup_failed("the Backlog's gh", &error))?;
    fs::set_permissions(&path, fs::Permissions::from_mode(0o755))
        .map_err(|error| setup::setup_failed("the Backlog's gh", &error))
}

async fn repositories(existing: &[PathBuf], root: &Path) -> Result<Vec<PathBuf>, BenchError> {
    let mut repositories = existing.to_vec();
    for index in repositories.len()..REPOSITORIES {
        let repository = root.join("src").join(format!("tracker-p{index}"));
        fs::create_dir_all(&repository)
            .map_err(|error| setup::setup_failed("a Backlog repository", &error))?;
        fs::write(repository.join("README.md"), "# Tracker fixture\n")
            .map_err(|error| setup::setup_failed("a Backlog repository", &error))?;
        setup::git(
            &repository,
            &["init", "--quiet", "--initial-branch", "main"],
        )
        .await?;
        setup::git(&repository, &["add", "README.md"]).await?;
        setup::git(&repository, &["commit", "--quiet", "-m", "fixture"]).await?;
        repositories.push(repository);
    }
    Ok(repositories)
}

#[cfg(test)]
mod tests {
    use super::{
        EXPECTED, EXPECTED_GITHUB, EXPECTED_LINEAR, GH, ISSUES_PER_REPOSITORY, LINEAR_ACCOUNTS,
        LINEAR_ISSUES_PER_ACCOUNT, REPOSITORIES, organization,
    };

    #[test]
    fn the_fixture_is_500_issues_from_three_accounts_and_ten_repositories() {
        assert_eq!(LINEAR_ACCOUNTS * LINEAR_ISSUES_PER_ACCOUNT, EXPECTED_LINEAR);
        assert_eq!(REPOSITORIES * ISSUES_PER_REPOSITORY, EXPECTED_GITHUB);
        assert_eq!(EXPECTED_LINEAR + EXPECTED_GITHUB, EXPECTED);
        assert_eq!(EXPECTED, 500);
        assert_eq!(
            organization(0, "org").issues.len(),
            LINEAR_ISSUES_PER_ACCOUNT
        );
        assert!(GH.contains("issue list"));
        assert!(GH.contains("while [ \"$n\" -le 20 ]"));
    }
}
