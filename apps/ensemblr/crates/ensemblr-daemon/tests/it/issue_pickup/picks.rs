//! A pickup in a repository whose Issue links the user picked (ADR 0278): the
//! pick goes before the settings file here as it does on the Backlog.

use ensemblr_core::automation::state::AutomationState;
use ensemblr_core::integrations::{IssueLink, IssueSource, LinkChange, LinkKind, LinkTracker};
use ensemblr_linear::fake::Issue;
use ensemblr_protocol::{PickupNotice, PickupReport};

use super::PROMPT;
use super::rig::{Rig, block, linear_issue};
use crate::support::git;

/// The Linear project `Apps`, which only a pick names.
const APPS: &str = "8b0c4a0e-3f61-4a7a-9d0c-0f4a2b7b5e11";

/// A pickup, turned on, of a repository whose file takes the project `Website`
/// of the team `ENG`, over ready issues in `Website`, in `Apps` and in none. The
/// clone has the file too: a pick starts from what the clone's names.
async fn website_and_apps() -> Rig {
    let settings =
        block("work", "Ready", PROMPT) + "[linear]\nteams = [\"ENG\"]\nprojects = [\"Website\"]\n";
    let rig = Rig::new("pickup-done", &settings).await;
    git(&rig.fixture.root, &["pull", "--quiet", "origin", "main"]);
    rig.connect_linear(vec![
        linear_issue(1, "Ready", Some("Website")),
        Issue {
            project: Some((APPS.to_owned(), "Apps".to_owned())),
            ..linear_issue(2, "Ready", None)
        },
        linear_issue(3, "Ready", None),
    ])
    .await;
    rig.enable(rig.project, "work").await;
    rig
}

/// Makes `change` to the Linear links of `rig`'s Project, which turns its pickup
/// off, and turns that on again.
async fn change(rig: &Rig, change: LinkChange) {
    let changed = rig
        .client
        .change_issue_links(rig.project, LinkTracker::Linear, change)
        .await;
    changed.unwrap_or_else(|error| panic!("the pick wasn't kept: {error}"));
    let listed = rig.client.list_automations(rig.project).await;
    let listed = listed.unwrap_or_else(|error| panic!("no list: {error}"));
    assert_eq!(listed.automations[0].state, AutomationState::LinksChanged);
    rig.enable(rig.project, "work").await;
}

/// The identifiers of the issues `report` says were started, in order.
fn started(report: &PickupReport) -> Vec<&str> {
    let mut started: Vec<&str> = report
        .started
        .iter()
        .map(|picked| picked.issue.identifier.as_str())
        .collect();
    started.sort_unstable();
    started
}

/// The links the automation list of `rig` shows, by name and the teams they are
/// narrowed to, with whether the user picked them, and the notices it shows.
async fn shown(rig: &Rig) -> (Vec<(String, bool)>, Vec<PickupNotice>) {
    let listed = rig.client.list_automations(rig.project).await;
    let mut listed = listed.unwrap_or_else(|error| panic!("no list: {error}"));
    let links = listed.links.into_iter().flat_map(|links| {
        let picked = links.picked;
        let rows = links.rows.unwrap_or_default().into_iter();
        rows.map(move |row| {
            let name = row.name.unwrap_or_default();
            (format!("{name} {}", row.teams.join(",")), picked)
        })
    });
    let links = links.collect();
    let pickup = listed.automations.remove(0).pickup;
    let pickup = pickup.unwrap_or_else(|| panic!("no pickup is listed"));
    (links, pickup.notices)
}

#[tokio::test(flavor = "multi_thread")]
async fn a_picked_project_is_picked_up_from_beside_what_the_file_named() {
    let rig = website_and_apps().await;
    let from_file = vec![("Website ENG".to_owned(), false)];
    assert_eq!(shown(&rig).await, (from_file, vec![]));
    let link = IssueLink {
        kind: LinkKind::Project,
        id: APPS.to_owned(),
        name: "Apps".to_owned(),
        teams: Vec::new(),
    };
    change(&rig, LinkChange::Add { link }).await;

    let report = rig.pick("work").await;

    assert_eq!(started(&report), ["ENG-1", "ENG-2"], "{report:#?}");
    assert_eq!(report.notices, []);
    let picked = vec![("Website ENG".to_owned(), true), ("Apps ".to_owned(), true)];
    assert_eq!(shown(&rig).await, (picked, vec![]));
    rig.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn an_emptied_pick_starts_nothing_until_the_file_is_followed_again() {
    let rig = website_and_apps().await;
    rig.labels(&["Ready"]);
    let no_scope = vec![PickupNotice::NoScope {
        tracker: IssueSource::Linear,
    }];
    let website = LinkChange::Remove {
        kind: LinkKind::Project,
        id: "Website".to_owned(),
    };
    change(&rig, website).await;

    let report = rig.pick("work").await;

    assert_eq!(started(&report), Vec::<&str>::new());
    assert_eq!(report.notices, no_scope);
    assert_eq!(shown(&rig).await, (vec![], no_scope));

    change(&rig, LinkChange::FollowFile).await;
    let from_file = vec![("Website ENG".to_owned(), false)];
    assert_eq!(shown(&rig).await, (from_file, vec![]));
    let report = rig.pick("work").await;
    assert_eq!(started(&report), ["ENG-1"], "{report:#?}");
    rig.shutdown().await;
}
