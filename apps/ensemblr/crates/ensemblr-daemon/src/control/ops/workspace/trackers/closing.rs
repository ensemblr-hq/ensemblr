//! Rules for factory triage closing an untouched issue.
use super::{
    Arc, Backend, CLOSED_TYPES, Issue, LinearUpdateIssue, Metadata, OPEN_TYPES, Origin, Port,
    ReadDepth, Shared, Value, WorkflowState, answer, json, trouble,
};

/// Validates `args` for `issue` using fresh `account` metadata from `backend`.
/// Records metadata in `port` and checks `origin` against `shared`'s durable Session.
/// Returns the resolved original id, if supplied.
/// # Errors
/// Returns a control refusal before any write when a closing rule fails.
pub(super) async fn check(
    shared: &Arc<Shared>,
    port: &Port,
    backend: &Backend,
    account: &str,
    issue: &Issue,
    args: &LinearUpdateIssue,
    origin: &Origin,
) -> Result<Option<String>, Value> {
    let Some(state) = args.state_id.as_deref() else {
        return Ok(None);
    };
    let fetched = match backend.metadata(shared, account).await {
        Ok(metadata) => metadata,
        Err(problem) => return Err(trouble(problem, origin)),
    };
    port.seen_metadata(account, &fetched);
    let known = known_state(&fetched, issue, state, origin)?;
    let terminal = known
        .kind
        .as_deref()
        .is_some_and(|kind| CLOSED_TYPES.contains(&kind));
    if !terminal {
        return if args.duplicate_of.is_some() {
            Err(answer(
                "refused",
                "`duplicateOf` goes only with a canceled or duplicate state. Nothing in the call was applied.",
            ))
        } else {
            Ok(None)
        };
    }
    if known.kind.as_deref() != Some("completed") {
        if !triage(shared, origin) {
            return Err(answer(
                "refused",
                "Only a `/factory:maintain explore` run closes an issue, and only as canceled or duplicate. Move it to In Review, or leave it. Nothing in the call was applied.",
            ));
        }
        untouched(&fetched, issue)?;
        return original(shared, backend, account, issue, args, &fetched, origin).await;
    }
    Err(completed(&fetched, issue, known))
}

/// Checks whether `issue` is still untouched according to `metadata`.
/// # Errors
/// Returns a control refusal for a started, closed or unknown current state.
fn untouched(metadata: &Metadata, issue: &Issue) -> Result<(), Value> {
    let untouched = metadata.states.iter().any(|current| {
        current.id == issue.state_id
            && current.team_id == issue.team_id
            && current
                .kind
                .as_deref()
                .is_some_and(|kind| OPEN_TYPES.contains(&kind))
    });
    if !untouched {
        return Err(answer(
            "refused",
            format!(
                "`{}` is in `{}`: someone works on it, so a person closes it. Nothing in the call was applied.",
                issue.identifier,
                issue.state.as_deref().unwrap_or(&issue.state_id)
            ),
        ));
    }
    Ok(())
}

/// Finds `wanted` in `metadata` for `issue`, using `origin`'s tool spelling.
/// # Errors
/// Returns a refusal for missing or unclassified states.
fn known_state<'a>(
    metadata: &'a Metadata,
    issue: &Issue,
    wanted: &str,
    origin: &Origin,
) -> Result<&'a WorkflowState, Value> {
    let state = wanted;
    let known = metadata.states.iter().find(|known| known.id == state);
    let tool = origin.spelling.tool("linear_get_metadata");
    let Some(known) = known.filter(|known| {
        known.team_id == issue.team_id
            && known.kind.as_deref().is_some_and(|kind| {
                OPEN_TYPES.contains(&kind) || CLOSED_TYPES.contains(&kind) || kind == "started"
            })
    }) else {
        return Err(answer(
            "refused",
            format!(
                "Ensemblr can't tell what kind of state `{state}` is, and it might close the \
                 issue, so nothing in the call was applied. Read the states with `{tool}` \
                 and pick one."
            ),
        ));
    };
    Ok(known)
}

