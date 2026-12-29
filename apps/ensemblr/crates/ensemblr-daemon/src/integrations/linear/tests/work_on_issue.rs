//! Linear's custom script requests against the fake Linear server.

use std::fs;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use ensemblr_core::integrations::{
    IssueLink, LinearIssueId, LinearOrganizationId, LinkChange, LinkKind, LinkTracker,
};
use ensemblr_core::review::merge::LinkedIssue;
use ensemblr_core::{ProjectId, Source, Tracker, WorkspaceId};
use ensemblr_protocol::{
    ControlRequest, ControlResponse, ControlUpdate, Failure, IntegrationsFailure,
    IntegrationsRequest, IntegrationsResponse, Request, RequestId, Response, ServerFrame, Update,
    WorkOnIssue,
};
use tokio::sync::mpsc;

use super::{Fixture, sign_in, world};
use crate::outbox::{ConnectionId, Outbox, Subscriber};
use crate::shared::Shared;

/// Configures `root` to take issues from `team`.
fn takes(root: &Path, team: &str) {
    fs::create_dir_all(root.join(".ensemblr")).unwrap();
    fs::write(
        root.join(".ensemblr/settings.toml"),
        format!("[linear]\nteams = [\"{team}\"]\n"),
    )
    .unwrap();
}

/// Adds a second local repository to `fixture`, returning its Project id.
async fn second_project(fixture: &Fixture) -> (PathBuf, ProjectId) {
    let path = fixture.temp.path().join("other");
    let status = crate::spawn::script(
        &fixture.shared.config,
        "git clone --quiet --local repo other && git -C other remote remove origin",
    )
    .current_dir(fixture.temp.path())
    .status()
    .await
    .unwrap();
    assert!(status.success());
    let response = crate::ops::answer(&fixture.shared, Request::AddProject { path: path.clone() })
        .await
        .unwrap();
    let Response::Project { project } = response else {
        panic!("{response:?}");
    };
    (path, project.id)
}

/// Opens an `identifier` with an optional `work_dir` through the request dispatcher.
async fn open(
    shared: &Arc<Shared>,
    identifier: &str,
    work_dir: Option<PathBuf>,
) -> Result<Response, Failure> {
    crate::ops::answer(
        shared,
        Request::Integrations(IntegrationsRequest::OpenLinearIssue {
            identifier: identifier.to_owned(),
            work_dir,
            account: None,
        }),
    )
    .await
}

/// Opens the named account's issue despite duplicate identifiers and reuses the linked Workspace.
#[tokio::test(flavor = "multi_thread")]
async fn the_issues_view_opens_and_reopens_a_started_issue_in_the_selected_account() {
    let (fake, fixture) = world().await;
    let shared = &fixture.shared;
    sign_in(shared, &fake, "org-a").await;
    let account = sign_in(shared, &fake, "org-b").await;
    fake.seed(super::org(
        "org-b",
        "Bolt",
        "team-b",
        vec![super::issue("b-1", "ENG-1", "team-b", "started", 4)],
    ));
    let request = Request::Integrations(IntegrationsRequest::OpenLinearIssue {
        identifier: "ENG-1".to_owned(),
        work_dir: Some(fixture.temp.path().join("repo")),
        account: Some(account),
    });
    let (_, mut feed) = subscribe(shared, 1, true);
    let (workspace, created, shown) =
        opened(&crate::ops::answer(shared, request.clone()).await.unwrap());
    assert!(created);
    assert!(!shown);
    {
        let records = shared.state.records();
        let source = &records.workspaces[&workspace].workspace.source;
        assert!(
            matches!(source, Source::Issue { tracker: Tracker::Linear(linked), .. }
            if linked.organization.as_str() == "org-b" && linked.issue.as_str() == "b-1")
        );
    }
    assert_eq!(
        opened(&crate::ops::answer(shared, request).await.unwrap()),
        (workspace, false, false)
    );
    assert!(matches!(
        feed.try_recv(),
        Err(mpsc::error::TryRecvError::Empty)
    ));
}

