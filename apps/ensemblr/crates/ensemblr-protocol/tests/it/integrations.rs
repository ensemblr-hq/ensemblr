//! Phase 14's wire tags, frozen in step 0.
#![expect(
    clippy::unwrap_used,
    reason = "the helpers outside #[test] functions fail the test on a broken sample"
)]

use ensemblr_core::integrations::{
    IssueContainer, IssueLink, KaneoOrganizationId, LinearAccountId, LinearIssueId, LinkChange,
    LinkKind, LinkTracker, SecretScope, TrackerKey,
};
use ensemblr_protocol::{
    Failure, IntegrationsFailure, IntegrationsRequest, IntegrationsResponse, IntegrationsUpdate,
    IssueLinksInfo, KeyringProblem, KeyringState, LinkAccount, LinkChoice, LinkReach, LinkRow,
    LinkSource, LinkState, Listed, Request, Response, SecretValue, SourceRequest, TrackerLinksInfo,
    Update,
};
use serde_json::{Value, json};

use super::agent::round_trip;

const ACCOUNT: &str = "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d6e";

fn account() -> LinearAccountId {
    ACCOUNT.parse().unwrap()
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

/// Returns the link to the Linear project `Desktop`.
fn desktop() -> IssueLink {
    IssueLink {
        kind: LinkKind::Project,
        id: "p1".to_owned(),
        name: "Desktop".to_owned(),
        teams: Vec::new(),
    }
}

#[test]
fn a_change_of_the_issue_links_says_what_the_user_did() {
    let project = "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d6f";
    let sent = |change| {
        let request = IntegrationsRequest::ChangeIssueLinks {
            project: project.parse().unwrap(),
            tracker: LinkTracker::Linear,
            change,
        };
        round_trip(&request)["change"].clone()
    };
    assert_eq!(
        sent(LinkChange::Add { link: desktop() }),
        json!({"change": "add", "link": {"kind": "project", "id": "p1", "name": "Desktop"}})
    );
    assert_eq!(
        sent(LinkChange::Remove {
            kind: LinkKind::Container,
            id: "ENG".to_owned()
        }),
        json!({"change": "remove", "kind": "container", "id": "ENG"})
    );
    assert_eq!(
        sent(LinkChange::FollowFile),
        json!({"change": "follow_file"})
    );
    assert_eq!(sent(LinkChange::Share), json!({"change": "share"}));
}

#[test]
fn the_issue_links_come_back_whole() {
    let nothing = TrackerLinksInfo {
        source: LinkSource::Unreadable,
        this_clone: false,
        rows: Vec::new(),
        choices: Vec::new(),
        accounts: vec![LinkAccount {
            name: "Acme".to_owned(),
            listed: Listed::Failed {
                failure: Failure::Internal,
            },
        }],
        more_projects: false,
    };
    let info = IssueLinksInfo {
        file: ensemblr_protocol::settings::RepoFile::Unparseable { line: 3, column: 7 },
        reach: LinkReach::ThisClone,
        linear: TrackerLinksInfo {
            source: LinkSource::PickedOverFile,
            this_clone: true,
            rows: vec![LinkRow {
                kind: LinkKind::Project,
                id: "p1".to_owned(),
                name: Some("Desktop".to_owned()),
                key: String::new(),
                teams: vec!["ENG".to_owned()],
                organizations: vec!["Acme".to_owned()],
                state: LinkState::Found,
            }],
            choices: vec![LinkChoice {
                link: desktop(),
                key: String::new(),
                organization: "Acme".to_owned(),
                linked: true,
            }],
            ..nothing.clone()
        },
        kaneo: nothing,
    };
    let json = round_trip(&IntegrationsResponse::IssueLinks {
        info: Box::new(info),
    });
    assert_eq!(json["integrations"], "issue_links");
    assert_eq!(json["info"]["reach"], "this_clone");
    assert_eq!(json["info"]["file"]["state"], "unparseable");
}

#[test]
fn an_issues_takers_come_back_whole() {
    let json = round_trip(&IntegrationsRequest::IssueTakers {
        issue: TrackerKey::Kaneo {
            organization: KaneoOrganizationId::new("org"),
            key: "WEB-1".to_owned(),
        },
        container: IssueContainer {
            id: "web".to_owned(),
            key: "WEB".to_owned(),
            name: "Website".to_owned(),
        },
    });
    assert_eq!(json["container"]["id"], "web");
    round_trip(&IntegrationsResponse::IssueTakers {
        projects: vec!["0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d6f".parse().unwrap()],
    });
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
