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
        only_here: None,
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
        freshness: Some(Vec::new()),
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

/// Checks that a Linear integration request, answer or failure preserves its wire fields.
fn wire_round_trip<T>(wire: &Value)
where
    T: serde::Serialize + serde::de::DeserializeOwned,
{
    let value: T = T::deserialize(wire).unwrap();
    assert_eq!(&serde_json::to_value(value).unwrap(), wire);
}

/// Checks the three requests and both successful answers for Linear's script.
#[test]
fn work_on_issue_requests_and_answers_round_trip() {
    for wire in [
        json!({"type": "integrations", "integrations": "open_linear_issue", "identifier": "TSC-419", "work_dir": "/checkout"}),
        json!({"type": "integrations", "integrations": "open_linear_issue", "identifier": "TSC-419", "work_dir": null}),
        json!({"type": "integrations", "integrations": "open_linear_issue", "identifier": "TSC-419", "work_dir": null, "account": "00000000-0000-0000-0000-000000000001"}),
        json!({"type": "integrations", "integrations": "linear_script"}),
        json!({"type": "integrations", "integrations": "set_up_linear_script", "replace": true}),
        json!({"type": "integrations", "integrations": "resolve_linear_issue", "identifier": "TSC-419"}),
        json!({"type": "integrations", "integrations": "resolve_linear_issue", "identifier": "TSC-419", "account": ACCOUNT}),
    ] {
        wire_round_trip::<Request>(&wire);
    }

    let legacy: Request = serde_json::from_value(
        json!({"type": "integrations", "integrations": "set_up_linear_script"}),
    )
    .unwrap();
    assert_eq!(
        serde_json::to_value(legacy).unwrap(),
        json!({"type": "integrations", "integrations": "set_up_linear_script", "replace": false}),
    );

    wire_round_trip::<Response>(&json!({
        "type": "integrations", "integrations": "linear_issue_opened", "workspace": ACCOUNT,
        "created": true, "shown": false
    }));
    wire_round_trip::<Response>(&json!({
        "type": "integrations", "integrations": "linear_issue_resolved", "account": ACCOUNT,
        "issue": "issue-1"
    }));
    for kind in [
        json!({"kind": "missing"}),
        json!({"kind": "ensemblr"}),
        json!({"kind": "other_ensemblr", "path": "/old/ensemblr"}),
        json!({"kind": "other", "path": "/other"}),
        json!({"kind": "unreadable"}),
    ] {
        wire_round_trip::<Response>(&json!({
            "type": "integrations", "integrations": "linear_script",
            "state": {"path": "/home/user/.linear/coding-tools.json", "kind": kind}
        }));
    }
}

/// Checks the refusal codes and their arguments for Linear's script.
#[test]
fn work_on_issue_failures_round_trip() {
    for wire in [
        json!({"code": "integrations", "problem": "linear_issue_not_found", "identifier": "TSC-419"}),
        json!({"code": "integrations", "problem": "linear_script_other_command", "path": "/bin/custom"}),
        json!({"code": "integrations", "problem": "linear_issue_ambiguous", "identifier": "TSC-419"}),
        json!({"code": "integrations", "problem": "no_project_for_issue", "identifier": "TSC-419"}),
        json!({"code": "integrations", "problem": "several_projects_for_issue", "identifier": "TSC-419", "projects": [ACCOUNT]}),
        json!({"code": "integrations", "problem": "linear_script_unreadable", "path": "/home/user/.linear/coding-tools.json"}),
    ] {
        wire_round_trip::<Failure>(&wire);
    }
}

/// Checks the live and held Linear updates, including a subscription without a held update.
#[test]
fn work_on_issue_control_events_round_trip() {
    use ensemblr_protocol::ControlResponse;

    for update in [
        json!({"kind": "opened", "workspace": ACCOUNT, "seed": true}),
        json!({
            "kind": "refused", "identifier": "TSC-419",
            "failure": {"code": "integrations", "problem": "no_project_for_issue", "identifier": "TSC-419"}
        }),
    ] {
        wire_round_trip::<Update>(
            &json!({"type": "control", "control": "work_on_issue", "update": update}),
        );
        wire_round_trip::<Response>(&json!({
            "type": "control", "control": "subscribed", "pending": [], "notifications": [], "work_on_issue": update
        }));
    }

    let response: Response = serde_json::from_value(json!({
        "type": "control", "control": "subscribed", "pending": []
    }))
    .unwrap();
    assert_eq!(
        response,
        Response::Control(ControlResponse::Subscribed {
            pending: Vec::new(),
            notifications: Vec::new(),
            work_on_issue: None,
        })
    );
}

/// Pins the bytes of one account's editor tables. The Rust names are
/// neutral (`containers`, `ContainerChoice`); the wire keeps Linear's, so an
/// older daemon or app on the other end reads and writes the same JSON.
#[test]
fn issue_metadata_keeps_its_linear_wire_bytes() {
    let head = format!(r#"{{"account":"{ACCOUNT}","#);
    let wire = [
        head.as_str(),
        r#""viewer":{"id":"u1","name":"Ada"},"#,
        r#""teams":[{"id":"t1","key":"ENG","name":"Engineering","#,
        r#""states":[{"id":"s1","name":"In Progress","state":null}]}],"#,
        r#""users":[{"id":"u1","name":"Ada"}],"#,
        r#""projects":[{"id":"p1","name":"Next"}],"#,
        r#""labels":[{"id":"l1","name":"bug"}]}"#,
    ]
    .concat();
    let metadata: ensemblr_protocol::IssueMetadata = serde_json::from_str(&wire).unwrap();
    assert_eq!(metadata.containers[0].key, "ENG");
    assert_eq!(metadata.containers[0].states[0].name, "In Progress");
    assert_eq!(serde_json::to_string(&metadata).unwrap(), wire);
}

/// Verifies link resolution carries both the account and full organization-scoped URL on the wire.
#[test]
fn kaneo_link_resolution_keeps_scope_and_returns_an_opaque_id() {
    let request = Request::Integrations(IntegrationsRequest::ResolveKaneoLink {
        account: ACCOUNT.parse().unwrap(),
        link: "https://kaneo.example/acme/task/ENG-12".into(),
    });
    assert_eq!(
        round_trip(&request),
        json!({"type":"integrations", "integrations":"resolve_kaneo_link", "account":ACCOUNT, "link":"https://kaneo.example/acme/task/ENG-12"})
    );
    let response = Response::Integrations(IntegrationsResponse::KaneoIssueResolved {
        issue: ensemblr_core::integrations::KaneoIssueId::new("opaque-task-id"),
    });
    assert_eq!(
        round_trip(&response),
        json!({"type":"integrations", "integrations":"kaneo_issue_resolved", "issue":"opaque-task-id"})
    );
}
