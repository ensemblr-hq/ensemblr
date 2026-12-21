//! Cached per-turn guidance for a Workspace created from Kaneo.
use super::{Shared, accounts, cache};
use ensemblr_core::{
    SessionId, Tracker,
    integrations::{KaneoColumn, KaneoStates},
    workspace::Source,
};
use ensemblr_policy::{
    Role,
    brief::{BriefFacts, render},
};
/// Appends `session`'s linked-issue guidance to `preamble`, using `facts` and cached `shared` state.
pub(super) fn directive(
    shared: &Shared,
    session: SessionId,
    facts: &BriefFacts<'_>,
    preamble: Option<String>,
) -> Option<String> {
    let reference = {
        let records = shared.state.records();
        records
            .workspaces
            .values()
            .find(|e| e.workspace.sessions.contains_key(&session))
            .and_then(|e| match &e.workspace.source {
                Source::Issue {
                    tracker: Tracker::Kaneo(r),
                    ..
                } => Some(r.clone()),
                _ => None,
            })
    };
    let Some(reference) = reference else {
        return preamble;
    };
    let account = accounts::all(shared).into_iter().find(|a| {
        a.organizations
            .iter()
            .any(|o| o.id == reference.organization.as_str())
    });
    let columns = account
        .and_then(|a| cache::tables(shared, a.id).ok())
        .map_or_else(Vec::new, |t| {
            t.columns
                .into_iter()
                .filter(|c| c.project_id == reference.project.as_str())
                .map(|c| KaneoColumn {
                    id: c.id,
                    slug: c.slug,
                    position: c.position,
                    is_final: c.is_final,
                })
                .collect::<Vec<_>>()
        });
    let start =
        KaneoStates::started(&columns).map_or("the first started column", |c| c.slug.as_str());
    let review = KaneoStates::review(&columns).map_or_else(String::new, |c| {
        format!(" Move it to {} when ready for review.", c.slug)
    });
    let instruction=match (facts.role,facts.modes.plan) {
        (Role::Root,false)=>format!("Read the issue with {{tool:kaneo_get_issue}} before changing code. When implementing starts, move it to {start} and take it using {{tool:kaneo_update_issue}} and the viewer from {{tool:kaneo_get_metadata}}. Comment with {{tool:kaneo_create_comment}} when something is settled.{review} Never move it to a final or archived column; merging closes it."),
        (Role::Root,true)=>format!("Read with {{tool:kaneo_get_issue}}. Put moving it to {start}, taking it, commenting when settled, and reviewing it in the approved plan. Until approval, do not change it."),
        _=>"Read with {tool:kaneo_get_issue} if needed. Do not change it; report the proposed state and what is settled.".into(),
    };
    let block = render(
        &format!(
            "This Workspace came from Kaneo issue {} in organization {}.\n{instruction}",
            reference.key, reference.organization
        ),
        facts.spelling,
    );
    Some(preamble.map_or_else(|| block.clone(), |p| format!("{p}\n\n{block}")))
}
