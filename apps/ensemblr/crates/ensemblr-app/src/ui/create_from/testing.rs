//! A long Backlog for Create from's Issues tab: more issues than the list
//! shows at once, so it scrolls. The scenes and the layout tests share it.

use ensemblr_core::ProjectId;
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
            viewer: None,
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

/// A Linear issue of `organization`, as `(id, name)`, in `project` when it
/// has one, that `taker` takes, through the account numbered `account`.
pub(crate) fn linear_issue(
    number: u32,
    (organization, owner): (&str, &str),
    project: Option<&str>,
    (taker, account): (ProjectId, u128),
) -> TrackerIssue {
    use ensemblr_core::integrations::{LinearAccountId, TrackerAccountRef};

    TrackerIssue {
        key: TrackerKey::Linear {
            organization: LinearOrganizationId::new(organization),
            issue: LinearIssueId::new(format!("{organization}-issue-{number}")),
        },
        identifier: format!("{}-{number}", owner[..2].to_uppercase()),
        title: format!("{owner} issue {number}"),
        url: format!("https://linear.app/{organization}/issue/{number}"),
        container: Some(
            TeamRef {
                id: LinearTeamId::new("team"),
                key: owner[..2].to_uppercase(),
            }
            .into(),
        ),
        project_name: project.map(str::to_owned),
        priority: 2,
        state: IssueState::Unstarted,
        state_name: String::new(),
        assignee: None,
        viewer: None,
        owner: Some(owner.to_owned().into()),
        account: Some(TrackerAccountRef::Linear(LinearAccountId::from_uuid(
            uuid::Uuid::from_u128(account),
        ))),
        takers: vec![taker],
        updated_at: format!("2026-10-{:02}T11:00:00Z", 1 + number % 28),
    }
}

/// A Kaneo issue of `organization`, as `(id, name)`, in the project
/// `(id, name)`, that `taker` takes, through the account numbered `account`.
pub(crate) fn kaneo_issue(
    number: u32,
    (organization, owner): (&str, &str),
    (project, project_name): (&str, &str),
    (taker, account): (ProjectId, u128),
) -> TrackerIssue {
    use ensemblr_core::integrations::{
        IssueContainer, IssueOwner, KaneoAccountId, KaneoOrganizationId, TrackerAccountRef,
    };

    TrackerIssue {
        key: TrackerKey::Kaneo {
            organization: KaneoOrganizationId::new(organization),
            key: format!("KAN-{number}"),
        },
        identifier: format!("KAN-{number}"),
        title: format!("{owner} task {number}"),
        url: format!("https://kaneo.example/{organization}/task/KAN-{number}"),
        container: Some(IssueContainer {
            id: project.to_owned(),
            key: "KAN".to_owned(),
            name: project_name.to_owned(),
        }),
        project_name: Some(project_name.to_owned()),
        priority: 3,
        state: IssueState::Unstarted,
        state_name: "To do".to_owned(),
        assignee: None,
        viewer: None,
        owner: Some(IssueOwner {
            id: organization.to_owned(),
            name: owner.to_owned(),
        }),
        account: Some(TrackerAccountRef::Kaneo(KaneoAccountId::from_uuid(
            uuid::Uuid::from_u128(account),
        ))),
        takers: vec![taker],
        updated_at: format!("2026-10-{:02}T09:00:00Z", 1 + number % 28),
    }
}

/// A GitHub issue `taker`'s repository takes.
pub(crate) fn github_issue(number: u64, taker: ProjectId) -> TrackerIssue {
    TrackerIssue {
        key: TrackerKey::Github {
            repo: "o/r".to_owned(),
            number,
        },
        identifier: format!("#{number}"),
        title: "Slow search on large repositories".to_owned(),
        url: format!("https://github.com/o/r/issues/{number}"),
        container: None,
        project_name: None,
        priority: 0,
        state: IssueState::Open,
        state_name: String::new(),
        assignee: None,
        viewer: None,
        owner: None,
        account: None,
        takers: vec![taker],
        updated_at: "2026-10-20T08:00:00Z".to_owned(),
    }
}

/// What one Machine's Backlog holds for `taker`'s repository, with Linear's
/// and Kaneo's issues of several organizations and projects, a Linear issue
/// outside any project and a GitHub issue; `accounts` are this Machine's
/// Linear and Kaneo account numbers.
pub(crate) fn mixed_backlog(taker: ProjectId, accounts: (u128, u128)) -> Vec<TrackerIssue> {
    let (linear, kaneo) = (accounts.0, accounts.1);
    let (acme, orbit) = (("org-acme", "Acme"), ("org-orbit", "Orbit"));
    let (beta, gamma) = (("kan-beta", "Beta"), ("kan-gamma", "Gamma"));
    vec![
        linear_issue(1, acme, Some("Helix"), (taker, linear)),
        linear_issue(2, acme, Some("CVRD"), (taker, linear)),
        linear_issue(3, orbit, Some("Helix"), (taker, linear)),
        linear_issue(9, acme, None, (taker, linear)),
        kaneo_issue(4, beta, ("p-board", "Board"), (taker, kaneo)),
        kaneo_issue(5, beta, ("p-docs", "Docs"), (taker, kaneo)),
        kaneo_issue(6, gamma, ("p-board-2", "Board"), (taker, kaneo)),
        github_issue(12, taker),
    ]
}

/// Makes `issues` all this Machine's Backlog in `app` holds, as a refresh
/// would, through `cx`.
#[cfg(test)]
pub(crate) fn relist(
    app: &gpui::Entity<crate::state::app::AppState>,
    issues: Vec<TrackerIssue>,
    cx: &mut gpui::VisualTestContext,
) {
    cx.update(|_, cx| {
        app.update(cx, |app, cx| {
            crate::state::trackers::receive(
                &mut app.trackers.backlog,
                ensemblr_client::integrations::TrackersEvent::Resubscribed {
                    issues,
                    freshness: Vec::new(),
                },
            );
            cx.notify();
        });
    });
    cx.run_until_parked();
}

/// Brings Studio back in `app` with its clone of the shared repository and a
/// Backlog of `issues`, through `cx`.
#[cfg(test)]
pub(crate) fn reconnect_studio(
    app: &gpui::Entity<crate::state::app::AppState>,
    issues: Vec<TrackerIssue>,
    cx: &mut gpui::VisualTestContext,
) {
    use crate::model::workspaces::testing::{project, workspace};
    use crate::state::app::{AppState, Feed};
    use crate::state::environments::Slot;
    use ensemblr_core::EnvironmentId;

    cx.update(|_, cx| {
        app.update(cx, |app, cx| {
            let mut theirs = project(101, "r");
            theirs.origin = Some("github.com/o/r".to_owned());
            theirs.origin_url = Some("git@github.com:o/r.git".to_owned());
            let feed = Feed::Event(ensemblr_client::WorkspacesEvent::Resubscribed {
                projects: vec![theirs],
                workspaces: vec![workspace(101, 101, "theirs")],
                sessions: Vec::new(),
                harnesses: Vec::new(),
            });
            app.receive_from(Slot::Other(0), feed, cx);
            let studio = EnvironmentId::from_uuid(uuid::Uuid::from_u128(2));
            *app = std::mem::replace(app, AppState::offline()).with_backlog_in(studio, issues);
            cx.notify();
        });
    });
    cx.run_until_parked();
}