/// An issue the batch of a live Workspace holds gets no second one.
#[tokio::test(flavor = "multi_thread")]
async fn an_issue_a_batch_holds_opens_the_batchs_workspace() {
    let (fake, fixture) = world().await;
    let shared = &fixture.shared;
    sign_in(shared, &fake, "org-a").await;
    takes(&fixture.temp.path().join("repo"), "ENG");
    let (made, _, _) = opened(&open(shared, "ENG-2", None).await.unwrap());
    {
        let mut records = shared.state.records_mut();
        let source = records.workspaces[&made].workspace.source.clone();
        let Source::Issue { url, tracker, .. } = source else {
            panic!("{source:?}");
        };
        let archived = records.workspaces.get_mut(&made).unwrap();
        archived.workspace.lifecycle = ensemblr_core::Lifecycle::Archived;
        let batch = records.workspaces.get_mut(&fixture.workspace).unwrap();
        batch.workspace.issues = vec![LinkedIssue { url, tracker }];
    }

    assert_eq!(
        opened(&open(shared, "ENG-2", None).await.unwrap()),
        (fixture.workspace, false, false)
    );
}

/// Registers an app with connection `id` to `shared`, returning its snapshot and live feed.
/// A `local` app is connected through this Machine's socket.
fn subscribe(
    shared: &Arc<Shared>,
    id: u64,
    local: bool,
) -> (Option<WorkOnIssue>, mpsc::Receiver<ServerFrame>) {
    let (sender, received) = mpsc::channel(16);
    let response = crate::control::subscribe(
        shared,
        &ControlRequest::Subscribe,
        Subscriber::new(RequestId(1), Outbox::new(ConnectionId(id), sender)),
        local,
    )
    .unwrap();
    let Response::Control(ControlResponse::Subscribed { work_on_issue, .. }) = response else {
        panic!("{response:?}");
    };
    (work_on_issue, received)
}

/// Reads the Workspace id, creation flag and delivery flag from a successful `answer`.
fn opened(answer: &Response) -> (WorkspaceId, bool, bool) {
    let Response::Integrations(IntegrationsResponse::LinearIssueOpened {
        workspace,
        created,
        shown,
    }) = answer
    else {
        panic!("{answer:?}");
    };
    (*workspace, *created, *shown)
}

/// Verifies that only local apps receive Linear updates, including a held seed,
/// and that reopening never sends the seed twice.
#[tokio::test(flavor = "multi_thread")]
async fn opens_a_linear_workspace_and_reopens_it_without_seeding_again() {
    let (fake, fixture) = world().await;
    let shared = &fixture.shared;
    sign_in(shared, &fake, "org-a").await;
    takes(&fixture.temp.path().join("repo"), "ENG");

    let (held, mut fleet) = subscribe(shared, 3, false);
    assert_eq!(held, None);
    let (workspace, created, shown) = opened(&open(shared, "ENG-2", None).await.unwrap());
    assert!(created);
    assert!(!shown);
    let seed = crate::ops::answer(
        shared,
        Request::Integrations(IntegrationsRequest::IssueSeed { workspace }),
    )
    .await
    .unwrap();
    let Response::Integrations(IntegrationsResponse::Seed {
        prompt,
        attachments,
    }) = seed
    else {
        panic!("{seed:?}");
    };
    assert!(prompt.contains("ENG-2"));
    assert_eq!(attachments.first().unwrap().name, "ENG-2");
    assert_eq!(
        opened(&open(shared, "ENG-2", None).await.unwrap()),
        (workspace, false, false)
    );
    assert!(matches!(
        fleet.try_recv(),
        Err(mpsc::error::TryRecvError::Empty)
    ));
    let (held, mut late_fleet) = subscribe(shared, 4, false);
    assert_eq!(held, None);
    let (held, mut app) = subscribe(shared, 1, true);
    assert_eq!(
        held,
        Some(WorkOnIssue::Opened {
            workspace,
            seed: true
        })
    );
    assert_eq!(subscribe(shared, 2, true).0, None);
    assert_eq!(
        opened(&open(shared, "ENG-2", None).await.unwrap()),
        (workspace, false, true)
    );
    let live = app.try_recv().unwrap();
    assert!(matches!(live,
        ServerFrame::Update {
            update: Update::Control(ControlUpdate::WorkOnIssue {
                update: WorkOnIssue::Opened { workspace: held, seed: false },
            }), ..
        } if held == workspace
    ));
    for remote in [&mut fleet, &mut late_fleet] {
        assert!(matches!(
            remote.try_recv(),
            Err(mpsc::error::TryRecvError::Empty)
        ));
    }
}

