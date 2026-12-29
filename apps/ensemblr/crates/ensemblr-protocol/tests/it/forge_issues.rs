//! GitHub and GitLab issues in the Issues view (ADR 0314): their wire names,
//! their answers, and what old JSON without the new fields means.
#![expect(
    clippy::unwrap_used,
    reason = "the helpers outside #[test] functions fail the test on a broken sample"
)]

use ensemblr_core::forge::Forge;
use ensemblr_core::integrations::{
    IssueContainer, IssueState, KaneoIssueRef, Person, TrackerIssue, TrackerKey,
};
use ensemblr_core::{ProjectId, Source, Tracker};
use ensemblr_protocol::{
    AssigneeTick, BlobPlace, Edit, Failure, ForgeIssueDetail, ForgeIssueField, ForgeIssueList,
    ForgeIssueOutcome, ForgeIssuePatch, ForgeIssueRefusal, ForgeIssueRights, ForgeIssueRow,
    ForgeListing, ForgeRepository, IntegrationsFailure, IntegrationsRequest, IntegrationsResponse,
    IssueDetail, IssuePage, SourceFreshness, SourceProblem, SourceRequest, TrackerSource,
};
use serde_json::{Value, json};

use super::agent::round_trip;

const PAGE: &str = "https://github.com/acme/widgets/issues/42";

/// Returns the wire form of `request` after it survives the trip.
fn sent(request: &IntegrationsRequest) -> Value {
    round_trip(request)
}

/// The Project of the samples.
fn project() -> ProjectId {
    "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d6f".parse().unwrap()
}

/// The repository of the samples.
fn container() -> IssueContainer {
    IssueContainer {
        id: "github.com/acme/widgets".to_owned(),
        key: "acme/widgets".to_owned(),
        name: "widgets".to_owned(),
    }
}

/// A forge row: no account, a repository for a container.
fn row() -> ForgeIssueRow {
    let mia = Person {
        id: "mia".to_owned(),
        name: "Mia Kern".to_owned(),
    };
    ForgeIssueRow {
        issue: TrackerIssue {
            key: TrackerKey::Github {
                repo: "acme/widgets".to_owned(),
                number: 42,
            },
            identifier: "#42".to_owned(),
            title: "Retry uploads".to_owned(),
            url: PAGE.to_owned(),
            container: Some(container()),
            project_name: None,
            priority: 0,
            state: IssueState::Open,
            state_name: String::new(),
            assignee: Some(mia),
            viewer: Some("mia".to_owned()),
            owner: None,
            account: None,
            takers: vec![project()],
            updated_at: "2026-01-02T03:04:05Z".to_owned(),
        },
        id: Some("I_42".to_owned()),
    }
}

/// The same issue in full.
fn detail() -> ForgeIssueDetail {
    let row = row();
    ForgeIssueDetail {
        detail: IssueDetail {
            due_date: None,
            labels: Vec::new(),
            issue: row.issue.clone(),
            state_id: String::new(),
            state_name: String::new(),
            description: Some("Body".to_owned()),
            comments: Vec::new(),
            comments_incomplete: false,
            cycle: None,
            branch_name: None,
        },
        assignees: row.issue.assignee.iter().cloned().collect(),
        assignable: row.issue.assignee.iter().cloned().collect(),
        may: ForgeIssueRights {
            text: true,
            state: true,
            assignees: false,
        },
        row,
    }
}

