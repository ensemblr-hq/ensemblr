//! Workspaces from issues (plan §1.2, Q11, Q12): what a Linear issue
//! makes of a new Workspace's source, refused for a Project whose
//! `[linear] teams` don't take it, and the first message's seed, the issue
//! written out as an Attachment through phase 8's store with the prompt
//! that goes with it. The app puts the seed in the draft; nothing is sent
//! without the user.

use std::sync::Arc;

use ensemblr_core::attachment::AttachmentKind;
use ensemblr_core::integrations::{LinearAccountId, LinearIssueId, team_claims};
use ensemblr_core::{ProjectId, Source, Tracker, WorkspaceId};
use ensemblr_protocol::{
    AttachmentSource, Failure, IntegrationsFailure, IntegrationsResponse, Response,
};

use super::github;
use crate::attachments;
use crate::integrations::linear;
use crate::shared::Shared;

/// What a Linear issue makes of a new Workspace.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct LinkedSource {
    /// `Source::Issue` with `Tracker::Linear`.
    pub(crate) source: Source,
    /// What names it and its branch provisionally: `ENG-1 <title>`, so the
    /// branch is `<prefix>/eng-1-<title slug>` and Linear's GitHub
    /// integration links its pull request.
    pub(crate) prompt: String,
}

/// `issue` of `account` as a new Workspace of `project` takes it, whose
/// checkout's `[linear] teams` are `teams`.
///
/// # Errors
///
/// `integrations` `issue_not_taken` when the teams don't take its team;
/// what `linear::issue_source` fails with.
pub(crate) async fn linear_source(
    shared: &Arc<Shared>,
    project: ProjectId,
    teams: Option<&[String]>,
    account: LinearAccountId,
    issue: &LinearIssueId,
) -> Result<LinkedSource, Failure> {
    let found = linear::issue_source(shared, account, issue).await?;
    let takes = teams.is_none_or(|teams| teams.is_empty() || team_claims(teams, &found.team));
    if !takes {
        return Err(Failure::Integrations(IntegrationsFailure::IssueNotTaken {
            project,
        }));
    }
    let identifier = match &found.tracker {
        Tracker::Linear(linked) => linked.identifier.clone(),
        _ => String::new(),
    };
    Ok(LinkedSource {
        prompt: format!("{identifier} {}", found.title).trim().to_owned(),
        source: Source::Issue {
            title: found.title,
            url: found.url,
            tracker: found.tracker,
        },
    })
}

/// `IssueSeed`: `workspace`'s issue as an Attachment, and the prompt.
///
/// # Errors
///
/// `integrations` `no_linked_issue` for a Workspace not made from an
/// issue, `linear_not_connected` for a Linear one whose organization has
/// no account here; the attachment store's.
pub(super) async fn seed(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
) -> Result<Response, Failure> {
    let (project, source) = {
        let records = shared.state.records();
        let entry = records
            .workspaces
            .get(&workspace)
            .ok_or(Failure::UnknownWorkspace { workspace })?;
        (entry.workspace.project, entry.workspace.source.clone())
    };
    let Source::Issue {
        title,
        url,
        tracker,
    } = source
    else {
        return Err(Failure::Integrations(IntegrationsFailure::NoLinkedIssue));
    };
    let (identifier, markdown) = match &tracker {
        Tracker::Linear(linked) => {
            let account = linear::account_for(shared, &linked.organization).ok_or(
                Failure::Integrations(IntegrationsFailure::LinearNotConnected),
            )?;
            let found = linear::issue_source(shared, account, &linked.issue).await?;
            (linked.identifier.clone(), found.markdown)
        }
        Tracker::Github { number } => {
            let repo =
                github::repo_from_issue_url(&url).or_else(|| github::known_repo(shared, project));
            let body = match repo {
                Some(repo) => {
                    let root = crate::workspaces::live_worktree(shared, workspace)?;
                    github::issue_body(shared, &root, &repo, *number).await
                }
                None => None,
            };
            (
                format!("#{number}"),
                markdown(&title, &url, body.as_deref()),
            )
        }
        Tracker::Other => (String::new(), markdown(&title, &url, None)),
    };
    let attachment = attachments::store(
        shared,
        workspace,
        AttachmentSource::Text {
            text: markdown,
            kind: AttachmentKind::Issue,
            name: file_name(&identifier),
        },
    )
    .await?;
    Ok(Response::Integrations(IntegrationsResponse::Seed {
        prompt: prompt(&identifier, &title),
        attachments: vec![attachment],
    }))
}

/// An issue written out for an agent: its title, its page and its body.
fn markdown(title: &str, url: &str, body: Option<&str>) -> String {
    let mut text = format!("# {title}\n\n{url}\n");
    if let Some(body) = body {
        text.push('\n');
        text.push_str(body.trim_end());
        text.push('\n');
    }
    text
}

/// The Attachment's name: one path component.
fn file_name(identifier: &str) -> String {
    let safe: String = identifier
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
        .collect();
    if safe.is_empty() {
        "issue.md".to_owned()
    } else {
        format!("issue-{safe}.md")
    }
}

/// The first message's prompt.
fn prompt(identifier: &str, title: &str) -> String {
    if identifier.is_empty() {
        format!("Work on this issue: {title}. The issue is attached.")
    } else {
        format!("Work on {identifier}: {title}. The issue is attached.")
    }
}

#[cfg(test)]
mod tests {
    use super::{file_name, markdown, prompt};

    #[test]
    fn an_issue_is_written_out_with_its_page_and_body_under_a_safe_name() {
        assert_eq!(
            markdown(
                "Fix it",
                "https://github.com/o/r/issues/4",
                Some("Steps\n\n")
            ),
            "# Fix it\n\nhttps://github.com/o/r/issues/4\n\nSteps\n"
        );
        assert_eq!(file_name("ENG-1"), "issue-ENG-1.md");
        assert_eq!(file_name("#42"), "issue-42.md");
        assert_eq!(file_name("../"), "issue.md");
        assert_eq!(
            prompt("ENG-1", "Fix it"),
            "Work on ENG-1: Fix it. The issue is attached."
        );
    }
}
