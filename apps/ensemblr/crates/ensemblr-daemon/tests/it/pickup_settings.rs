//! What Settings asks for issue pickup: `WriteAutomations` into a live Workspace's
//! file, and the labels of the repository's forge.
#![expect(
    clippy::unwrap_used,
    reason = "the helpers outside #[test] functions fail the test on a broken fixture"
)]

use std::fs;

use crate::support::{Fixture, add_project, create, git, new_workspace};
use ensemblr_core::automation::declaration::{Action, Automation};
use ensemblr_core::automation::interval::Span;
use ensemblr_core::automation::pickup::PickupLimit;
use ensemblr_core::forge::Forge;
use ensemblr_core::settings::{FILE, parse};
use ensemblr_core::{AutomationName, ProjectId};
use ensemblr_daemon::testing::InProcess;
use ensemblr_protocol::{
    AutomationRequest, AutomationResponse, Failure, Request, Response, SourceRequest,
};

/// What the pane edits of `text`.
fn read(text: &str) -> std::collections::BTreeMap<AutomationName, Automation> {
    parse(text).settings.automations
}

/// `was` with a pickup of `issues` named `implement`.
fn with_pickup(
    was: &std::collections::BTreeMap<AutomationName, Automation>,
    issues: &str,
) -> std::collections::BTreeMap<AutomationName, Automation> {
    let mut pickups = was.clone();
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
    pickups
}

#[tokio::test]
async fn write_automations_writes_the_workspace_and_refuses_a_stale_or_unreadable_value() {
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
    let original = format!(
        "{}\n[automations.audit]\ncommand = 'echo hello'\nevery = '1h'\n",
        fs::read_to_string(&file).unwrap()
    );
    fs::write(&file, &original).unwrap();
    let was = read(&original);
    let next = with_pickup(&was, "Ready");
    let write = |was: &std::collections::BTreeMap<AutomationName, Automation>,
                 next: &std::collections::BTreeMap<AutomationName, Automation>| {
        daemon.request(Request::WriteAutomations {
            workspace: workspace.id,
            was: was.clone(),
            next: next.clone(),
        })
    };

    let external = original.replace(
        "[automations.audit]",
        "[linear]\nteams = 42 # preserve\n\n[automations.audit]",
    );
    fs::write(&file, &external).unwrap();
    write(&was, &next).await.unwrap();
    let written = fs::read_to_string(&file).unwrap();
    assert_eq!(read(&written), next);
    assert!(written.contains("teams = 42 # preserve"));
    let invalid = read(&written.replace("command = 'echo hello'", "command = ''"));
    let mut invalid_command = next.clone();
    invalid_command
        .get_mut(&AutomationName::new("audit").unwrap())
        .unwrap()
        .action = Action::Command {
        command: String::new(),
        timeout: Span::DEFAULT_TIMEOUT,
    };
    assert_ne!(invalid, invalid_command);
    assert!(matches!(
        write(&next, &invalid_command).await,
        Err(Failure::InvalidRequest { .. })
    ));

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
    fs::write(&file, written.replace("echo hello", "echo changed")).unwrap();
    assert_eq!(write(&next, &next).await, Err(Failure::SettingsChanged));
    fs::write(&file, "[broken").unwrap();
    assert!(matches!(
        write(&next, &next).await,
        Err(Failure::SettingsUnparseable { .. })
    ));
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