#[test]
fn each_request_has_its_name_and_leaves_out_what_it_does_not_say() {
    let forced = IntegrationsRequest::ForgeIssues {
        force: true,
        seen: None,
    };
    assert_eq!(
        sent(&forced),
        json!({"integrations": "forge_issues", "force": true})
    );
    let following = IntegrationsRequest::ForgeIssues {
        force: false,
        seen: Some(7),
    };
    assert_eq!(
        sent(&following),
        json!({"integrations": "forge_issues", "force": false, "seen": 7})
    );
    assert_eq!(
        sent(&IntegrationsRequest::SearchForgeIssues {
            term: "uploads".to_owned(),
            forge: None,
            repository: None,
        }),
        json!({"integrations": "search_forge_issues", "term": "uploads"})
    );
    assert_eq!(
        sent(&IntegrationsRequest::SearchForgeIssues {
            term: "uploads".to_owned(),
            forge: Some(Forge::Gitlab),
            repository: Some("gitlab.com/acme/api".to_owned()),
        }),
        json!({
            "integrations": "search_forge_issues",
            "term": "uploads",
            "forge": "gitlab",
            "repository": "gitlab.com/acme/api",
        })
    );
    assert_eq!(
        sent(&IntegrationsRequest::ForgeIssue {
            url: PAGE.to_owned()
        }),
        json!({"integrations": "forge_issue", "url": PAGE})
    );
    assert_eq!(
        sent(&IntegrationsRequest::UpdateForgeIssue {
            url: PAGE.to_owned(),
            id: Some("I_42".to_owned()),
            viewer: Some("jo".to_owned()),
            patch: ForgeIssuePatch {
                title: Some(Edit {
                    from: "Old".to_owned(),
                    to: "New".to_owned(),
                }),
                assignee: Some(AssigneeTick {
                    id: "jo".to_owned(),
                    assigned: true,
                }),
                ..ForgeIssuePatch::default()
            },
        }),
        json!({
            "integrations": "update_forge_issue",
            "url": PAGE,
            "id": "I_42",
            "viewer": "jo",
            "patch": {
                "title": {"from": "Old", "to": "New"},
                "assignee": {"id": "jo", "assigned": true},
            },
        })
    );
}

#[test]
fn a_list_keeps_an_empty_failed_and_capped_repository() {
    let list = ForgeIssueList {
        rows: vec![row()],
        sources: vec![SourceFreshness {
            source: TrackerSource::Gitlab {
                project: project(),
                repo: Some("gitlab.com/acme/api".to_owned()),
            },
            fetched_at: None,
            refreshing: false,
            failure: Some(SourceProblem::GlabFailed),
            failure_since: Some(1),
        }],
        repositories: vec![ForgeRepository {
            forge: Forge::Github,
            container: container(),
            viewer: Some("jo".to_owned()),
        }],
        cut: vec![container().id],
    };

    let json = round_trip(&IntegrationsResponse::ForgeIssues { list });

    assert_eq!(json["list"]["rows"][0]["id"], json!("I_42"));
    assert_eq!(json["list"]["repositories"][0]["forge"], json!("github"));
    assert_eq!(json["list"]["repositories"][0]["viewer"], json!("jo"));
    assert_eq!(json["list"]["cut"], json!(["github.com/acme/widgets"]));
}

#[test]
fn a_listing_says_in_its_type_whether_it_carries_the_list() {
    let list = ForgeIssueList {
        rows: vec![row()],
        ..ForgeIssueList::default()
    };
    let listing = ForgeListing::List { revision: 7, list };

    let json = round_trip(&IntegrationsResponse::ForgeListing { listing });

    assert_eq!(json["integrations"], json!("forge_listing"));
    assert_eq!(json["listing"]["answer"], json!("list"));
    assert_eq!(json["listing"]["revision"], json!(7));
    assert_eq!(json["listing"]["list"]["rows"][0]["id"], json!("I_42"));
    let listing = ForgeListing::Unchanged;
    let json = round_trip(&IntegrationsResponse::ForgeListing { listing });
    assert_eq!(json["listing"], json!({"answer": "unchanged"}));
}

#[test]
fn an_update_answers_which_of_three_things_happened() {
    let answered = |outcome| {
        round_trip(&IntegrationsResponse::ForgeIssueUpdated {
            outcome,
            detail: Box::new(detail()),
        })["outcome"]
            .clone()
    };

    assert_eq!(
        answered(ForgeIssueOutcome::Saved),
        json!({"outcome": "saved"})
    );
    assert_eq!(
        answered(ForgeIssueOutcome::Partly {
            dropped: vec![ForgeIssueField::Assignee, ForgeIssueField::State],
        }),
        json!({"outcome": "partly", "dropped": ["assignee", "state"]})
    );
    assert_eq!(
        answered(ForgeIssueOutcome::Conflict {
            changed: vec![ForgeIssueField::Title, ForgeIssueField::Description],
        }),
        json!({"outcome": "conflict", "changed": ["title", "description"]})
    );
    round_trip(&IntegrationsResponse::ForgeIssue {
        detail: Box::new(detail()),
    });
}