/// A Workspace whose start was interrupted and that has no Session holds no
/// issue, neither as its own nor in its batch.
#[tokio::test(flavor = "multi_thread")]
async fn an_interrupted_workspace_without_a_session_holds_no_issue() {
    let (fake, fixture) = world().await;
    let shared = &fixture.shared;
    sign_in(shared, &fake, "org-a").await;
    takes(&fixture.temp.path().join("repo"), "ENG");
    let (made, _, _) = opened(&open(shared, "ENG-2", None).await.unwrap());
    shared.state.note_interrupted(made);

    let (again, created, _) = opened(&open(shared, "ENG-2", None).await.unwrap());

    assert!(created, "the interrupted one is its source's");
    assert_ne!(again, made);
    {
        let mut records = shared.state.records_mut();
        let source = records.workspaces[&again].workspace.source.clone();
        let Source::Issue { url, tracker, .. } = source else {
            panic!("{source:?}");
        };
        let archived = records.workspaces.get_mut(&again).unwrap();
        archived.workspace.lifecycle = ensemblr_core::Lifecycle::Archived;
        let batch = records.workspaces.get_mut(&fixture.workspace).unwrap();
        batch.workspace.issues = vec![LinkedIssue { url, tracker }];
    }
    shared.state.note_interrupted(fixture.workspace);

    let (third, created, _) = opened(&open(shared, "ENG-2", None).await.unwrap());

    assert!(created, "the interrupted batch doesn't hold it");
    assert_ne!(third, fixture.workspace);
}

/// Verifies that a canonicalized folder under either a checkout or a worktree picks its Project.
#[tokio::test(flavor = "multi_thread")]
async fn a_work_dir_matches_a_checkout_or_a_live_workspace_worktree() {
    let (fake, fixture) = world().await;
    let shared = &fixture.shared;
    sign_in(shared, &fake, "org-a").await;
    let (other, second) = second_project(&fixture).await;
    let nested = other.join("nested");
    fs::create_dir(&nested).unwrap();
    let alias = fixture.temp.path().join("alias");
    symlink(&nested, &alias).unwrap();

    let (in_checkout, _, _) = opened(&open(shared, "ENG-1", Some(alias)).await.unwrap());
    let subdir = fixture.worktree.join("nested");
    fs::create_dir(&subdir).unwrap();
    let (in_worktree, _, _) = opened(&open(shared, "ENG-2", Some(subdir)).await.unwrap());

    let records = shared.state.records();
    assert_eq!(records.workspaces[&in_checkout].workspace.project, second);
    assert_eq!(
        records.workspaces[&in_worktree].workspace.project,
        records.workspaces[&fixture.workspace].workspace.project
    );
}

/// Verifies that a matching team takes priority and a folder doesn't bypass team routing.
#[tokio::test(flavor = "multi_thread")]
async fn teams_fallback_requires_one_matching_project_and_path_still_checks_the_team() {
    let (fake, fixture) = world().await;
    let shared = &fixture.shared;
    sign_in(shared, &fake, "org-a").await;
    let root = fixture.temp.path().join("repo");
    let (other, second) = second_project(&fixture).await;
    let identifier = "ENG-1";
    assert!(matches!(
        open(shared, identifier, None).await,
        Err(Failure::Integrations(IntegrationsFailure::SeveralProjectsForIssue {
            projects, ..
        })) if projects.len() == 2 && projects.contains(&second)
    ));
    takes(&other, "team-a");
    let (workspace, _, _) = opened(&open(shared, identifier, None).await.unwrap());
    assert_eq!(
        shared.state.records().workspaces[&workspace]
            .workspace
            .project,
        second
    );

    takes(&root, "OTHER");
    assert!(matches!(
        open(shared, "ENG-2", Some(root.clone())).await,
        Err(Failure::Integrations(
            IntegrationsFailure::IssueNotTaken { .. }
        ))
    ));
    takes(&root, "eng");
    let answer = open(shared, "ENG-2", None).await;
    assert!(matches!(answer, Err(Failure::Integrations(
        IntegrationsFailure::SeveralProjectsForIssue { identifier, projects }
    )) if identifier == "ENG-2" && projects.len() == 2 && projects.contains(&second)));
}

