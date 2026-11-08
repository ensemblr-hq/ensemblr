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
            team: Some(TeamRef {
                id: LinearTeamId::new("team-aa"),
                key: "AA".to_owned(),
            }),
            project_name: Some(project.to_owned()),
            priority: u8::try_from(n % 5).unwrap_or(0),
            state: IssueState::Unstarted,
            state_name: String::new(),
            assignee: None,
            organization_name: Some("Acme".to_owned()),
            account: None,
            takers: vec![project_id(1)],
            updated_at: format!("2026-10-{:02}T11:00:00Z", 1 + n % 28),
        })
        .collect()
}
