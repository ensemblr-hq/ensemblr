//! Workspaces from issues (plan §1.2, Q11, Q12): what a Linear issue
//! makes of a new Workspace's source, refused for a Project whose
//! `[linear] teams` don't take it, and the first message's seed, the issue
//! as an Attachment with the prompt that goes with it. A Linear or GitHub
//! issue is a link to its page, the chip a `#` pick attaches; an issue
//! elsewhere is written out through phase 8's store. The app puts the seed
//! in the draft; nothing is sent without the user.

use std::path::PathBuf;
use std::sync::Arc;

use ensemblr_core::attachment::{Attachment, AttachmentKind};
use ensemblr_core::integrations::{LinearAccountId, LinearIssueId, team_claims};
use ensemblr_core::{ProjectId, Source, Tracker, WorkspaceId};
use ensemblr_protocol::{
    AttachmentSource, Failure, IntegrationsFailure, IntegrationsResponse, Response,
};

use crate::attachments;
use crate::integrations::tracker::TrackerRegistry;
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
/// the registry's account or issue lookup failure.
pub(crate) async fn linear_source(
    shared: &Arc<Shared>,
    project: ProjectId,
    teams: Option<&[String]>,
    account: LinearAccountId,
    issue: &LinearIssueId,
) -> Result<LinkedSource, Failure> {
    let found = TrackerRegistry::source(shared, account, issue).await?;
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
/// issue; the attachment store's for one from neither Linear nor GitHub.
pub(super) async fn seed(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
) -> Result<Response, Failure> {
    let source = {
        let records = shared.state.records();
        let entry = records
            .workspaces
            .get(&workspace)
            .ok_or(Failure::UnknownWorkspace { workspace })?;
        entry.workspace.source.clone()
    };
    let Source::Issue {
        title,
        url,
        tracker,
    } = source
    else {
        return Err(Failure::Integrations(IntegrationsFailure::NoLinkedIssue));
    };
    if let Some(link) = link(&tracker, &url) {
        return Ok(Response::Integrations(IntegrationsResponse::Seed {
            prompt: prompt(&link.name, &title),
            attachments: vec![link],
        }));
    }
    let source = AttachmentSource::Text {
        text: markdown(&title, &url),
        kind: AttachmentKind::Issue,
        name: OTHER_ISSUE_FILE.to_owned(),
    };
    Ok(Response::Integrations(IntegrationsResponse::Seed {
        prompt: prompt("", &title),
        attachments: vec![attachments::store(shared, workspace, source).await?],
    }))
}

/// A Linear or GitHub issue as the link to its page that a `#` pick
/// attaches, its chip named `ENG-1` or `#42`; `None` for an issue elsewhere,
/// which has no chip of its own.
pub(crate) fn link(tracker: &Tracker, url: &str) -> Option<Attachment> {
    let (kind, name) = TrackerRegistry::link(tracker)?;
    Some(Attachment {
        kind,
        name,
        path: PathBuf::from(url),
        bytes: 0,
        preview: None,
    })
}

/// The name an issue from neither Linear nor GitHub is written out under.
const OTHER_ISSUE_FILE: &str = "issue.md";

/// An issue from neither Linear nor GitHub written out for an agent: its
/// title and its page.
fn markdown(title: &str, url: &str) -> String {
    format!("# {title}\n\n{url}\n")
}

/// The first message's prompt.
fn prompt(identifier: &str, title: &str) -> String {
    if identifier.is_empty() {
        format!("Work on this issue: {title}. The issue is attached.")
    } else {
        format!("Work on {identifier}: {title}. The issue is attached.")
    }
}

/// Resolves `issue` through `account` in `shared` for repository `project` and explicit `claims`.
/// # Errors
/// Returns lookup failures or `IssueNotTaken` when the repository does not claim its project.
pub(crate) async fn kaneo_source(
    shared: &Arc<Shared>,
    project: ProjectId,
    claims: &[String],
    account: ensemblr_core::integrations::KaneoAccountId,
    issue: &ensemblr_core::integrations::KaneoIssueId,
) -> Result<LinkedSource, Failure> {
    use crate::integrations::tracker::ReadDepth;
    use ensemblr_core::integrations::{KaneoIssueRef, KaneoProjectId, TrackerKey};
    let detail = TrackerRegistry::account(account.into())
        .issue(
            shared,
            Some(account.into()),
            issue.as_str(),
            ReadDepth::Lookup,
        )
        .await?;
    let row = detail.wire.ok_or(Failure::Internal)?.issue;
    let container = row.container.ok_or(Failure::Internal)?;
    if !crate::integrations::kaneo::claimed(shared, project, claims, &container.id, &container.key)
    {
        return Err(Failure::Integrations(IntegrationsFailure::IssueNotTaken {
            project,
        }));
    }
    let TrackerKey::Kaneo { organization, key } = row.key else {
        return Err(Failure::Internal);
    };
    Ok(LinkedSource {
        prompt: format!("{} {}", row.identifier, row.title),
        source: Source::Issue {
            title: row.title,
            url: row.url,
            tracker: Tracker::Kaneo(Box::new(KaneoIssueRef {
                organization,
                issue: ensemblr_core::integrations::KaneoIssueId::new(detail.control.id),
                key,
                project: KaneoProjectId::new(container.id),
            })),
        },
    })
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use ensemblr_core::Tracker;
    use ensemblr_core::attachment::AttachmentKind;
    use ensemblr_core::integrations::{
        LinearIssueId, LinearIssueRef, LinearOrganizationId, LinearTeamId,
    };

    use super::{link, markdown, prompt};

    #[test]
    fn a_linear_or_github_issue_is_the_link_a_hash_pick_attaches() {
        let linear = Tracker::Linear(Box::new(LinearIssueRef {
            organization: LinearOrganizationId::new("acme"),
            issue: LinearIssueId::new("issue-1"),
            identifier: "ENG-1".to_owned(),
            team: LinearTeamId::new("team-1"),
        }));
        let page = "https://linear.app/acme/issue/ENG-1/fix-it";
        let chip = link(&linear, page).unwrap();
        assert_eq!(chip.kind, AttachmentKind::LinearIssue);
        assert_eq!(chip.name, "ENG-1");
        assert_eq!(chip.path, Path::new(page));

        let github = link(
            &Tracker::Github {
                number: 42,
                id: None,
            },
            "https://github.com/o/r/issues/42",
        );
        let github = github.unwrap();
        assert_eq!(
            (github.kind, github.name.as_str()),
            (AttachmentKind::GithubIssue, "#42")
        );

        assert_eq!(link(&Tracker::Other, "https://example.com/1"), None);
    }

    #[test]
    fn an_issue_elsewhere_is_written_out_with_its_page() {
        assert_eq!(
            markdown("Fix it", "https://example.com/1"),
            "# Fix it\n\nhttps://example.com/1\n"
        );
        assert_eq!(
            prompt("ENG-1", "Fix it"),
            "Work on ENG-1: Fix it. The issue is attached."
        );
        assert_eq!(
            prompt("", "Fix it"),
            "Work on this issue: Fix it. The issue is attached."
        );
    }
}
