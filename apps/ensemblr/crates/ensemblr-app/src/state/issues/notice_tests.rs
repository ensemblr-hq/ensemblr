use ensemblr_client::integrations::{IntegrationsInfo, IntegrationsNotice};
use serde_json::json;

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
    assert_eq!(app.issues.notice, None);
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
    assert!(app.issues.notice.is_some());
}

#[test]
fn a_kaneo_notice_is_filed_apart_from_linears() {
    let mut app = AppState::offline();
    app.take_integrations_notice(None, &IntegrationsNotice::KaneoSignInDenied);
    assert_eq!(app.issues.notice, None);
    assert!(app.issues.kaneo_notice.is_some());
}

/// Builds a Linear account numbered `n` in `state`.
fn linear(n: u128, state: &str) -> serde_json::Value {
    json!({"id": uuid::Uuid::from_u128(n), "organization": "org", "organization_name": "Acme",
        "url_key": "acme", "viewer_name": "Ada", "state": state})
}

/// Builds a Kaneo account numbered `n` in `state`.
fn kaneo(n: u128, state: &str) -> serde_json::Value {
    json!({"id": uuid::Uuid::from_u128(n), "state": {"state": state}})
}

/// Returns an integrations push holding the `linear` and `kaneo` accounts.
fn info(linear: &[serde_json::Value], kaneo: &[serde_json::Value]) -> IntegrationsInfo {
    serde_json::from_value(json!({"keyring": {"keyring": "keychain"},
        "linear_client_id": true, "linear": linear, "kaneo": kaneo, "infisical": []}))
    .expect("a readable info push")
}

/// Returns an app whose `held` accounts both trackers have just said a notice about.
fn noticed(held: IntegrationsInfo) -> AppState {
    let mut app = AppState::offline();
    app.issues.set_info(held);
    app.take_integrations_notice(None, &IntegrationsNotice::KaneoSignInDenied);
    app.take_integrations_notice(None, &IntegrationsNotice::LinearRevokeFailed);
    app
}

#[test]
fn a_notice_goes_once_an_account_of_its_tracker_connects() {
    let mut app = noticed(info(&[], &[kaneo(1, "unreachable")]));
    app.issues.set_info(info(&[], &[kaneo(1, "connected")]));
    assert_eq!(app.issues.kaneo_notice, None);
    assert!(
        app.issues.notice.is_some(),
        "Linear's accounts did not change"
    );
    app.issues
        .set_info(info(&[linear(2, "connected")], &[kaneo(1, "connected")]));
    assert_eq!(app.issues.notice, None);
}

#[test]
fn a_notice_stays_when_its_account_only_loses_health() {
    let mut app = noticed(info(&[], &[kaneo(1, "connected")]));
    app.issues.set_info(info(&[], &[kaneo(1, "unreachable")]));
    assert!(app.issues.kaneo_notice.is_some());
}

#[test]
fn a_removed_account_takes_kaneos_notice_and_leaves_linears_sign_out_one() {
    let mut app = noticed(info(&[linear(2, "connected")], &[kaneo(1, "connected")]));
    app.issues.set_info(info(&[], &[]));
    assert_eq!(app.issues.kaneo_notice, None);
    assert!(app.issues.notice.is_some());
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

#[test]
fn a_linear_sign_in_failure_goes_once_a_linear_account_connects() {
    let mut app = AppState::offline();
    app.issues.set_info(info(&[], &[]));
    app.issues.linear_failure = Some("Sign-in failed".to_owned());
    app.issues.set_info(info(&[], &[kaneo(1, "connected")]));
    assert!(app.issues.linear_failure.is_some());
    app.issues
        .set_info(info(&[linear(2, "connected")], &[kaneo(1, "connected")]));
    assert_eq!(app.issues.linear_failure, None);
}

#[test]
fn the_issues_view_says_a_linear_sign_in_failure() {
    let mut app = AppState::offline();
    app.issues.linear_failure = Some("Sign-in failed".to_owned());
    assert_eq!(
        crate::ui::integrations::issues::notice_text(&app.issues).as_deref(),
        Some("Sign-in failed")
    );
}
