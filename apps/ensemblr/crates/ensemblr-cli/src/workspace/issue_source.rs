//! Converts CLI issue numbers and connected Kaneo links to Workspace sources.
use crate::CliError;
use ensemblr_client::{Client, SourceRequest};
use ensemblr_core::kaneo_links;

/// Resolves `input` as a forge issue number or a link beneath a connected Kaneo address.
/// Tries every matching account, preserving the link's organization until an opaque id is returned.
/// # Errors
/// Refuses unknown instances, missing organizations and daemon read failures after all matching accounts fail.
pub(crate) async fn source(client: &Client, input: &str) -> Result<SourceRequest, CliError> {
    if let Ok(number) = input.parse::<u64>() {
        return Ok(SourceRequest::Issue {
            repo: None,
            number,
            assigned_ok: false,
            id: None,
        });
    }
    let accounts = client.integrations_overview().await?.kaneo;
    let mut failure = None;
    for account in accounts {
        if kaneo_links::parse(&account.address, input).is_none() {
            continue;
        }
        match client
            .resolve_kaneo_link(account.id, input.to_owned())
            .await
        {
            Ok(issue) => {
                return Ok(SourceRequest::KaneoIssue {
                    account: account.id,
                    issue,
                });
            }
            Err(error) => failure = Some(error),
        }
    }
    match failure {
        Some(error) => Err(error.into()),
        None => Err(CliError::Usage(
            "give an issue number or a Kaneo issue link from a connected instance".into(),
        )),
    }
}
