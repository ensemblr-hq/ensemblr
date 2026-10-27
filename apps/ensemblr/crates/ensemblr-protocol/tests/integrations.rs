//! Phase 14's wire tags, frozen in step 0.
#![expect(
    clippy::unwrap_used,
    reason = "the helpers outside #[test] functions fail the test on a broken sample"
)]

use ensemblr_core::integrations::{LinearAccountId, LinearIssueId, SecretScope, TrackerKey};
use ensemblr_protocol::{
    Failure, IntegrationsFailure, IntegrationsRequest, IntegrationsResponse, IntegrationsUpdate,
    KeyringProblem, KeyringState, Request, Response, SecretValue, SourceRequest, Update,
};
use serde_json::{Value, json};

const ACCOUNT: &str = "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d6e";

fn account() -> LinearAccountId {
    ACCOUNT.parse().unwrap()
}

fn round_trip<T>(value: &T) -> Value
where
    T: serde::Serialize + serde::de::DeserializeOwned + PartialEq + std::fmt::Debug,
{
    let json = serde_json::to_value(value).unwrap();
    assert_eq!(&serde_json::from_value::<T>(json.clone()).unwrap(), value);
    json
}

#[test]
fn a_request_is_tagged_integrations_then_its_name() {
    let json = round_trip(&Request::Integrations(IntegrationsRequest::LinearSignOut {
        account: account(),
    }));
    assert_eq!(
        json,
        json!({"type": "integrations", "integrations": "linear_sign_out", "account": ACCOUNT})
    );
    let json = round_trip(&Request::Integrations(
        IntegrationsRequest::ListSecretRows {
            scope: SecretScope::App,
        },
    ));
    assert_eq!(json["scope"], json!({"scope": "app"}));
}

#[test]
fn a_secret_goes_down_as_text_and_never_shows_in_debug() {
    let request = IntegrationsRequest::SetSecretRow {
        scope: SecretScope::App,
        name: "API_KEY".to_owned(),
        value: SecretValue::new("hunter22".to_owned()),
    };
    let json = round_trip(&request);
    assert_eq!(json["value"], "hunter22");
    assert!(!format!("{request:?}").contains("hunter22"));
}

#[test]
fn answers_updates_and_failures_carry_their_tags() {
    let json = round_trip(&Response::Integrations(IntegrationsResponse::Freshness {
        freshness: Vec::new(),
    }));
    assert_eq!(json["integrations"], "freshness");
    let json = round_trip(&Update::Integrations(IntegrationsUpdate::Trackers {
        upserts: Vec::new(),
        removed: vec![TrackerKey::Github {
            repo: "o/n".to_owned(),
            number: 3,
        }],
        freshness: Vec::new(),
    }));
    assert_eq!(json["integrations"], "trackers");
    let json = round_trip(&Failure::Integrations(
        IntegrationsFailure::KeyringUnavailable {
            keyring: KeyringProblem::Locked,
        },
    ));
    assert_eq!(json["problem"], "keyring_unavailable");
    assert_eq!(
        serde_json::to_value(KeyringState::Keychain).unwrap(),
        json!({"keyring": "keychain"})
    );
    assert_eq!(
        serde_json::to_value(KeyringState::Unavailable {
            problem: KeyringProblem::NoKeyring
        })
        .unwrap(),
        json!({"keyring": "unavailable", "problem": "no_keyring"})
    );
}

#[test]
fn a_workspace_can_come_from_a_linear_issue() {
    let json = round_trip(&SourceRequest::LinearIssue {
        account: account(),
        issue: LinearIssueId::new("issue"),
    });
    assert_eq!(
        json,
        json!({"kind": "linear_issue", "account": ACCOUNT, "issue": "issue"})
    );
}

#[test]
fn only_the_two_subscriptions_subscribe() {
    assert!(IntegrationsRequest::Subscribe.subscribes());
    assert!(IntegrationsRequest::SubscribeTrackers.subscribes());
    assert!(!IntegrationsRequest::RefreshTrackers { force: true }.subscribes());
}
