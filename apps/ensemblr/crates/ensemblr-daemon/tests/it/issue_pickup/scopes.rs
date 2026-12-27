//! What a pickup's Linear scope lets in: a name two organizations share and
//! a list that can't be read never widen it.

use ensemblr_core::integrations::IssueSource;
use ensemblr_linear::fake::{Issue, Organization, Team};
use ensemblr_protocol::{PickupNotice, PickupReport, SecretValue};

use super::rig::{Rig, block, linear_issue, organization};
use super::{PROMPT, github_issue, kaneo, on_github, only};

/// The Linear project both organizations call `Website`, in the first one.
const WEBSITE: &str = "8b0c4a0e-3f61-4a7a-9d0c-0f4a2b7b5e11";

/// The team `id` with the key `key`.
fn team(id: &str, key: &str) -> Team {
    Team {
        id: id.to_owned(),
        key: key.to_owned(),
        name: key.to_owned(),
    }
}

/// The Linear organization `org-b`, with the team `key` and `issues`.
fn other_organization(key: &str, issues: Vec<Issue>) -> Organization {
    Organization {
        id: "org-b".to_owned(),
        name: "Other".to_owned(),
        url_key: "other".to_owned(),
        viewer: ("org-b-viewer".to_owned(), "Other viewer".to_owned()),
        teams: vec![team("team-b", key)],
        issues,
    }
}

/// Two organizations with a project `Website` each, the second's with no
/// ready issue, claimed by a block whose `[linear] projects` is `projects`.
async fn two_websites(projects: &str) -> (Rig, PickupReport) {
    let settings = block("work", "Ready", PROMPT)
        + &format!("[linear]\nteams = [\"ENG\", \"API\"]\nprojects = {projects}\n");
    let rig = Rig::new("pickup-done", &settings).await;
    let website = |id: &str| Some((id.to_owned(), "Website".to_owned()));
    rig.connect_linear(vec![Issue {
        project: website(WEBSITE),
        ..linear_issue(1, "Ready", None)
    }])
    .await;
    let not_ready = Issue {
        id: "b-1".to_owned(),
        identifier: "API-1".to_owned(),
        team_id: "team-b".to_owned(),
        project: website("5c1f8e0e-6f0f-4f0e-8a50-54b6f3f6b0aa"),
        ..linear_issue(1, "Later", None)
    };
    rig.connect_organization(other_organization("API", vec![not_ready]))
        .await;
    rig.enable(rig.project, "work").await;
    let report = rig.pick("work").await;
    (rig, report)
}

