use ensemblr_client::integrations::IntegrationsNotice;

use crate::model::workspaces::testing::workspace_id;
use crate::state::app::AppState;

#[test]
fn a_secrets_notice_goes_to_its_workspace_never_to_the_issues_view() {
    let mut app = AppState::offline();
    let workspace = workspace_id(1);
    app.take_integrations_notice(
        Some(workspace),
        &IntegrationsNotice::InfisicalNoAccountForLink,
    );
    app.take_integrations_notice(None, &IntegrationsNotice::WeakSecretStoreInUse);
    assert_eq!(app.linear.notice, None);
    assert!(
        app.secrets_notice(workspace)
            .is_some_and(|text| text.contains("Machine Identity"))
    );
    assert_eq!(app.secrets_notice(workspace_id(2)), None);
}

#[test]
fn a_linear_notice_stays_on_the_issues_view() {
    let mut app = AppState::offline();
    app.take_integrations_notice(None, &IntegrationsNotice::LinearRevokeFailed);
    assert!(app.linear.notice.is_some());
}

#[test]
fn a_dismissed_secrets_notice_stays_hidden_in_its_workspace_only() {
    let mut app = AppState::offline();
    let (dismissed, other) = (workspace_id(1), workspace_id(2));
    let notice = IntegrationsNotice::InfisicalNoAccountForLink;
    app.take_integrations_notice(Some(dismissed), &notice);
    app.dismiss_secrets_notice(dismissed);
    assert_eq!(app.secrets_notice(dismissed), None);
    // The next launch in that Workspace says it again; it stays hidden.
    app.take_integrations_notice(Some(dismissed), &notice);
    assert_eq!(app.secrets_notice(dismissed), None);
    app.take_integrations_notice(Some(other), &notice);
    assert!(app.secrets_notice(other).is_some());
}
