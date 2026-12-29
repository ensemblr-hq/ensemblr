//! Cached per-turn guidance for a Workspace created from Kaneo. A pickup's
//! Sessions (ADR 0275) aren't told to comment or take the assignee slot: the
//! pickup's prompt says what to do.
use super::{Shared, accounts, cache};
use crate::sessions::picked_up;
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
    let (reference, pickup) = {
        let records = shared.state.records();
        let reference =
            records
                .session(session)
                .and_then(|(entry, _)| match &entry.workspace.source {
                    Source::Issue {
                        tracker: Tracker::Kaneo(r),
                        ..
                    } => Some(r.clone()),
                    _ => None,
                });
        (reference, picked_up(&records, session))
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
        (Role::Root,false) if pickup=>format!("Read the issue with {{tool:kaneo_get_issue}} before changing code. When implementing starts, move it to {start} using {{tool:kaneo_update_issue}}.{review} Never complete or archive it; merging completes it. Only a `/factory:maintain explore` run may cancel it or mark it duplicate, as that command says."),
        (Role::Root,false)=>format!("Read the issue with {{tool:kaneo_get_issue}} before changing code. When implementing starts, move it to {start} and take it using {{tool:kaneo_update_issue}} and the viewer from {{tool:kaneo_get_metadata}}. Comment with {{tool:kaneo_create_comment}} when something is settled.{review} Never complete or archive it; merging completes it. Only a `/factory:maintain explore` run may cancel it or mark it duplicate, as that command says."),
        (Role::Root,true) if pickup=>format!("Read with {{tool:kaneo_get_issue}}. Put moving it to {start} and reviewing it in the approved plan. Until approval, do not change it."),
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

#[cfg(test)]
mod tests {
    use ensemblr_core::control::Lineage;
    use ensemblr_core::integrations::{
        KaneoIssueId, KaneoIssueRef, KaneoOrganizationId, KaneoProjectId,
    };
    use ensemblr_core::modes::SessionModes;
    use ensemblr_core::workspace::{Source, Tracker};
    use ensemblr_policy::Role;

    use super::directive;
    use crate::control::ops::workspace::tests::fixture::{Fixture, picked_up_lineage};
    use crate::integrations::linear::tests::facts;

    #[tokio::test]
    async fn a_pickup_is_not_told_to_comment_or_take_the_issue() {
        let fixture = Fixture::with_config(|_| {}).await;
        let shared = &fixture.shared;
        shared
            .state
            .records_mut()
            .workspaces
            .get_mut(&fixture.workspace)
            .unwrap()
            .workspace
            .source = Source::Issue {
            title: "Issue".to_owned(),
            url: "https://kaneo.example/issue".to_owned(),
            tracker: Tracker::Kaneo(Box::new(KaneoIssueRef {
                organization: KaneoOrganizationId::new("org"),
                issue: KaneoIssueId::new("issue"),
                key: "KAN-1".to_owned(),
                project: KaneoProjectId::new("project"),
            })),
        };
        let told =
            |session, plan| directive(shared, session, &facts(Role::Root, plan), None).unwrap();
        let pickup = fixture.session(picked_up_lineage(), SessionModes::OFF);
        for plan in [false, true] {
            let text = told(pickup, plan);
            for gone in ["create_comment", "get_metadata", "take", "commenting"] {
                assert!(!text.contains(gone), "{gone}: {text}");
            }
            assert!(text.contains("kaneo_get_issue"), "{text}");
        }
        let other = fixture.session(Lineage::ROOT, SessionModes::OFF);
        assert!(told(other, false).contains("create_comment"));
        assert!(told(other, true).contains("taking it, commenting"));
    }
}