#[test]
fn a_refusal_says_why() {
    let failure = Failure::Integrations(IntegrationsFailure::ForgeIssue {
        refusal: ForgeIssueRefusal::Unread {
            problem: SourceProblem::GhMissing,
        },
    });

    assert_eq!(
        round_trip(&failure),
        json!({
            "code": "integrations",
            "problem": "forge_issue",
            "refusal": {"why": "unread", "problem": {"problem": "gh_missing"}},
        })
    );
    for refusal in [
        ForgeIssueRefusal::UnknownRepository,
        ForgeIssueRefusal::NotFound,
        ForgeIssueRefusal::NotAnIssue,
        ForgeIssueRefusal::Denied,
    ] {
        round_trip(&refusal);
    }
    assert_eq!(
        round_trip(&ForgeIssueRefusal::SignInChanged),
        json!({"why": "sign_in_changed"})
    );
}

#[test]
fn an_update_and_a_repository_without_their_new_fields_still_read() {
    let update = json!({"integrations": "update_forge_issue", "url": PAGE, "patch": {}});
    let read: IntegrationsRequest = serde_json::from_value(update.clone()).unwrap();
    assert_eq!(
        read,
        IntegrationsRequest::UpdateForgeIssue {
            url: PAGE.to_owned(),
            id: None,
            viewer: None,
            patch: ForgeIssuePatch::default(),
        }
    );
    assert_eq!(round_trip(&read), update);

    let listed =
        json!({"forge": "github", "container": serde_json::to_value(container()).unwrap()});
    let read: ForgeRepository = serde_json::from_value(listed).unwrap();
    assert_eq!(read.viewer, None);
}

#[test]
fn a_picture_is_named_by_its_issue_and_its_address() {
    round_trip(&BlobPlace::ForgeAsset {
        url: PAGE.to_owned(),
        address: "https://github.com/user-attachments/assets/0".to_owned(),
    });
}

#[test]
fn an_issue_source_refuses_an_assigned_issue_unless_it_says_otherwise() {
    let old = json!({"kind": "issue", "number": 42});
    let read: SourceRequest = serde_json::from_value(old.clone()).unwrap();
    assert_eq!(
        read,
        SourceRequest::Issue {
            repo: None,
            number: 42,
            assigned_ok: false,
            id: None,
        }
    );
    assert_eq!(round_trip(&read), old);

    let allowed = SourceRequest::Issue {
        repo: None,
        number: 42,
        assigned_ok: true,
        id: Some("I_42".to_owned()),
    };
    let sent = round_trip(&allowed);
    assert_eq!(sent["assigned_ok"], json!(true));
    assert_eq!(sent["id"], json!("I_42"));
}

/// A source made from an issue of `tracker`.
fn source(tracker: Tracker) -> Source {
    Source::Issue {
        title: "Retry uploads".to_owned(),
        url: PAGE.to_owned(),
        tracker,
    }
}

#[test]
fn a_workspace_names_the_page_of_its_forge_or_kaneo_issue() {
    let page = |id: Option<&str>| {
        Some(IssuePage {
            url: PAGE.to_owned(),
            id: id.map(str::to_owned),
        })
    };
    let kaneo = KaneoIssueRef {
        organization: ensemblr_core::integrations::KaneoOrganizationId::new("acme"),
        issue: ensemblr_core::integrations::KaneoIssueId::new("k1"),
        key: "KAN-1".to_owned(),
        project: ensemblr_core::integrations::KaneoProjectId::new("p1"),
    };

    let github = source(Tracker::Github {
        number: 42,
        id: Some("I_42".to_owned()),
    });
    let gitlab = source(Tracker::Gitlab { iid: 42, id: None });
    assert_eq!(IssuePage::of(&github), page(Some("I_42")));
    assert_eq!(IssuePage::of(&gitlab), page(None));
    assert_eq!(
        IssuePage::of(&source(Tracker::Kaneo(Box::new(kaneo)))),
        page(None)
    );
    assert_eq!(IssuePage::of(&source(Tracker::Other)), None);
    assert_eq!(IssuePage::of(&Source::DefaultBranch), None);
    assert_eq!(round_trip(&page(None).unwrap()), json!({"url": PAGE}));
}
