//! Organization selection for Kaneo calls through the shared tracker guardrails.

use super::{
    Arc, Args, Origin, Port, Shared, Value, answer, create_comment, create_issue, get_issue,
    get_metadata, list_issues, lock, update_issue,
};

/// Selects the connected Kaneo account in `port` for `organization` and optional `named` id.
/// Returns its local id in `shared`.
///
/// # Errors
/// Returns a control refusal for a missing or ambiguous organization.
fn kaneo_account(
    shared: &Shared,
    port: &Port,
    organization: &str,
    named: Option<&str>,
) -> Result<String, Value> {
    let reachable = lock(&port.backend)
        .accounts(shared)
        .into_iter()
        .filter(|a| {
            matches!(
                a.account,
                ensemblr_core::integrations::TrackerAccountRef::Kaneo(_)
            ) && a.state == ensemblr_protocol::TrackerAccountState::Connected
        })
        .collect::<Vec<_>>();
    if reachable.is_empty() {
        return Err(answer(
            "not-connected",
            "Kaneo isn't connected. Carry on without it.",
        ));
    }
    let actual = crate::integrations::kaneo::accounts::all(shared);
    let selected = reachable
        .iter()
        .filter(|a| {
            (a.owner.id == organization
                || actual.iter().any(|row| {
                    ensemblr_core::integrations::TrackerAccountRef::Kaneo(row.id) == a.account
                        && row.organizations.iter().any(|o| o.id == organization)
                }))
                && named.is_none_or(|id| id == a.local_id)
        })
        .collect::<Vec<_>>();
    match selected.as_slice() {
        [account] => Ok(account.local_id.clone()),
        [] => Err(answer(
            "not-found",
            "No connected Kaneo account matches this organization and accountId.",
        )),
        _ => Err(answer(
            "refused",
            "Name one connected Kaneo organization and accountId.",
        )),
    }
}

/// Routes Kaneo `args` for `origin` in `shared` through the shared tracker guards.
/// Returns no reply for operations belonging to another service.
pub(super) async fn route(shared: &Arc<Shared>, origin: &Origin, args: &Args) -> Option<Value> {
    let port = &shared.control.policy.workspace.kaneo;
    macro_rules! invoke {
        ($args:expr, $operation:ident, $body:ident) => {{
            let account = match kaneo_account(
                shared,
                port,
                &$args.organization,
                $args.body.account_id.as_deref(),
            ) {
                Ok(account) => account,
                Err(reply) => return Some(reply),
            };
            let body = ensemblr_control::args::workspace::$body {
                account_id: Some(account),
                ..$args.body.clone()
            };
            $operation(shared, origin, &body, port, Some(&$args.organization)).await
        }};
    }
    let reply = match args {
        Args::KaneoListIssues(args) => invoke!(args, list_issues, LinearListIssues),
        Args::KaneoGetIssue(args) => invoke!(args, get_issue, LinearGetIssue),
        Args::KaneoGetMetadata(args) => invoke!(args, get_metadata, LinearGetMetadata),
        Args::KaneoCreateComment(args) => invoke!(args, create_comment, LinearCreateComment),
        Args::KaneoCreateIssue(args) => invoke!(args, create_issue, LinearCreateIssue),
        Args::KaneoUpdateIssue(args) => invoke!(args, update_issue, LinearUpdateIssue),
        _ => return None,
    };
    Some(wording(reply))
}

/// Uses Kaneo tool names in the shared status `reply`, preserving its data fields.
/// Returns the reply with the service wording adapted.
fn wording(reply: Value) -> Value {
    match reply {
        Value::Object(fields) => Value::Object(
            fields
                .into_iter()
                .map(|(key, value)| {
                    let value = match (key.as_str(), value) {
                        ("message", Value::String(message)) => Value::String(
                            message
                                .split('`')
                                .enumerate()
                                .map(|(index, part)| {
                                    if index % 2 == 0
                                        || [
                                            "linear_get_metadata",
                                            "linear_list_issues",
                                            "linearGetMetadata",
                                            "linearListIssues",
                                        ]
                                        .iter()
                                        .any(|tool| part.ends_with(tool))
                                    {
                                        part.replace("Linear", "Kaneo")
                                            .replace("linear_", "kaneo_")
                                            .replace("linearGetMetadata", "kaneoGetMetadata")
                                            .replace("linearListIssues", "kaneoListIssues")
                                    } else {
                                        part.to_owned()
                                    }
                                })
                                .collect::<Vec<_>>()
                                .join("`"),
                        ),
                        (_, value) => value,
                    };
                    (key, value)
                })
                .collect(),
        ),
        reply => reply,
    }
}

#[cfg(test)]
mod tests {
    /// Verifies provider wording changes leave the user's quoted column name intact.
    #[test]
    fn wording_preserves_column_names() {
        let reply = super::wording(
            serde_json::json!({"message":"Linear: Agents never move an issue to `Linear done`; use `linear_list_issues`."}),
        );
        assert_eq!(
            reply["message"],
            "Kaneo: Agents never move an issue to `Linear done`; use `kaneo_list_issues`."
        );
    }
}
