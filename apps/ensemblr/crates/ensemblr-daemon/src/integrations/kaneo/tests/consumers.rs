//! Repository consumer checks through daemon requests and the Backlog subscription.
use super::*;

/// Verifies explicit repository claims gate Backlog and create-from, and Kaneo seeds retain their chip.
#[tokio::test]
async fn repository_consumers_require_claims_and_seed_kaneo_links() {
    use ensemblr_protocol::{NewWorkspace, Request, SourceRequest};
    let fake = fake().await;
    let fixture = Fixture::new().await;
    let shared = &fixture.shared;
    let account = connect(shared, &fake).await;
    sync::refresh(shared, account, true).await.unwrap();
    let project = shared.state.records().workspaces[&fixture.workspace]
        .workspace
        .project;
    let create = || {
        Request::CreateWorkspace(NewWorkspace {
            id: None,
            project,
            source: SourceRequest::KaneoIssue {
                account,
                issue: KaneoIssueId::new("issue"),
            },
            base: None,
            name: Some("kaneo-consumer".into()),
            prompt: None,
        })
    };
    assert_eq!(consumer_backlog(shared).len(), 1);
    assert_eq!(takers(shared).await, [project]);
    write_settings(&fixture, "[kaneo]\nprojects=['other']\n");
    assert_eq!(takers(shared).await, []);
    assert!(matches!(
        crate::ops::handle(shared, create()).await,
        Err(Failure::Integrations(
            ensemblr_protocol::IntegrationsFailure::IssueNotTaken { .. }
        ))
    ));
    assert_eq!(consumer_backlog(shared), []);
    write_settings(&fixture, "[kaneo]\nprojects=['kan']\n");
    assert_eq!(consumer_backlog(shared).len(), 1);
    let response = crate::ops::handle(shared, create()).await.unwrap();
    let Response::Workspace { summary, .. } = response else {
        panic!("expected Workspace")
    };
    let response = crate::integrations::trackers::handle(
        shared,
        R::IssueSeed {
            workspace: summary.id,
        },
    )
    .await
    .unwrap();
    let Response::Integrations(IntegrationsResponse::Seed {
        prompt,
        attachments,
    }) = response
    else {
        panic!("expected seed")
    };
    assert!(prompt.contains("KAN-1"));
    assert_eq!(
        attachments[0].kind,
        ensemblr_core::attachment::AttachmentKind::KaneoIssue
    );
    assert_eq!(attachments[0].name, "KAN-1");
    assert_eq!(consumer_backlog(shared), []);
    assert_consumer_directive(shared, summary.id).await;
    let source = shared.state.records().workspaces[&summary.id]
        .workspace
        .source
        .clone();
    let linked = ensemblr_core::review::merge::linked_issue(&source).unwrap();
    assert_eq!(
        shared
            .review
            .merge
            .closer(&linked)
            .complete(shared, &linked)
            .await,
        Ok(IssueCloseOut::Closed)
    );
    assert_eq!(fake.column_of("issue").as_deref(), Some("shipped"));
}

