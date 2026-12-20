//! Converts CLI issue numbers and connected Kaneo links to Workspace sources.
use crate::CliError;
use ensemblr_client::{Client, SourceRequest};
use ensemblr_core::integrations::KaneoIssueId;
use ensemblr_core::kaneo_links::{self, KaneoLink};

/// Resolves `input` as a forge issue number or a link beneath a connected Kaneo address.
/// # Errors
/// Refuses unknown instances, missing organizations and daemon read failures.
pub(crate) async fn source(client: &Client, input: &str) -> Result<SourceRequest, CliError> {
    if let Ok(number) = input.parse::<u64>() {
        return Ok(SourceRequest::Issue { repo: None, number });
    }
    let accounts = client.integrations_overview().await?.kaneo;
    for account in accounts {
        let Some(link) = kaneo_links::parse(&account.address, input) else {
            continue;
        };
        let issue = linked_issue(client, &account, link).await?;
        return Ok(SourceRequest::KaneoIssue {
            account: account.id,
            issue,
        });
    }
    Err(CliError::Usage(
        "give an issue number or a Kaneo issue link from a connected instance".into(),
    ))
}

/// Resolves `link` through `account` using `client`, refusing organization or project mismatches.
/// # Errors
/// Returns unknown-organization, mismatched-link or daemon read failures.
async fn linked_issue(
    client: &Client,
    account: &ensemblr_client::integrations::KaneoAccountInfo,
    link: KaneoLink,
) -> Result<KaneoIssueId, CliError> {
    let issue = match link {
        KaneoLink::Ids {
            organization,
            project,
            issue,
        } => {
            let detail = client
                .linear_issue(Some(account.id.into()), issue.as_str())
                .await?;
            if detail
                .issue
                .owner
                .as_ref()
                .is_none_or(|o| o.id != organization.as_str())
                || detail
                    .issue
                    .container
                    .as_ref()
                    .is_none_or(|c| c.id != project.as_str())
            {
                return Err(CliError::Usage(
                    "the Kaneo issue does not belong to the linked organization and project".into(),
                ));
            }
            issue
        }
        KaneoLink::Key { organization, key } => {
            let owner = account
                .organizations
                .iter()
                .find(|o| o.slug == organization)
                .ok_or_else(|| CliError::Usage("the Kaneo organization is not connected".into()))?;
            let detail = client.linear_issue(Some(account.id.into()), &key).await?;
            if detail.issue.owner.as_ref().is_none_or(|o| o.id != owner.id) {
                return Err(CliError::Usage(
                    "the Kaneo issue does not belong to the linked organization".into(),
                ));
            }
            KaneoIssueId::new(key)
        }
    };
    Ok(issue)
}
