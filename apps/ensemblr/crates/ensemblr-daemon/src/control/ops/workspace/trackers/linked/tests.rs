//! `getLinkedIssue` for the trackers other than Linear, which the Linear
//! integration's tests cover.

use ensemblr_core::integrations::{
    KaneoIssueId, KaneoIssueRef, KaneoOrganizationId, KaneoProjectId,
};
use ensemblr_core::modes::SessionModes;
use ensemblr_core::workspace::{Source, Tracker};
use serde_json::{Value, json};

use super::linked_issue;
use crate::control::ops::workspace::tests::fixture::Fixture;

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