/// Returns the completed-state refusal for `known`, listing `issue`'s open `metadata` states.
fn completed(metadata: &Metadata, issue: &Issue, known: &WorkflowState) -> Value {
    let open: Vec<Value> = metadata
        .states
        .iter()
        .filter(|other| {
            other.team_id == issue.team_id
                && other
                    .kind
                    .as_deref()
                    .is_some_and(|kind| OPEN_TYPES.contains(&kind) || kind == "started")
        })
        .map(|other| json!({"id": other.id, "name": other.name}))
        .collect();
    json!({
        "status": "refused",
        "message": format!(
            "Agents never move an issue to `{}`: a person closes it. Move it to In Review \
             instead. Nothing in the call was applied.",
            known.name
        ),
        "states": open,
    })
}

/// Returns whether `origin` is a user or pickup root whose last factory command is explore.
/// Reads lineage and the durable timeline in `shared`; errors refuse permission.
fn triage(shared: &Arc<Shared>, origin: &Origin) -> bool {
    let ensemblr_control::OriginKind::Session { session, .. } = &origin.kind else {
        return false;
    };
    let allowed = shared
        .state
        .records()
        .session(*session)
        .is_some_and(|(_, record)| eligible(&record.lineage));
    if !allowed {
        return false;
    }
    match crate::sessions::prompts::latest_live_command(shared, *session, "/factory:maintain") {
        Ok(Some(text)) => text.split_whitespace().nth(1) == Some("explore"),
        Ok(None) => false,
        Err(error) => {
            tracing::error!(%session, %error, "couldn't determine factory command");
            false
        }
    }
}

/// Returns whether `lineage` belongs to a user-opened root or an issue pickup.
fn eligible(lineage: &ensemblr_core::control::Lineage) -> bool {
    lineage.depth == 0
        && lineage.parent.is_none()
        && match &lineage.automation {
            Some(run) => run.pickup,
            None => lineage.spawn.is_none(),
        }
}

/// Resolves `args`' original in `account` using `backend` and `shared`.
/// Checks `issue` against current `metadata`, returning its original id or an `origin` refusal.
/// # Errors
/// Returns a control reply when the original is absent, self, canceled or duplicate.
async fn original(
    shared: &Arc<Shared>,
    backend: &Backend,
    account: &str,
    issue: &Issue,
    args: &LinearUpdateIssue,
    metadata: &Metadata,
    origin: &Origin,
) -> Result<Option<String>, Value> {
    let Some(wanted) = args.duplicate_of.as_deref() else {
        return if metadata.states.iter().any(|state| {
            Some(&state.id) == args.state_id.as_ref() && state.kind.as_deref() == Some("duplicate")
        }) {
            Err(answer(
                "refused",
                "Name the issue it repeats in `duplicateOf`. Nothing in the call was applied.",
            ))
        } else {
            Ok(None)
        };
    };
    let found = backend
        .read(shared, account, wanted, ReadDepth::Lookup)
        .await
        .map_err(|problem| trouble(problem, origin))?
        .ok_or_else(|| {
            answer(
                "not-found",
                format!("The account has no original `{wanted}`. Nothing in the call was applied."),
            )
        })?;
    valid_original(issue, &found, metadata)?;
    Ok(Some(found.id))
}

/// Validates `found` as `issue`'s original against current `metadata`.
/// # Errors
/// Returns a control refusal for self, unknown, canceled or duplicate originals.
fn valid_original(issue: &Issue, found: &Issue, metadata: &Metadata) -> Result<(), Value> {
    if found.id == issue.id {
        return Err(answer(
            "refused",
            "An issue can't duplicate itself. Nothing in the call was applied.",
        ));
    }
    let kind = metadata
        .states
        .iter()
        .find(|state| state.id == found.state_id && state.team_id == found.team_id)
        .and_then(|state| state.kind.as_deref());
    if !kind
        .is_some_and(|kind| OPEN_TYPES.contains(&kind) || kind == "started" || kind == "completed")
    {
        return Err(answer(
            "refused",
            format!(
                "`{}` is closed as canceled or a duplicate itself, or its state is unknown. Name the issue that holds the work. Nothing in the call was applied.",
                found.identifier
            ),
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests;