/// Verifies duplicate project keys require an id pin and terminal cached rows stay off the Backlog.
#[tokio::test]
async fn repository_claims_refuse_duplicate_keys_and_final_rows() {
    let fake = fake().await;
    fake.set("/project",json!([
        {"id":"project","workspaceId":"org","slug":"KAN","name":"First","createdAt":"x","position":0,"lastTaskNumber":1},
        {"id":"second","workspaceId":"org","slug":"kan","name":"Second","createdAt":"x","position":1,"lastTaskNumber":0}
    ]));
    let fixture = Fixture::new().await;
    let shared = &fixture.shared;
    let account = connect(shared, &fake).await;
    sync::refresh(shared, account, true).await.unwrap();
    write_settings(&fixture, "[kaneo]\nprojects=['kan']\n");
    let mut notices = crate::integrations::linear::tests::follow(shared);
    assert_eq!(consumer_backlog(shared), []);
    assert!(
        crate::integrations::linear::tests::notices(&mut notices)
            .iter()
            .any(|n| matches!(
                n,
                ensemblr_protocol::IntegrationsNotice::KaneoProjectKeyAmbiguous { .. }
            ))
    );
    assert_eq!(
        Implementation.check(shared),
        vec![ensemblr_core::setup::CheckProblem::KaneoKeyAmbiguous { key: "kan".into() }]
    );
    write_settings(&fixture, "[kaneo]\nprojects=['project']\n");
    assert_eq!(consumer_backlog(shared).len(), 1);
    let linked = LinkedIssue {
        url: "http://example.test/issue".into(),
        tracker: Tracker::Kaneo(Box::new(KaneoIssueRef {
            organization: KaneoOrganizationId::new("org"),
            issue: KaneoIssueId::new("issue"),
            key: "KAN-1".into(),
            project: KaneoProjectId::new("project"),
        })),
    };
    let closer = shared.review.merge.closer(&linked);
    assert_eq!(
        closer.complete(shared, &linked).await,
        Ok(IssueCloseOut::Closed)
    );
    assert_eq!(fake.column_of("issue").as_deref(), Some("shipped"));
    assert_eq!(consumer_backlog(shared), []);
}

/// Returns the Projects of `shared` that take the seeded issue, as the chooser of another Machine asks.
async fn takers(shared: &Arc<Shared>) -> Vec<ensemblr_core::ProjectId> {
    let request = R::IssueTakers {
        issue: TrackerKey::Kaneo {
            organization: KaneoOrganizationId::new("org"),
            key: "KAN-1".into(),
        },
        container: IssueContainer {
            id: "project".into(),
            key: "KAN".into(),
            name: String::new(),
        },
    };
    let Response::Integrations(IntegrationsResponse::IssueTakers { projects }) =
        crate::integrations::handle(shared, request).await.unwrap()
    else {
        panic!("expected the takers")
    };
    projects
}

/// Returns the Backlog through the subscription boundary of `shared`.
fn consumer_backlog(shared: &Arc<Shared>) -> Vec<TrackerIssue> {
    let (frames, _received) = tokio::sync::mpsc::channel(64);
    let subscriber = crate::outbox::Subscriber::new(
        ensemblr_protocol::RequestId(912),
        crate::outbox::Outbox::new(crate::outbox::ConnectionId(912), frames),
    );
    let Response::Integrations(IntegrationsResponse::Trackers { issues, .. }) =
        crate::integrations::trackers::subscribe(shared, subscriber)
    else {
        panic!("expected Backlog")
    };
    issues
}

/// Verifies Setup reports missing projects and separates refused specifications from expired credentials.
#[tokio::test]
async fn repository_setup_reports_kaneo_health() {
    use ensemblr_core::setup::CheckProblem;
    let fake = fake().await;
    let fixture = Fixture::new().await;
    let shared = &fixture.shared;
    let account = connect(shared, &fake).await;
    sync::refresh(shared, account, true).await.unwrap();
    write_settings(&fixture, "[kaneo]\nprojects=['missing']\n");
    assert_eq!(
        Implementation.check(shared),
        vec![CheckProblem::KaneoUnreachable {
            project: "missing".into()
        }]
    );
    accounts::state(shared, account, KaneoAccountState::ReconnectRequired).unwrap();
    assert_eq!(
        Implementation.check(shared),
        vec![CheckProblem::KaneoReconnect]
    );
    accounts::state(
        shared,
        account,
        KaneoAccountState::SpecRefused {
            missing: vec!["GET /task/{id}".into()],
            floor: "v2.29.3".into(),
        },
    )
    .unwrap();
    assert_eq!(
        Implementation.check(shared),
        vec![CheckProblem::KaneoSpecRefused]
    );
}

