//! `getLinkedIssue`: the issue the caller's Workspace was created from, on
//! whichever tracker it is.

#[cfg(test)]
mod tests;

use ensemblr_core::workspace::{Source, Tracker};
use serde_json::{Value, json};

use super::{Arc, DESCRIPTION_MAX, Origin, ReadDepth, Shared, clamp, kaneo, port};

/// What `origin`'s Workspace came from, as `{issue}`: its tracker, identifier,
/// URL and title, and the account and organization to pass to that tracker's
/// tools. `issue` is `null` only when the Workspace came from none. A Linear
/// issue carries what Linear says of it now, and what the Workspace recorded,
/// with no `description`, when Linear can't be read.
pub(super) async fn linked_issue(shared: &Arc<Shared>, origin: &Origin) -> Value {
    let linked = origin.workspace.and_then(|workspace| {
        let records = shared.state.records();
        match &records.workspaces.get(&workspace)?.workspace.source {
            Source::Issue {
                title,
                url,
                tracker,
            } => Some((title.clone(), url.clone(), tracker.clone())),
            _ => None,
        }
    });
    let Some((title, url, tracker)) = linked else {
        return json!({ "issue": null });
    };
    let named = |tracker: &str, identifier: String, account: Value, organization: Value| {
        json!({
            "tracker": tracker,
            "identifier": identifier,
            "title": title,
            "description": null,
            "url": url,
            "accountId": account,
            "organization": organization,
        })
    };
    let issue = match tracker {
        Tracker::Linear(reference) => {
            let backend = port(shared).backend_for(None);
            let organization = reference.organization.as_str();
            let known = backend.account_for(shared, organization);
            let mut found = named(
                "linear",
                reference.identifier.clone(),
                known.as_ref().map_or(Value::Null, |account| json!(account)),
                json!(organization),
            );
            let accounts = known.map_or_else(|| backend.accounts(shared), |account| vec![account]);
            for account in accounts {
                let read = backend.read(
                    shared,
                    &account,
                    reference.issue.as_str(),
                    ReadDepth::Detail,
                );
                if let Ok(Some(issue)) = read.await {
                    found = json!({
                        "tracker": "linear",
                        "identifier": issue.identifier,
                        "title": issue.title,
                        "description": issue.description.map(|text| clamp(&text, DESCRIPTION_MAX)),
                        "url": issue.url.unwrap_or_else(|| url.clone()),
                        "accountId": account,
                        "organization": organization,
                    });
                    break;
                }
            }
            found
        }
        Tracker::Kaneo(reference) => {
            let organization = reference.organization.as_str();
            let port = &shared.control.policy.workspace.kaneo;
            let account = kaneo::kaneo_account(shared, port, organization, None)
                .map_or(Value::Null, |(account, _)| json!(account));
            named("kaneo", reference.key.clone(), account, json!(organization))
        }
        Tracker::Github { number, .. } => {
            named("github", format!("#{number}"), Value::Null, Value::Null)
        }
        Tracker::Gitlab { iid, .. } => named("gitlab", format!("#{iid}"), Value::Null, Value::Null),
        Tracker::Other => Value::Null,
    };
    json!({ "issue": issue })
}
