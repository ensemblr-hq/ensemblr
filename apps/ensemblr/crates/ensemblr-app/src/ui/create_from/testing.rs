//! A long Backlog for Create from's Issues tab: more issues than the list
//! shows at once, so it scrolls. The scenes and the layout tests share it.

use ensemblr_core::integrations::{
    IssueState, LinearIssueId, LinearOrganizationId, LinearTeamId, TeamRef, TrackerIssue,
    TrackerKey,
};

use crate::model::workspaces::testing::project_id;

/// The issues' titles and their Linear projects.
const ISSUES: [(&str, &str); 14] = [
    (
        "Move the longlane.co.uk redirect from Webflow to Vercel",
        "Long Lane Website",
    ),
    (
        "Link the Helix site to the privacy policy Helix hosts",
        "Helix",
    ),
    (
        "Explore a simplified end-to-end employee app experience",
        "CVRD",
    ),
    (
        "Design data visualizations for the employer admin dashboard",
        "CVRD",
    ),
    ("Resources pages: directory and article template", "Helix"),
    (
        "Deck design for 800 Uptown Park",
        "Lincoln Property Management",
    ),
    (
        "Train the agent on the business pages and PDFs",
        "WeHo Bizdev",
    ),
    ("Train the agent on the business site", "WeHo Bizdev"),
    ("Stream the Board's issues in pages", "Ensemblr Next"),
    ("Cache team keys per organization", "Ensemblr Next"),
    ("Rotate the release signing key", "Ensemblr Next"),
    ("Draw the empty Backlog state", "Ensemblr Next"),
    ("Keep the Board responsive with 500 issues", "Ensemblr Next"),
    (
        "Polish the issue attachment in the first draft",
        "Ensemblr Next",
    ),
];

/// Fourteen Linear issues Project 1 takes: twice what the list shows.
pub(crate) fn long_backlog() -> Vec<TrackerIssue> {
    (200_u32..)
        .zip(ISSUES)
        .map(|(n, (title, project))| TrackerIssue {
            key: TrackerKey::Linear {
                organization: LinearOrganizationId::new("org-acme"),
                issue: LinearIssueId::new(format!("issue-{n}")),
            },
            identifier: format!("AA-{n}"),
            title: title.to_owned(),
            url: format!("https://linear.app/acme/issue/AA-{n}"),
            container: Some(
                TeamRef {
                    id: LinearTeamId::new("team-aa"),
                    key: "AA".to_owned(),
                }
                .into(),
            ),
            project_name: Some(project.to_owned()),
            priority: u8::try_from(n % 5).unwrap_or(0),
            state: IssueState::Unstarted,
            state_name: String::new(),
            assignee: None,
            owner: Some("Acme".to_owned().into()),
            account: None,
            takers: vec![project_id(1)],
            updated_at: format!("2026-10-{:02}T11:00:00Z", 1 + n % 28),
        })
        .collect()
}

/// Two connected Linear organizations for the Issues toolbar.
pub(crate) fn two_organizations() -> crate::model::issues::IssuesModel {
    use ensemblr_client::integrations::{
        IntegrationsInfo, KeyringState, LinearAccountInfo, TrackerAccountState,
    };
    use ensemblr_core::integrations::LinearAccountId;

    let linear = [(1, "org-acme", "Acme"), (2, "org-orbit", "Orbit")]
        .into_iter()
        .map(|(id, organization, name)| LinearAccountInfo {
            capabilities: ensemblr_core::integrations::IssueCapabilities {
                label_filter: true,
                assignee_filter: true,
                search: true,
                create: true,
                update_state: true,
                container_filter: true,
                update_assignee: true,
                update_priority: true,
                comments: true,
                assets: true,
            },
            id: LinearAccountId::from_uuid(uuid::Uuid::from_u128(id)),
            organization: LinearOrganizationId::new(organization),
            organization_name: name.to_owned(),
            url_key: name.to_lowercase(),
            viewer_id: String::new(),
            viewer_name: String::new(),
            state: TrackerAccountState::Connected,
        })
        .collect();
    crate::model::issues::IssuesModel {
        info: Some(IntegrationsInfo {
            kaneo: Vec::new(),
            keyring: KeyringState::Memory,
            linear_client_id: true,
            linear,
            infisical: Vec::new(),
            fleet: None,
        }),
        ..Default::default()
    }
}

/// A second organization shares one issue identifier and project name.
pub(crate) fn multi_org_backlog() -> Vec<TrackerIssue> {
    let mut issues = long_backlog();
    issues.push(TrackerIssue {
        key: TrackerKey::Linear {
            organization: LinearOrganizationId::new("org-orbit"),
            issue: LinearIssueId::new("orbit-helix"),
        },
        owner: Some("Orbit".to_owned().into()),
        title: "Test invitation links in the preview".to_owned(),
        ..issues[1].clone()
    });
    issues
}
