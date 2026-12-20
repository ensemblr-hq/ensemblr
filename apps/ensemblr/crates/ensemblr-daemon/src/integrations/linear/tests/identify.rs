//! The one lookup of a Linear identifier across the connected accounts
//! (ADR 0251), for the Linear view, the script and an automation run's
//! `createWorkspace`: none or two matching accounts is a refusal.

use ensemblr_control::{Code, Op, Origin, OriginKind};
use ensemblr_core::control::Lineage;
use ensemblr_core::{AutomationName, AutomationRunId, ProjectId};
use ensemblr_policy::Spelling;
use ensemblr_protocol::{Failure, IntegrationsFailure};
use serde_json::json;

use super::{sign_in, world};
use crate::integrations::linear::work_on_issue::identify;

/// An automation run's origin for `project`, with no Workspace of its own.
fn run_of(project: ProjectId) -> Origin {
    Origin {
        kind: OriginKind::Automation {
            project,
            automation: AutomationName::new("factory-dispatch").unwrap(),
            run: AutomationRunId::from_uuid(uuid::Uuid::from_u128(1)),
        },
        workspace: None,
        lineage: Lineage::ROOT,
        has_chat_tab: false,
        spelling: Spelling::Bare,
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn an_identifier_resolves_to_its_one_account_and_none_or_two_is_refused() {
    let (fake, fixture) = world().await;
    let shared = &fixture.shared;
    assert_eq!(
        identify(shared, "ENG-2", None).await,
        Err(Failure::Integrations(
            IntegrationsFailure::LinearNotConnected
        ))
    );

    let acme = sign_in(shared, &fake, "org-a").await;
    let found = identify(shared, "ENG-2", None).await.unwrap();
    assert_eq!((found.account, found.issue.as_str()), (acme, "a-2"));
    assert_eq!(
        identify(shared, "ENG-99", None).await,
        Err(Failure::Integrations(
            IntegrationsFailure::LinearIssueNotFound {
                identifier: "ENG-99".to_owned()
            }
        ))
    );

    let bolt = sign_in(shared, &fake, "org-b").await;
    assert_eq!(
        identify(shared, "ENG-1", None).await,
        Err(Failure::Integrations(
            IntegrationsFailure::LinearIssueAmbiguous {
                identifier: "ENG-1".to_owned()
            }
        ))
    );
    assert_eq!(identify(shared, "ENG-2", None).await.unwrap().account, acme);
    assert_eq!(
        identify(shared, "ENG-1", Some(bolt))
            .await
            .unwrap()
            .issue
            .as_str(),
        "b-1"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_run_creates_a_workspace_from_a_linear_issue_and_two_accounts_refuse() {
    let (fake, fixture) = world().await;
    let shared = &fixture.shared;
    let project = *shared.state.records().projects.keys().next().unwrap();
    sign_in(shared, &fake, "org-a").await;
    let origin = run_of(project);
    let create = |identifier: &str| {
        let args = ensemblr_control::args::parse(
            Op::CreateWorkspace,
            json!({"name": "Linear item", "source": {"kind": "linearIssue", "identifier": identifier}}),
        )
        .unwrap();
        let (shared, origin) = (shared.clone(), origin.clone());
        async move { crate::control::ops::run(&shared, &origin, args).await }
    };

    let created = create("ENG-2").await.unwrap();
    assert!(created["workspaceId"].is_string(), "{created}");
    let missing = create("ENG-99").await;
    assert_eq!(missing.unwrap_err().code, Code::NotFound);

    sign_in(shared, &fake, "org-b").await;
    let ambiguous = create("ENG-1").await.unwrap_err();
    assert_eq!(ambiguous.code, Code::InvalidArgs);
    assert!(
        ambiguous.error.contains("more than one"),
        "{}",
        ambiguous.error
    );
}
