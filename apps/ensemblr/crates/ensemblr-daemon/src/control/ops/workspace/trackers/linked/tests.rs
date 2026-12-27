//! `getLinkedIssue` on every tracker.

use std::sync::Arc;

use ensemblr_core::integrations::{
    KaneoIssueId, KaneoIssueRef, KaneoOrganizationId, KaneoProjectId, LinearIssueId,
    LinearIssueRef, LinearOrganizationId, LinearTeamId,
};
use ensemblr_core::modes::SessionModes;
use ensemblr_core::workspace::{Source, Tracker};
use serde_json::{Value, json};

use super::linked_issue;
use crate::control::ops::workspace::tests::fixture::Fixture;
use crate::control::ops::workspace::trackers::double::Double;
use crate::integrations::tracker::TrackerAccounts;

#[tokio::test]
async fn the_linked_issue_is_named_on_every_tracker() {
    let fixture = Fixture::new().await;
    let shared = &fixture.shared;
    let origin = fixture.root(SessionModes::OFF);
    let kaneo = Tracker::Kaneo(Box::new(KaneoIssueRef {
        organization: KaneoOrganizationId::new("org"),
        issue: KaneoIssueId::new("issue"),
        key: "KAN-1".to_owned(),
        project: KaneoProjectId::new("project"),
    }));
    let cases = [
        (kaneo, "kaneo", "KAN-1", json!("org")),
        (
            Tracker::Github {
                number: 4,
                id: None,
            },
            "github",
            "#4",
            Value::Null,
        ),
        (
            Tracker::Gitlab { iid: 7, id: None },
            "gitlab",
            "#7",
            Value::Null,
        ),
    ];
    for (tracker, name, identifier, organization) in cases {
        shared
            .state
            .records_mut()
            .workspaces
            .get_mut(&fixture.workspace)
            .unwrap()
            .workspace
            .source = Source::Issue {
            title: "Fix it".to_owned(),
            url: "https://example.test/issue".to_owned(),
            tracker,
        };
        assert_eq!(
            linked_issue(shared, &origin).await,
            json!({"issue": {
                "tracker": name,
                "identifier": identifier,
                "title": "Fix it",
                "description": null,
                "url": "https://example.test/issue",
                "accountId": null,
                "organization": organization,
            }})
        );
    }
}

#[tokio::test]
async fn a_linear_issue_is_named_whether_or_not_linear_can_be_read() {
    let tracker = Tracker::Linear(Box::new(LinearIssueRef {
        organization: LinearOrganizationId::new("acme"),
        issue: LinearIssueId::new("acme-ENG-1"),
        identifier: "ENG-1".to_owned(),
        team: LinearTeamId::new("eng"),
    }));
    let read = json!({
        "title": "Work on ENG-1",
        "description": "What it is.",
        "url": "https://example.test/issue",
        "accountId": "acme",
    });
    let recorded = |account: Value| {
        json!({
            "title": "Fix it",
            "description": null,
            "url": "https://example.test/issue",
            "accountId": account,
        })
    };
    let cases = [
        (Some(false), read),
        (Some(true), recorded(json!("acme"))),
        (None, recorded(Value::Null)),
    ];
    for (failing, expected) in cases {
        let fixture = Fixture::new().await;
        let shared = &fixture.shared;
        let double = Double {
            accounts: failing
                .map(|_| vec![Double::account("acme", "eng", &["ENG-1"])])
                .unwrap_or_default(),
            issue_failure: failing == Some(true),
            ..Double::default()
        };
        shared
            .control
            .policy
            .workspace
            .linear
            .connect(Arc::new(double) as Arc<dyn TrackerAccounts>);
        shared
            .state
            .records_mut()
            .workspaces
            .get_mut(&fixture.workspace)
            .unwrap()
            .workspace
            .source = Source::Issue {
            title: "Fix it".to_owned(),
            url: "https://example.test/issue".to_owned(),
            tracker: tracker.clone(),
        };
        let reply = linked_issue(shared, &fixture.root(SessionModes::OFF)).await;
        let mut expected = expected;
        expected["tracker"] = json!("linear");
        expected["identifier"] = json!("ENG-1");
        expected["organization"] = json!("acme");
        assert_eq!(reply, json!({ "issue": expected }), "{failing:?}");
    }
}