/// Opens issues in the sole Project without team mappings, including an explicit empty list.
#[tokio::test(flavor = "multi_thread")]
async fn falls_back_to_the_sole_project_without_linear_teams() {
    let (fake, fixture) = world().await;
    let shared = &fixture.shared;
    sign_in(shared, &fake, "org-a").await;
    let (other, _) = second_project(&fixture).await;
    takes(&other, "OTHER");
    let (workspace, _, _) = opened(&open(shared, "ENG-1", None).await.unwrap());
    let project = shared.state.records().workspaces[&fixture.workspace]
        .workspace
        .project;
    assert_eq!(
        shared.state.records().workspaces[&workspace]
            .workspace
            .project,
        project
    );

    let root = fixture.temp.path().join("repo");
    takes(&root, "OTHER");
    assert!(matches!(
        open(shared, "ENG-2", None).await,
        Err(Failure::Integrations(
            IntegrationsFailure::NoProjectForIssue { .. }
        ))
    ));
    fs::write(
        root.join(".ensemblr/settings.toml"),
        "[linear]\nteams = []\n",
    )
    .unwrap();
    let (workspace, _, _) = opened(
        &open(shared, "ENG-2", Some(fixture.temp.path().join("missing")))
            .await
            .unwrap(),
    );
    assert_eq!(
        shared.state.records().workspaces[&workspace]
            .workspace
            .project,
        project
    );
}

/// Verifies typed failures and replacement of the held refusal by the most recent request.
#[tokio::test(flavor = "multi_thread")]
async fn missing_and_ambiguous_linear_issues_are_refused_and_the_latest_refusal_is_held() {
    let (fake, fixture) = world().await;
    let shared = &fixture.shared;
    assert_eq!(
        open(shared, "ENG-1", None).await,
        Err(Failure::Integrations(
            IntegrationsFailure::LinearNotConnected
        ))
    );

    sign_in(shared, &fake, "org-a").await;
    assert_eq!(
        open(shared, "ENG-99", None).await,
        Err(Failure::Integrations(
            IntegrationsFailure::LinearIssueNotFound {
                identifier: "ENG-99".to_owned()
            }
        ))
    );

    sign_in(shared, &fake, "org-b").await;
    let failure = Failure::Integrations(IntegrationsFailure::LinearIssueAmbiguous {
        identifier: "ENG-1".to_owned(),
    });
    assert_eq!(open(shared, "ENG-1", None).await, Err(failure.clone()));
    assert_eq!(
        subscribe(shared, 1, true).0,
        Some(WorkOnIssue::Refused {
            identifier: "ENG-1".to_owned(),
            failure,
        })
    );
}

/// Verifies that the next app never sees a Linear update after its 60-second hold.
#[tokio::test]
async fn the_held_linear_update_expires_after_sixty_seconds() {
    let fixture = Fixture::new().await;
    tokio::time::pause();
    let shared = &fixture.shared;
    let failure = open(shared, "ENG-1", None).await.unwrap_err();
    tokio::time::advance(Duration::from_secs(59)).await;
    let (fresh, app) = subscribe(shared, 1, true);
    assert_eq!(
        fresh,
        Some(WorkOnIssue::Refused {
            identifier: "ENG-1".to_owned(),
            failure,
        })
    );
    drop(app);
    assert!(open(shared, "ENG-2", None).await.is_err());
    tokio::time::advance(Duration::from_secs(60)).await;
    assert_eq!(subscribe(shared, 2, true).0, None);
}

