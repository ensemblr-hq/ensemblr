//! What Settings asks for issue pickup: `WritePickup` into a live Workspace's
//! file, and the labels of the repository's forge.
#![expect(
    clippy::unwrap_used,
    reason = "the helpers outside #[test] functions fail the test on a broken fixture"
)]

use std::fs;

use crate::support::{Fixture, add_project, create, git, new_workspace};
use ensemblr_core::automation::declaration::{Action, Automation};
use ensemblr_core::automation::interval::Span;
use ensemblr_core::automation::pickup::{PickupLimit, PickupSettings};
use ensemblr_core::forge::Forge;
use ensemblr_core::settings::{FILE, parse};
use ensemblr_core::{AutomationName, ProjectId};
use ensemblr_daemon::testing::InProcess;
use ensemblr_protocol::{
    AutomationRequest, AutomationResponse, Failure, Request, Response, SourceRequest,
};

/// What the pane edits of `text`.
fn read(text: &str) -> PickupSettings {
    PickupSettings::of(&parse(text).settings)
}

/// `was` with a pickup of `issues` named `implement`.
fn with_pickup(was: &PickupSettings, issues: &str) -> PickupSettings {
    let mut pickups = was.pickups.clone();
    pickups.insert(
        AutomationName::new("implement").unwrap(),
        Automation {
            every: Span::parse_every("15m").unwrap(),
            action: Action::Pickup {
                issues: issues.to_owned(),
                prompt: "/go".to_owned(),
                max_active: PickupLimit::DEFAULT,
                batch: false,
            },
        },
    );
    PickupSettings {
        pickups,
        scope: was.scope.clone(),
    }
}

#[tokio::test]
async fn write_pickup_writes_the_workspace_and_refuses_a_stale_or_unreadable_value() {
    let fixture = Fixture::new();
    let daemon = fixture.open();
    let project = add_project(&daemon, &fixture.root).await.id;
    let (workspace, _) = create(
        &daemon,
        new_workspace(project, SourceRequest::DefaultBranch),
    )
    .await
    .unwrap();
    let file = fixture.worktree(&workspace).join(FILE);
    let checkout = fs::read_to_string(fixture.root.join(FILE)).unwrap();
    let was = read(&fs::read_to_string(&file).unwrap());
    let next = with_pickup(&was, "Ready");
    let write = |was: &PickupSettings, next: &PickupSettings| {
        daemon.request(Request::WritePickup {
            workspace: workspace.id,
            was: was.clone(),
            next: next.clone(),
        })
    };

    write(&was, &next).await.unwrap();
    let written = fs::read_to_string(&file).unwrap();
    assert_eq!(read(&written), next);

    assert_eq!(
        write(&was, &with_pickup(&was, "Other")).await,
        Err(Failure::SettingsChanged)
    );
    assert_eq!(
        write(&next, &with_pickup(&was, " untrimmed ")).await,
        Err(Failure::InvalidRequest {
            field: "next".to_owned()
        })
    );
    assert_eq!(fs::read_to_string(&file).unwrap(), written);
    assert_eq!(
        fs::read_to_string(fixture.root.join(FILE)).unwrap(),
        checkout
    );
    daemon.close();
}

/// `ForgeLabels` for `project`, as names and whether there are more.
async fn labels(daemon: &InProcess, project: ProjectId) -> Result<(Vec<String>, bool), Failure> {
    let request = Request::Automation(AutomationRequest::ForgeLabels { project });
    match daemon.request(request).await? {
        Response::Automation(AutomationResponse::Labels { names, truncated }) => {
            Ok((names, truncated))
        }
        other => panic!("ForgeLabels answered {other:?}"),
    }
}

#[tokio::test]
async fn forge_labels_come_from_gh_and_say_when_there_are_more() {
    let fixture = Fixture::new();
    git(
        &fixture.root,
        &[
            "remote",
            "set-url",
            "origin",
            "https://github.com/octocat/demo.git",
        ],
    );
    let many: Vec<_> = (0..251)
        .map(|at| format!(r#"{{"name":"l{at}"}}"#))
        .collect();
    fs::write(
        fixture.gh.join("labels.json"),
        format!("[{}]", many.join(",")),
    )
    .unwrap();
    let daemon = fixture.open();
    let project = add_project(&daemon, &fixture.root).await.id;

    let (names, truncated) = labels(&daemon, project).await.unwrap();

    assert_eq!((names.len(), truncated), (250, true));
    fs::write(fixture.gh.join("labels.fail"), "boom").unwrap();
    assert!(matches!(
        labels(&daemon, project).await,
        Err(Failure::GhFailed { .. })
    ));
    daemon.close();
}

#[tokio::test]
async fn forge_labels_come_from_glab() {
    let fixture = Fixture::new();
    git(
        &fixture.root,
        &["remote", "set-url", "origin", "https://gitlab.com/a/b.git"],
    );
    fixture.write_api(
        Forge::Gitlab,
        "GET",
        "projects/a%2Fb/labels",
        200,
        None,
        r#"[{"name":"Ready"}]"#,
    );
    let daemon = fixture.open();
    let project = add_project(&daemon, &fixture.root).await.id;

    assert_eq!(
        labels(&daemon, project).await,
        Ok((vec!["Ready".to_owned()], false))
    );
    daemon.close();
}
