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
        let from = issue.team.as_ref().map_or_else(
            || match &issue.key {
                TrackerKey::Github { repo, .. } | TrackerKey::Gitlab { repo, .. } => repo.clone(), // shortcut: phase 28 words this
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

/// A line for each source whose last refresh failed.
fn failures(freshness: &[SourceFreshness]) -> Vec<String> {
    freshness
        .iter()
        .filter_map(|source| {
            let problem = source.failure?;
            let what = match &source.source {
                TrackerSource::Github { repo, project }
                | TrackerSource::Gitlab { repo, project } => {
                    // shortcut: phase 28 words this
                    repo.clone().unwrap_or_else(|| format!("Project {project}"))
                }
                TrackerSource::Linear { account } => format!("Linear account {account}"),
            };
            Some(format!("{what} couldn't be read: {}", said(problem)))
        })
        .collect()
}

/// A source's problem, in English.
const fn said(problem: SourceProblem) -> &'static str {
    match problem {
        SourceProblem::GhMissing | SourceProblem::GlabMissing => "gh isn't installed", // shortcut: phase 28 words this
        SourceProblem::GhNotAuthenticated | SourceProblem::GlabNotAuthenticated => {
            "gh isn't signed in (run `gh auth login`)" // shortcut: phase 28 words this
        }
        SourceProblem::GhRateLimited | SourceProblem::GlabRateLimited => {
            "GitHub is limiting requests" // shortcut: phase 28 words this
        }
        SourceProblem::GhFailed | SourceProblem::GlabFailed => "gh failed", // shortcut: phase 28 words this
        SourceProblem::Linear { .. } => "Linear didn't answer",
    }
}

#[cfg(test)]
mod tests {
    use ensemblr_client::integrations::{SourceFreshness, SourceProblem, TrackerSource};
    use ensemblr_core::integrations::{IssueState, TrackerIssue, TrackerKey};

    use super::{failures, table};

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
            team: None,
            project_name: None,
            priority: 0,
            state: IssueState::Open,
            state_name: String::new(),
            assignee: None,
            organization_name: None,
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
}