/// Verifies that both script requests operate on the daemon's injected home.
#[tokio::test]
async fn script_requests_read_and_write_the_injected_home() {
    use ensemblr_protocol::LinearScriptKind;

    let fixture = Fixture::with_config(|config| {
        config.harness_homes.home = config.places.config_dir.join("test-home");
    })
    .await;
    let shared = &fixture.shared;
    let file = shared
        .config
        .harness_homes
        .home
        .join(".linear/coding-tools.json");
    for (request, expected) in [
        (IntegrationsRequest::LinearScript, LinearScriptKind::Missing),
        (
            IntegrationsRequest::SetUpLinearScript { replace: false },
            LinearScriptKind::Ensemblr,
        ),
        (
            IntegrationsRequest::LinearScript,
            LinearScriptKind::Ensemblr,
        ),
    ] {
        let response = crate::ops::answer(shared, Request::Integrations(request))
            .await
            .unwrap();
        let Response::Integrations(IntegrationsResponse::LinearScript { state }) = response else {
            panic!("{response:?}");
        };
        assert_eq!(
            (state.path.as_path(), state.kind),
            (file.as_path(), expected)
        );
    }
    assert!(file.is_file());
}

/// Has `project` follow its settings file's teams no more, and take issues from
/// `link` instead, through the request dispatcher.
async fn pick(shared: &Arc<Shared>, project: ProjectId, team: &str, link: IssueLink) {
    let team = LinkChange::Remove {
        kind: LinkKind::Container,
        id: team.to_owned(),
    };
    for change in [team, LinkChange::Add { link }] {
        let request = Request::Integrations(IntegrationsRequest::ChangeIssueLinks {
            project,
            tracker: LinkTracker::Linear,
            change,
        });
        assert_eq!(
            crate::ops::answer(shared, request).await,
            Ok(Response::Done)
        );
    }
}

/// Verifies that a picked link wins over the settings file, chooses the Project
/// and refuses the issues it doesn't name.
#[tokio::test(flavor = "multi_thread")]
async fn a_picked_link_chooses_the_project_and_refuses_other_issues() {
    let (fake, fixture) = world().await;
    let shared = &fixture.shared;
    fake.put_in_project("a-1", "next", "Ensemblr Next");
    sign_in(shared, &fake, "org-a").await;
    let first = shared.state.records().workspaces[&fixture.workspace]
        .workspace
        .project;
    let (other, second) = second_project(&fixture).await;
    takes(&other, "OTHER");
    takes(&fixture.temp.path().join("repo"), "ENG");
    let next = IssueLink {
        kind: LinkKind::Project,
        id: "next".to_owned(),
        name: "Ensemblr Next".to_owned(),
        teams: Vec::new(),
    };
    pick(shared, second, "OTHER", next.clone()).await;
    pick(
        shared,
        first,
        "ENG",
        IssueLink {
            id: "elsewhere".to_owned(),
            ..next
        },
    )
    .await;

    let (workspace, _, _) = opened(&open(shared, "ENG-1", None).await.unwrap());
    assert_eq!(
        shared.state.records().workspaces[&workspace]
            .workspace
            .project,
        second
    );
    assert!(matches!(
        open(shared, "ENG-2", Some(other)).await,
        Err(Failure::Integrations(IntegrationsFailure::IssueNotTaken { project }))
            if project == second
    ));
}

/// Verifies that an issue cached before its project's id was asked for gets it
/// from the next sync though nothing else about the issue changed.
#[tokio::test(flavor = "multi_thread")]
async fn a_cached_issue_without_its_projects_id_gets_it_from_the_next_sync() {
    let (fake, fixture) = world().await;
    let shared = &fixture.shared;
    for issue in ["a-1", "a-2"] {
        fake.put_in_project(issue, "next", "Ensemblr Next");
    }
    sign_in(shared, &fake, "org-a").await;
    let refresh = || {
        crate::ops::answer(
            shared,
            Request::Integrations(IntegrationsRequest::RefreshTrackers { force: true }),
        )
    };
    refresh().await.unwrap();
    let next = |issue: &str| {
        let organization = LinearOrganizationId::new("org-a");
        super::super::project_of(shared, &organization, &LinearIssueId::new(issue))
            .and_then(|project| project.id)
    };
    shared
        .state
        .store()
        .local(|sql| {
            sql.execute(
                "UPDATE linear_issues SET project_id = NULL WHERE id = 'a-1'",
                [],
            )?;
            Ok(())
        })
        .unwrap();
    assert_eq!((next("a-1"), next("a-2")), (None, Some("next".to_owned())));

    refresh().await.unwrap();

    assert_eq!(next("a-1").as_deref(), Some("next"));
    assert_eq!(next("a-2").as_deref(), Some("next"));
}
