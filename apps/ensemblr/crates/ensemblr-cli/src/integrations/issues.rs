//! Builder C: `ensemblr issues`, the Backlog's Tracker issues: with
//! `--refresh` every source is asked again first; a source that failed
//! says so on stderr, its cached issues still listed.

use std::fmt::Write as _;

use clap::Args;
use ensemblr_client::Client;
use ensemblr_client::integrations::{SourceFreshness, SourceProblem, TrackerSource};
use ensemblr_core::integrations::{TrackerIssue, TrackerKey};
use serde::Serialize;

use crate::render::visible;
use crate::{CliError, json, out};

/// `ensemblr issues`' options.
#[derive(Debug, Args)]
pub(crate) struct IssuesArgs {
    /// Ask every source again first.
    #[arg(long)]
    refresh: bool,
    /// Print JSON.
    #[arg(long)]
    json: bool,
}

/// What `--json` prints.
#[derive(Serialize)]
struct Listed<'a> {
    issues: &'a [TrackerIssue],
    freshness: &'a [SourceFreshness],
}

/// Lists them.
pub(super) async fn run(client: &Client, args: IssuesArgs) -> Result<(), CliError> {
    if args.refresh {
        client.refresh_trackers(true).await?;
    }
    let feed = client.subscribe_trackers().await?;
    let (issues, freshness) = (feed.issues(), feed.freshness());
    if args.json {
        return out(&json::pretty(&Listed { issues, freshness })?);
    }
    for line in failures(freshness) {
        eprintln!("ensemblr: {line}");
    }
    out(&table(issues))
}

/// The issues, one a line: identifier, where it is from, title.
fn table(issues: &[TrackerIssue]) -> String {
    if issues.is_empty() {
        return "The Backlog has no issues.\n".to_owned();
    }
    issues.iter().fold(String::new(), |mut text, issue| {
        let from = issue.container.as_ref().map_or_else(
            || match &issue.key {
                TrackerKey::Github { repo, .. } | TrackerKey::Gitlab { repo, .. } => repo.clone(),
                TrackerKey::Kaneo { organization, .. } => format!("Kaneo {organization}"),
                TrackerKey::Linear { .. } => String::new(),
            },
            |team| team.key.clone(),
        );
        let _infallible = writeln!(
            text,
            "{}  {}  {}",
            visible(&issue.identifier),
            visible(&from),
            visible(&issue.title)
        );
        text
    })
}

/// Returns a diagnostic line for each failed source in `freshness`.
fn failures(freshness: &[SourceFreshness]) -> Vec<String> {
    freshness
        .iter()
        .filter_map(|source| {
            let problem = source.failure.as_ref()?;
            let what = match &source.source {
                TrackerSource::Github { repo, project }
                | TrackerSource::Gitlab { repo, project } => {
                    repo.clone().unwrap_or_else(|| format!("Project {project}"))
                }
                TrackerSource::Kaneo { account } => format!("Kaneo account {account}"),
                TrackerSource::Linear { account } => format!("Linear account {account}"),
            };
            Some(format!("{what} couldn't be read: {}", said(problem)))
        })
        .collect()
}

/// Returns an English diagnostic and recovery command for `problem`.
fn said(problem: &SourceProblem) -> String {
    match problem {
        SourceProblem::GhMissing => "gh isn't installed",
        SourceProblem::GlabMissing => "glab isn't installed",
        SourceProblem::GhNotAuthenticated => "gh isn't signed in (run `gh auth login`)",
        SourceProblem::GlabNotAuthenticated { host } => {
            return format!("glab isn't signed in (run `glab auth login --hostname {host}`)");
        }
        SourceProblem::GhRateLimited => "GitHub is limiting requests",
        SourceProblem::GlabRateLimited => "GitLab is limiting requests",
        SourceProblem::GhFailed => "gh failed",
        SourceProblem::GlabFailed => "glab failed",
        SourceProblem::Kaneo { .. } => "Kaneo did not answer",
        SourceProblem::Linear { .. } => "Linear didn't answer",
    }
    .to_owned()
}

#[cfg(test)]
mod tests {
    use ensemblr_client::integrations::{SourceFreshness, SourceProblem, TrackerSource};
    use ensemblr_core::integrations::{IssueState, TrackerIssue, TrackerKey};

    use super::{failures, table};

    /// Checks issue-list output and failed-source notices; takes no inputs and returns nothing.
    #[test]
    fn issues_list_one_a_line_and_a_failed_source_says_why() {
        let issue = TrackerIssue {
            key: TrackerKey::Github {
                repo: "o/r".to_owned(),
                number: 4,
            },
            identifier: "#4".to_owned(),
            title: "Fix it".to_owned(),
            url: "https://github.com/o/r/issues/4".to_owned(),
            container: None,
            project_name: None,
            priority: 0,
            state: IssueState::Open,
            state_name: String::new(),
            assignee: None,
            viewer: None,
            owner: None,
            account: None,
            takers: Vec::new(),
            updated_at: String::new(),
        };
        assert_eq!(table(&[issue]), "#4  o/r  Fix it\n");
        assert_eq!(table(&[]), "The Backlog has no issues.\n");
        let failed = SourceFreshness {
            source: TrackerSource::Github {
                project: "0192f2a0-7c1e-7d3a-9b4e-ffffffffffff".parse().unwrap(),
                repo: Some("o/r".to_owned()),
            },
            fetched_at: None,
            refreshing: false,
            failure: Some(SourceProblem::GhNotAuthenticated),
            failure_since: None,
        };
        assert_eq!(
            failures(&[failed]),
            ["o/r couldn't be read: gh isn't signed in (run `gh auth login`)"]
        );
    }

    /// Verifies Kaneo rows remain identifiable without container metadata.
    #[test]
    fn a_kaneo_source_names_its_organization() {
        let issue = TrackerIssue {
            key: TrackerKey::Kaneo {
                organization: ensemblr_core::integrations::KaneoOrganizationId::new("org"),
                key: "KAN-1".into(),
            },
            identifier: "KAN-1".into(),
            title: "Fix it".into(),
            url: "https://example.test/task/KAN-1".into(),
            container: None,
            project_name: None,
            priority: 0,
            state: IssueState::Unstarted,
            state_name: String::new(),
            assignee: None,
            viewer: None,
            owner: None,
            account: None,
            takers: Vec::new(),
            updated_at: String::new(),
        };
        assert_eq!(table(&[issue]), "KAN-1  Kaneo org  Fix it\n");
    }

    #[test]
    fn a_gitlab_source_names_glab() {
        let failed = SourceFreshness {
            source: TrackerSource::Gitlab {
                project: "0192f2a0-7c1e-7d3a-9b4e-ffffffffffff".parse().unwrap(),
                repo: Some("gitlab.com/g/p".to_owned()),
            },
            fetched_at: None,
            refreshing: false,
            failure: Some(SourceProblem::GlabNotAuthenticated {
                host: "gitlab.com".to_owned(),
            }),
            failure_since: None,
        };
        assert_eq!(
            failures(&[failed]),
            [
                "gitlab.com/g/p couldn't be read: glab isn't signed in (run `glab auth login --hostname gitlab.com`)"
            ]
        );
    }
}