/// Verifies Setup says no account is connected until one is, links or not, and counts
/// an account to connect again though no repository links to Kaneo.
#[tokio::test]
async fn setup_tells_no_account_from_one_to_connect_again() {
    use ensemblr_core::setup::CheckProblem;
    let fake = fake().await;
    let fixture = Fixture::new().await;
    let shared = &fixture.shared;
    assert_eq!(
        Implementation.check(shared),
        vec![CheckProblem::KaneoNotConnected]
    );
    write_settings(&fixture, "[kaneo]\nprojects=['project']\n");
    assert_eq!(
        Implementation.check(shared),
        vec![CheckProblem::KaneoNotConnected]
    );
    write_settings(&fixture, "");
    let account = connect(shared, &fake).await;
    assert_eq!(Implementation.check(shared), vec![]);
    accounts::state(shared, account, KaneoAccountState::ReconnectRequired).unwrap();
    assert_eq!(
        Implementation.check(shared),
        vec![CheckProblem::KaneoReconnect]
    );
}

/// Opens a Session in `workspace` through `shared` and verifies the cached linked-issue moves.
async fn assert_consumer_directive(shared: &Arc<Shared>, workspace: ensemblr_core::WorkspaceId) {
    let session = ensemblr_core::SessionId::from_uuid(uuid::Uuid::now_v7());
    let event = ensemblr_core::events::WorkspaceEvent::SessionOpened {
        session,
        harness: ensemblr_core::HarnessId::Fake,
        model: None,
        thinking: None,
        harness_session: None,
        branch_of: None,
        modes: ensemblr_core::modes::SessionModes::OFF,
        lineage: ensemblr_core::control::Lineage::ROOT,
        worktree: None,
    };
    crate::workspaces::record(shared, workspace, &event, |_| Ok(())).unwrap();
    let text = crate::sessions::modes::preamble(shared, session, None)
        .await
        .text
        .unwrap();
    assert!(text.contains("in-progress"));
    assert!(text.contains("in-review"));
    assert!(text.contains("kaneo_get_issue"));
}

/// Verifies an unscoped repository creates a Kaneo Workspace through the daemon request.
#[tokio::test]
async fn unset_claims_allow_create_from() {
    let fake = fake().await;
    let fixture = Fixture::new().await;
    let shared = &fixture.shared;
    let account = connect(shared, &fake).await;
    let project = shared.state.records().workspaces[&fixture.workspace]
        .workspace
        .project;
    let response = crate::ops::handle(
        shared,
        ensemblr_protocol::Request::CreateWorkspace(ensemblr_protocol::NewWorkspace {
            id: None,
            project,
            source: ensemblr_protocol::SourceRequest::KaneoIssue {
                account,
                issue: KaneoIssueId::new("issue"),
            },
            base: None,
            name: Some("unscoped-kaneo".into()),
            prompt: None,
        }),
    )
    .await;
    assert!(
        matches!(response, Ok(Response::Workspace { .. })),
        "{response:?}"
    );
}

/// Verifies Backlog inclusion follows actual column final flags and the archived slug.
#[tokio::test]
async fn backlog_uses_actual_column_flags() {
    for (slug, final_column, expected) in [
        ("in-review", true, 0),
        ("done", false, 1),
        ("archived", false, 0),
    ] {
        let fake = fake().await;
        fake.set("/column/project", json!([{"id":"state","projectId":"project","name":"State","slug":slug,"position":0,"isFinal":final_column,"createdAt":"x","updatedAt":"x"}]));
        fake.set("/task/issue", json!({"id":"issue","projectId":"project","number":1,"title":"Issue","status":slug,"priority":"high","createdAt":"x"}));
        let fixture = Fixture::new().await;
        let shared = &fixture.shared;
        let account = connect(shared, &fake).await;
        sync::refresh(shared, account, true).await.unwrap();
        write_settings(&fixture, "[kaneo]\nprojects=['project']\n");
        assert_eq!(consumer_backlog(shared).len(), expected, "{slug}");
    }
}