#[tokio::test(flavor = "multi_thread")]
async fn a_linear_project_name_two_organizations_have_starts_nothing() {
    let (rig, report) = two_websites("[\"Website\"]").await;

    assert_eq!(report.started, []);
    assert_eq!(
        report.notices,
        [PickupNotice::Ambiguous {
            tracker: IssueSource::Linear,
            key: "Website".to_owned(),
        }]
    );
    rig.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_linear_project_claimed_by_its_id_is_picked_up_from() {
    let (rig, report) = two_websites(&format!("[\"{WEBSITE}\"]")).await;

    assert_eq!(only(&report).issue.identifier, "ENG-1");
    assert_eq!(report.notices, []);
    rig.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_team_key_past_the_first_page_of_teams_is_still_ambiguous() {
    let keys: Vec<String> = (1..=60).map(|number| format!("T{number}")).collect();
    let settings = block("work", "Ready", PROMPT) + &format!("[linear]\nteams = {keys:?}\n");
    let rig = Rig::new("pickup-done", &settings).await;
    let in_team = |number: u32, id: &str| Issue {
        team_id: id.to_owned(),
        ..linear_issue(number, "Ready", None)
    };
    rig.connect_organization(Organization {
        teams: keys
            .iter()
            .map(|key| team(&format!("id-{key}"), key))
            .collect(),
        ..organization(vec![in_team(1, "id-T1"), in_team(60, "id-T60")])
    })
    .await;
    rig.connect_organization(other_organization("T60", Vec::new()))
        .await;
    rig.enable(rig.project, "work").await;

    let report = rig.pick("work").await;

    assert_eq!(only(&report).issue.identifier, "ENG-1");
    assert_eq!(
        report.notices,
        [PickupNotice::Ambiguous {
            tracker: IssueSource::Linear,
            key: "T60".to_owned(),
        }]
    );
    rig.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn two_linear_accounts_share_one_budget_of_issues() {
    let settings = block("work", "Ready", PROMPT) + "[linear]\nteams = [\"ENG\", \"API\"]\n";
    let rig = Rig::new("pickup-done", &settings).await;
    let many = || (1..=700).map(|number| linear_issue(number, "Ready", None));
    rig.connect_linear(many().collect()).await;
    let theirs = many().map(|issue| Issue {
        id: issue.id.replace('a', "b"),
        identifier: issue.identifier.replace("ENG", "API"),
        team_id: "team-b".to_owned(),
        ..issue
    });
    rig.connect_organization(other_organization("API", theirs.collect()))
        .await;
    rig.enable(rig.project, "work").await;

    let report = rig.pick("work").await;

    assert_eq!(
        report.notices,
        [PickupNotice::Truncated {
            tracker: IssueSource::Linear,
        }]
    );
    let left = usize::try_from(report.more_left_out).unwrap_or(usize::MAX);
    let read = report.started.len() + report.left_out.len() + left;
    assert_eq!(read, 1000);
    rig.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn linear_projects_that_cannot_be_read_stop_linear_and_no_other_tracker() {
    for malformed in ["\"Website\"", "[\"Website\", 3]", "[3]", "[\"\"]"] {
        let settings = block("work", "Ready", PROMPT)
            + &format!("[linear]\nteams = [\"ENG\"]\nprojects = {malformed}\n");
        let rig = Rig::new("pickup-done", &settings).await;
        on_github(&rig, &[github_issue(42, "Ready")]);
        rig.connect_linear(vec![
            linear_issue(1, "Ready", None),
            linear_issue(2, "Ready", Some("Website")),
        ])
        .await;
        rig.enable(rig.project, "work").await;

        let report = rig.pick("work").await;

        assert_eq!(only(&report).issue.identifier, "#42", "{malformed}");
        let no_scope = [PickupNotice::NoScope {
            tracker: IssueSource::Linear,
        }];
        assert_eq!(report.notices, no_scope, "{malformed}");
        let listed = rig.client.list_automations(rig.project).await;
        let listed = listed.unwrap_or_else(|error| panic!("no list: {error}"));
        let shown = listed.automations[0].pickup.as_ref();
        assert!(
            shown.is_some_and(|pickup| pickup.notices == no_scope),
            "{shown:?}"
        );
        rig.shutdown().await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_connected_kaneo_is_mentioned_only_when_the_file_means_to_use_it() {
    for (table, expected) in [
        ("", vec![]),
        (
            "[kaneo]\nprojects = [3]\n",
            vec![PickupNotice::NoScope {
                tracker: IssueSource::Kaneo,
            }],
        ),
    ] {
        let settings =
            block("work", "Ready", PROMPT) + &format!("[linear]\nteams = [\"ENG\"]\n{table}");
        let rig = Rig::new("pickup-done", &settings).await;
        rig.connect_linear(vec![linear_issue(1, "Ready", None)])
            .await;
        let fake = kaneo().await;
        let key = SecretValue::new("fixture-value".into());
        rig.client
            .kaneo_connect(fake.endpoints.web.clone(), None, key)
            .await
            .unwrap_or_else(|error| panic!("couldn't connect Kaneo: {error}"));
        rig.enable(rig.project, "work").await;

        let report = rig.pick("work").await;

        assert_eq!(only(&report).issue.identifier, "ENG-1", "{table:?}");
        assert_eq!(report.notices, expected, "{table:?}");
        let listed = rig.client.list_automations(rig.project).await;
        let listed = listed.unwrap_or_else(|error| panic!("no list: {error}"));
        let shown = listed.automations[0].pickup.as_ref();
        assert!(
            shown.is_some_and(|pickup| pickup.notices == expected),
            "{table:?}: {shown:?}"
        );
        rig.shutdown().await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn no_linear_projects_take_every_issue_of_the_teams() {
    for list in ["", "projects = []\n"] {
        let settings =
            block("work", "Ready", PROMPT) + &format!("[linear]\nteams = [\"ENG\"]\n{list}");
        let rig = Rig::new("pickup-done", &settings).await;
        rig.connect_linear(vec![
            linear_issue(1, "Ready", None),
            linear_issue(2, "Ready", Some("Website")),
        ])
        .await;
        rig.enable(rig.project, "work").await;

        let report = rig.pick("work").await;

        assert_eq!(report.started.len(), 2, "{list:?}: {report:#?}");
        assert_eq!(report.notices, []);
        rig.shutdown().await;
    }
}