/// Verifies a picked Kaneo link wins over the settings file for the Backlog, and Setup names it as it was called.
#[tokio::test]
async fn a_picked_link_scopes_the_backlog_and_names_a_missing_project() {
    use ensemblr_core::integrations::{IssueLink, LinkChange, LinkKind, LinkTracker};
    use ensemblr_core::setup::CheckProblem;
    let fake = fake().await;
    let fixture = Fixture::new().await;
    let shared = &fixture.shared;
    let account = connect(shared, &fake).await;
    sync::refresh(shared, account, true).await.unwrap();
    write_settings(&fixture, "[kaneo]\nprojects=['other']\n");
    assert_eq!(consumer_backlog(shared), []);
    let project = shared.state.records().workspaces[&fixture.workspace]
        .workspace
        .project;
    let change = |change| {
        crate::integrations::handle(
            shared,
            R::ChangeIssueLinks {
                project,
                tracker: LinkTracker::Kaneo,
                change,
            },
        )
    };
    let add = |id: &str, name: &str| LinkChange::Add {
        link: IssueLink {
            kind: LinkKind::Container,
            id: id.to_owned(),
            name: name.to_owned(),
            teams: Vec::new(),
        },
    };
    let remove = |id: &str| LinkChange::Remove {
        kind: LinkKind::Container,
        id: id.to_owned(),
    };

    change(add("project", "Website")).await.unwrap();
    change(remove("other")).await.unwrap();
    assert_eq!(consumer_backlog(shared).len(), 1);
    assert_eq!(Implementation.check(shared), vec![]);

    change(add("gone", "Old site")).await.unwrap();
    change(remove("project")).await.unwrap();
    assert_eq!(consumer_backlog(shared), []);
    assert_eq!(
        Implementation.check(shared),
        vec![CheckProblem::KaneoUnreachable {
            project: "Old site".into()
        }]
    );
}

/// Verifies that an account with no project in it is read in full once, not each time Settings asks.
#[tokio::test]
async fn an_account_that_lists_nothing_isnt_synced_again_for_each_question() {
    let fake = fake().await;
    fake.set("/project", json!([]));
    let fixture = Fixture::new().await;
    let shared = &fixture.shared;
    let account = connect(shared, &fake).await;
    sync::refresh(shared, account, true).await.unwrap();
    let project = shared.state.records().workspaces[&fixture.workspace]
        .workspace
        .project;
    let asked = fake.requests().len();

    let answer = crate::integrations::handle(shared, R::IssueLinks { project }).await;

    let Ok(Response::Integrations(IntegrationsResponse::IssueLinks { info })) = answer else {
        panic!("expected the links")
    };
    assert_eq!(info.kaneo.accounts.len(), 1);
    assert_eq!(info.kaneo.choices, []);
    assert_eq!(fake.requests().len(), asked);
}

/// Verifies one open Setup subscription hears of a picked project as the account's cache gains it, and of the
/// account's sign-out.
#[tokio::test(flavor = "multi_thread")]
async fn setup_follows_the_cache_and_the_account_a_picked_project_is_reached_through() {
    use crate::integrations::links::tests::{container, kaneo_stands, pick};
    use ensemblr_core::setup::{CheckProblem, CheckState};
    let fake = fake().await;
    let listed = json!([{"id":"project","workspaceId":"org","slug":"KAN","name":"Project","createdAt":"x","position":0,"lastTaskNumber":1}]);
    fake.set("/project", json!([]));
    let node = crate::fleet::tests::node_with(|_| {}).await;
    let shared = node.shared();
    let account = connect(shared, &fake).await;
    sync::refresh(shared, account, true).await.unwrap();
    let (project, _) = node.project(None).await;
    let mut setup = node.client.subscribe_setup().await.unwrap();

    let link = [container("project")];
    pick(shared, project, LinkTracker::Kaneo, Some(&link), 1).await;
    let unreached = CheckProblem::KaneoUnreachable {
        project: link[0].name.clone(),
    };
    kaneo_stands(&mut setup, &CheckState::Warning(unreached)).await;

    fake.set("/project", listed);
    sync::refresh(shared, account, true).await.unwrap();
    kaneo_stands(&mut setup, &CheckState::Passed).await;

    handle(shared, R::KaneoSignOut { account }).await.unwrap();
    let unconnected = CheckState::Warning(CheckProblem::KaneoNotConnected);
    kaneo_stands(&mut setup, &unconnected).await;
}
