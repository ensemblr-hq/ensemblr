//! Round-one behavior regressions through the account and client seams.
use super::*;

/// Returns the REST project record for `id` and its issue-numbering prefix.
fn project(id: &str) -> serde_json::Value {
    json!({"id":id,"workspaceId":"org","slug":id,"name":id,"createdAt":"x","position":0,"lastTaskNumber":1})
}
/// Adds one open issue and column to `fake`'s `id` project.
fn seed_project(fake: &FakeKaneo, id: &str) {
    fake.set(&format!("/column/{id}"),json!([{"id":format!("{id}-todo"),"projectId":id,"name":"To do","slug":"to-do","position":0,"isFinal":false,"createdAt":"x","updatedAt":"x"}]));
    fake.set(&format!("/task/{id}-issue"),json!({"id":format!("{id}-issue"),"projectId":id,"number":1,"title":id,"status":"to-do","priority":"high","createdAt":"x"}));
    fake.set(&format!("/revision/{id}"), json!("1"));
}
/// Verifies all three scopes distinguish backlog, active and terminal rows.
#[tokio::test]
async fn scopes_have_distinct_state_membership() {
    let fake = fake().await;
    let fixture = Fixture::with_config(|_| {}).await;
    let account = connect(&fixture.shared, &fake).await;
    for (name, status) in [
        ("backlog", "planned"),
        ("active", "in-progress"),
        ("final", "done"),
    ] {
        fake.set(&format!("/task/{name}"),json!({"id":name,"projectId":"project","number":2,"title":name,"status":status,"priority":"high","createdAt":"x"}));
    }
    sync::refresh(&fixture.shared, account, true).await.unwrap();
    for (scope, count) in [
        (ensemblr_protocol::IssueScope::Unstarted, 2),
        (ensemblr_protocol::IssueScope::Started, 1),
        (ensemblr_protocol::IssueScope::Window, 4),
    ] {
        let result = Implementation
            .issues(
                &fixture.shared,
                &IssueFilter {
                    account: Some(account.into()),
                    scope,
                    ..IssueFilter::default()
                },
                None,
                true,
            )
            .await
            .unwrap();
        assert_eq!(result.rows.len(), count);
    }
}
/// Verifies cached label associations survive independently of the current REST detail labels.
#[tokio::test]
async fn issue_label_associations_are_retained_and_returned() {
    let fake = fake().await;
    let fixture = Fixture::with_config(|_| {}).await;
    let label = json!({"id":"bug","name":"Bug","color":"red","createdAt":"x","updatedAt":"x"});
    fake.set("/label/workspace/org", json!([label.clone()]));
    fake.set("/label/task/issue", json!([label]));
    let account = connect(&fixture.shared, &fake).await;
    sync::refresh(&fixture.shared, account, true).await.unwrap();
    fake.set("/label/task/issue", json!([]));
    let cached = Implementation
        .issue(
            &fixture.shared,
            Some(account.into()),
            "issue",
            ReadDepth::Lookup,
        )
        .await
        .unwrap()
        .wire
        .unwrap();
    assert_eq!(cached.labels[0].id, "bug");
    assert_eq!(cached.labels[0].name, "Bug");
    let current = Implementation
        .issue(
            &fixture.shared,
            Some(account.into()),
            "issue",
            ReadDepth::Detail,
        )
        .await
        .unwrap()
        .wire
        .unwrap();
    assert_eq!(current.labels.len(), 0);
}
/// Verifies a task in a status no column has names that status, as its row does.
#[tokio::test]
async fn a_task_outside_every_column_names_its_status() {
    let fake = fake().await;
    let fixture = Fixture::with_config(|_| {}).await;
    let account = connect(&fixture.shared, &fake).await;
    sync::refresh(&fixture.shared, account, true).await.unwrap();
    fake.set("/task/issue", json!({"id":"issue","projectId":"project","number":1,"title":"Fix the bug","status":"planned","priority":"high","createdAt":"x"}));
    let detail = Implementation
        .issue(
            &fixture.shared,
            Some(account.into()),
            "issue",
            ReadDepth::Detail,
        )
        .await
        .unwrap()
        .wire
        .unwrap();
    assert_eq!(detail.state_name, "planned");
}
/// Verifies authenticated deltas avoid label requests and prune removed projects with metadata.
#[tokio::test(start_paused = true)]
async fn delta_refresh_selects_changed_projects_and_prunes_removed_projects() {
    let fake = fake().await;
    let fixture = Fixture::with_config(|_| {}).await;
    fake.set("/project", json!([project("one"), project("two")]));
    seed_project(&fake, "one");
    seed_project(&fake, "two");
    let account = connect(&fixture.shared, &fake).await;
    sync::refresh(&fixture.shared, account, true).await.unwrap();
    let count = |id: &str| {
        fake.requests()
            .iter()
            .filter(|r| *r == &format!("GET /label/task/{id}-issue"))
            .count()
    };
    let (one, two) = (count("one"), count("two"));
    fake.set("/revision/one", json!("2"));
    tokio::time::advance(std::time::Duration::from_secs(31)).await;
    sync::refresh(&fixture.shared, account, false)
        .await
        .unwrap();
    assert_eq!(count("one"), one);
    assert_eq!(count("two"), two);
    fake.set("/project", json!([project("one")]));
    sync::refresh(&fixture.shared, account, true).await.unwrap();
    let rows = Implementation
        .issues(
            &fixture.shared,
            &IssueFilter {
                account: Some(account.into()),
                ..IssueFilter::default()
            },
            None,
            true,
        )
        .await
        .unwrap()
        .rows;
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].title, "one");
    fake.set("/project", json!([project("one"), project("two")]));
    tokio::time::advance(std::time::Duration::from_secs(31)).await;
    sync::refresh(&fixture.shared, account, false)
        .await
        .unwrap();
    let restored = Implementation
        .issues(
            &fixture.shared,
            &IssueFilter {
                account: Some(account.into()),
                ..IssueFilter::default()
            },
            None,
            true,
        )
        .await
        .unwrap()
        .rows;
    assert_eq!(restored.len(), 2);
    assert!(restored.iter().any(|row| row.title == "two"));
}
/// Verifies a forced full sync remains pending when a partial delta exhausts the request budget.
#[tokio::test(start_paused = true)]
async fn forced_spec_check_survives_a_pending_delta() {
    let fake = fake().await;
    fake.without_rate_headers();
    let fixture = Fixture::with_config(|_| {}).await;
    let account = connect(&fixture.shared, &fake).await;
    sync::refresh(&fixture.shared, account, true).await.unwrap();
    for n in 2..130 {
        fake.set(&format!("/task/issue-{n}"),json!({"id":format!("issue-{n}"),"projectId":"project","number":n,"title":"Issue","status":"to-do","priority":"high","createdAt":"x"}));
    }
    tokio::time::advance(std::time::Duration::from_secs(31)).await;
    fake.advance(std::time::Duration::from_secs(31));
    call::lane(&fixture.shared, account).lock().await.observe(
        tokio::time::Instant::now(),
        left(1),
        None,
    );
    assert!(
        sync::refresh(&fixture.shared, account, false)
            .await
            .is_err()
    );
    fake.drop_operation("GET", "/task/{id}");
    assert!(sync::refresh(&fixture.shared, account, true).await.is_err());
    tokio::time::advance(std::time::Duration::from_secs(60)).await;
    fake.advance(std::time::Duration::from_secs(60));
    assert_eq!(
        sync::refresh(&fixture.shared, account, false)
            .await
            .unwrap_err(),
        problem::shared_failure(ensemblr_protocol::TrackerProblem::SpecRefused)
    );
    assert!(matches!(
        accounts::get(&fixture.shared, account).unwrap().state,
        KaneoAccountState::SpecRefused { .. }
    ));
}
/// Verifies the no-account search preserves the legacy Linear refusal.
#[tokio::test]
async fn empty_registry_search_preserves_linear_not_connected() {
    let fixture = Fixture::with_config(|_| {}).await;
    let result = TrackerRegistry
        .search(&fixture.shared, "ENG-1", &IssueFilter::default())
        .await;
    assert!(matches!(
        result,
        Err(Failure::Integrations(
            ensemblr_protocol::IntegrationsFailure::LinearNotConnected
        ))
    ));
}

/// Verifies an issue removed from a full board snapshot loses its cached label associations.
#[tokio::test]
async fn removed_issue_rows_discard_label_associations() {
    let fake = fake().await;
    let fixture = Fixture::with_config(|_| {}).await;
    let label = json!({"id":"bug","name":"Bug","color":"red","createdAt":"x","updatedAt":"x"});
    fake.set("/label/task/issue", json!([label]));
    let account = connect(&fixture.shared, &fake).await;
    sync::refresh(&fixture.shared, account, true).await.unwrap();
    let cached = Implementation
        .issue(
            &fixture.shared,
            Some(account.into()),
            "issue",
            ReadDepth::Lookup,
        )
        .await
        .unwrap()
        .wire
        .unwrap();
    assert_eq!(cached.labels[0].id, "bug");
    fake.set("/task/issue",json!({"id":"issue","projectId":"project","number":1,"title":"Issue no longer on the board","status":"removed-from-board","priority":"high","createdAt":"x"}));
    sync::refresh(&fixture.shared, account, true).await.unwrap();
    let rows = Implementation
        .issues(
            &fixture.shared,
            &IssueFilter {
                account: Some(account.into()),
                ..IssueFilter::default()
            },
            None,
            true,
        )
        .await
        .unwrap()
        .rows;
    assert_eq!(rows.len(), 0);
    let uncached = Implementation
        .issue(
            &fixture.shared,
            Some(account.into()),
            "issue",
            ReadDepth::Lookup,
        )
        .await
        .unwrap()
        .wire
        .unwrap();
    assert_eq!(uncached.labels.len(), 0);
}

/// Verifies shared control guards reject actual final flags even on otherwise open slugs.
#[tokio::test]
async fn control_writes_refuse_final_and_archived_columns() {
    use ensemblr_control::{Op, OpArgs, args};
    use ensemblr_core::modes::SessionModes;
    for (slug, final_column) in [("in-review", true), ("planned", true), ("archived", false)] {
        let fake = fake().await;
        fake.set("/column/project", json!([{"id":"locked","projectId":"project","name":"Locked","slug":slug,"position":0,"isFinal":final_column,"createdAt":"x","updatedAt":"x"}]));
        let fixture = Fixture::with_config(|_| {}).await;
        let shared = &fixture.shared;
        connect(shared, &fake).await;
        let origin = fixture.root(SessionModes::OFF);
        let call = |op, input| {
            let OpArgs::Workspace(parsed) = args::parse(op, input).unwrap() else {
                panic!("workspace operation");
            };
            crate::control::ops::workspace::run(shared, &origin, parsed)
        };
        assert_eq!(
            call(Op::KaneoGetMetadata, json!({"organization":"org"}))
                .await
                .unwrap()["status"],
            "ok"
        );
        assert_eq!(
            call(Op::KaneoListIssues, json!({"organization":"org"}))
                .await
                .unwrap()["status"],
            "ok"
        );
        let before = fake.requests().len();
        let reply = call(Op::KaneoUpdateIssue, json!({"organization":"org", "issueId":"issue", "stateId":"locked", "title":"must not change"})).await.unwrap();
        assert_eq!(reply["status"], "refused", "{slug}: {reply}");
        assert_ne!(
            call(
                Op::KaneoCreateIssue,
                json!({"organization":"org", "teamId":"project", "title":"must not create"})
            )
            .await
            .unwrap()["status"],
            "ok"
        );
        assert!(
            fake.requests()[before..]
                .iter()
                .all(|request| !request.starts_with("PUT ")
                    && !request.starts_with("POST ")
                    && !request.starts_with("PATCH "))
        );
    }
}

/// Verifies an organization argument confines reads and creates within a multi-organization account.
#[tokio::test]
async fn control_organization_prevents_cross_organization_reads_and_creates() {
    use ensemblr_control::{Op, OpArgs, args};
    use ensemblr_core::modes::SessionModes;
    let fake = fake().await;
    fake.seed(ensemblr_kaneo::model::Organization {
        id: "other".into(),
        name: "Other".into(),
        slug: "other".into(),
        logo: None,
        description: None,
        created_at: "x".into(),
        role: None,
    });
    fake.set("/project", json!([
        {"id":"project","workspaceId":"org","slug":"KAN","name":"Project","createdAt":"x","position":0,"lastTaskNumber":1},
        {"id":"foreign","workspaceId":"other","slug":"OTHER","name":"Foreign","createdAt":"x","position":1,"lastTaskNumber":1}
    ]));
    fake.set("/column/foreign", json!([{"id":"foreign-todo","projectId":"foreign","name":"To do","slug":"to-do","position":0,"isFinal":false,"createdAt":"x","updatedAt":"x"}]));
    fake.set("/task/foreign-issue", json!({"id":"foreign-issue","projectId":"foreign","number":1,"title":"Foreign","status":"to-do","priority":"high","createdAt":"x"}));
    fake.set(
        "/workspace/org/members",
        json!([{"id":"own-user","name":"Own","email":"own@example.test","role":"member"}]),
    );
    fake.set("/workspace/other/members", json!([{"id":"foreign-user","name":"Foreign","email":"foreign@example.test","role":"member"}]));
    fake.set(
        "/label/workspace/org",
        json!([{"id":"own-label","name":"Own","color":"red","createdAt":"x","updatedAt":"x"}]),
    );
    fake.set("/label/workspace/other", json!([{"id":"foreign-label","name":"Foreign","color":"red","createdAt":"x","updatedAt":"x"}]));
    let fixture = Fixture::with_config(|_| {}).await;
    let shared = &fixture.shared;
    connect(shared, &fake).await;
    let origin = fixture.root(SessionModes::OFF);
    let call = |op, input| {
        let OpArgs::Workspace(parsed) = args::parse(op, input).unwrap() else {
            panic!("workspace operation");
        };
        crate::control::ops::workspace::run(shared, &origin, parsed)
    };
    assert_eq!(
        call(Op::KaneoListIssues, json!({"organization":"org"}))
            .await
            .unwrap()["status"],
        "ok"
    );
    assert_eq!(
        call(Op::KaneoGetMetadata, json!({"organization":"other"}))
            .await
            .unwrap()["status"],
        "ok"
    );
    let metadata = call(Op::KaneoGetMetadata, json!({"organization":"org"}))
        .await
        .unwrap();
    assert!(!metadata.to_string().contains("foreign-user"));
    assert!(!metadata.to_string().contains("foreign-label"));
    let before = fake.requests().len();
    assert_ne!(call(Op::KaneoCreateIssue, json!({"organization":"other", "teamId":"foreign", "title":"must list this organization"})).await.unwrap()["status"], "ok");
    for input in [
        json!({"organization":"org", "teamId":"project", "title":"foreign assignee", "assigneeId":"foreign-user"}),
        json!({"organization":"org", "teamId":"project", "title":"foreign label", "labelIds":["foreign-label"]}),
    ] {
        assert_ne!(
            call(Op::KaneoCreateIssue, input).await.unwrap()["status"],
            "ok"
        );
    }
    assert_ne!(
        call(
            Op::KaneoUpdateIssue,
            json!({"organization":"org", "issueId":"issue", "assigneeId":"foreign-user"})
        )
        .await
        .unwrap()["status"],
        "ok"
    );
    assert_eq!(
        call(
            Op::KaneoGetIssue,
            json!({"organization":"org", "issueId":"foreign-issue"})
        )
        .await
        .unwrap()["status"],
        "not-found"
    );
    assert_ne!(
        call(
            Op::KaneoCreateIssue,
            json!({"organization":"org", "teamId":"foreign", "title":"must not create"})
        )
        .await
        .unwrap()["status"],
        "ok"
    );
    assert!(
        fake.requests()[before..]
            .iter()
            .all(|request| !request.starts_with("PUT ")
                && !request.starts_with("POST ")
                && !request.starts_with("PATCH "))
    );
}

/// Verifies a first control detail read warms metadata before checking its organization.
#[tokio::test]
async fn control_cold_issue_read_resolves_its_organization() {
    let fake = fake().await;
    let fixture = Fixture::with_config(|_| {}).await;
    let account = connect(&fixture.shared, &fake).await;
    assert_eq!(
        control::issue(&fixture.shared, account, "org", "issue")
            .await
            .unwrap(),
        "issue"
    );
}

/// Verifies a state cached as open cannot be written after metadata marks it final.
#[tokio::test]
async fn control_cached_open_state_is_revalidated_after_sync() {
    use ensemblr_control::{Op, OpArgs, args};
    use ensemblr_core::modes::SessionModes;
    let fake = fake().await;
    let fixture = Fixture::with_config(|_| {}).await;
    let shared = &fixture.shared;
    let account = connect(shared, &fake).await;
    let origin = fixture.root(SessionModes::OFF);
    let call = |op, input| {
        let OpArgs::Workspace(parsed) = args::parse(op, input).unwrap() else {
            panic!("workspace operation");
        };
        crate::control::ops::workspace::run(shared, &origin, parsed)
    };
    assert_eq!(
        call(Op::KaneoGetMetadata, json!({"organization":"org"}))
            .await
            .unwrap()["status"],
        "ok"
    );
    assert_eq!(
        call(Op::KaneoListIssues, json!({"organization":"org"}))
            .await
            .unwrap()["status"],
        "ok"
    );
    fake.set("/column/project", json!([{"id":"todo","projectId":"project","name":"To do","slug":"to-do","position":0,"isFinal":true,"createdAt":"x","updatedAt":"x"}]));
    sync::refresh(shared, account, true).await.unwrap();
    let before = fake.requests().len();
    for (op, input) in [
        (
            Op::KaneoCreateIssue,
            json!({"organization":"org", "teamId":"project", "title":"no", "stateId":"todo"}),
        ),
        (
            Op::KaneoUpdateIssue,
            json!({"organization":"org", "issueId":"issue", "title":"no", "stateId":"todo"}),
        ),
    ] {
        assert_ne!(call(op, input).await.unwrap()["status"], "ok");
    }
    assert!(
        fake.requests()[before..]
            .iter()
            .all(|request| request.starts_with("GET "))
    );
}

/// Verifies a failed list never grants permission to create in its organization.
#[tokio::test]
async fn control_failed_list_does_not_authorize_creation() {
    use ensemblr_control::{Op, OpArgs, args};
    use ensemblr_core::modes::SessionModes;
    let fake = fake().await;
    let fixture = Fixture::with_config(|_| {}).await;
    let shared = &fixture.shared;
    connect(shared, &fake).await;
    let origin = fixture.root(SessionModes::OFF);
    let call = |op, input| {
        let OpArgs::Workspace(parsed) = args::parse(op, input).unwrap() else {
            panic!("workspace operation");
        };
        crate::control::ops::workspace::run(shared, &origin, parsed)
    };
    assert_eq!(
        call(Op::KaneoGetMetadata, json!({"organization":"org"}))
            .await
            .unwrap()["status"],
        "ok"
    );
    fake.set("/project", json!({"broken":"response"}));
    assert_ne!(
        call(
            Op::KaneoListIssues,
            json!({"organization":"org", "refresh":true})
        )
        .await
        .unwrap()["status"],
        "ok"
    );
    let before = fake.requests().len();
    assert_ne!(
        call(
            Op::KaneoCreateIssue,
            json!({"organization":"org", "teamId":"project", "title":"no"})
        )
        .await
        .unwrap()["status"],
        "ok"
    );
    assert!(
        fake.requests()[before..]
            .iter()
            .all(|request| request.starts_with("GET "))
    );
}

/// Verifies duplicate ticket keys are resolved within each link's organization before Workspace creation.
#[tokio::test]
async fn linked_issue_resolution_preserves_organization_with_duplicate_keys() {
    let fake = fake().await;
    fake.seed(ensemblr_kaneo::model::Organization {
        id: "beta".into(),
        name: "Beta".into(),
        slug: "beta".into(),
        logo: None,
        description: None,
        created_at: "x".into(),
        role: None,
    });
    fake.set("/project", json!([
        {"id":"project","workspaceId":"org","slug":"ENG","name":"Acme","createdAt":"x","position":0,"lastTaskNumber":12},
        {"id":"beta-project","workspaceId":"beta","slug":"ENG","name":"Beta","createdAt":"x","position":1,"lastTaskNumber":12}
    ]));
    fake.set("/task/issue", json!({"id":"issue","projectId":"project","ticketId":"ENG-12","workspaceSlug":"org","number":12,"title":"Acme","status":"to-do","priority":"high","createdAt":"x"}));
    fake.set("/task/beta-issue", json!({"id":"beta-issue","projectId":"beta-project","ticketId":"ENG-12","workspaceSlug":"beta","number":12,"title":"Beta","status":"to-do","priority":"high","createdAt":"x"}));
    let fixture = Fixture::with_config(|_| {}).await;
    let account = connect(&fixture.shared, &fake).await;
    assert!(
        reads::task(&fixture.shared, account, "ENG-12")
            .await
            .is_err()
    );
    for (organization, expected) in [("org", "issue"), ("beta", "beta-issue")] {
        let response = handle(
            &fixture.shared,
            R::ResolveKaneoLink {
                account,
                link: format!("{}/{organization}/task/ENG-12", fake.endpoints.web),
            },
        )
        .await
        .unwrap();
        assert!(
            matches!(response, Response::Integrations(IntegrationsResponse::KaneoIssueResolved { issue }) if issue.as_str() == expected)
        );
    }
}

/// Verifies a full sync replaces organization membership without reconnecting.
#[tokio::test]
async fn sync_refreshes_organization_membership() {
    let fake = fake().await;
    let fixture = Fixture::with_config(|_| {}).await;
    let account = connect(&fixture.shared, &fake).await;
    fake.set(
        "/workspace",
        json!([{"id":"new","name":"New","slug":"new","createdAt":"x"}]),
    );
    fake.set("/project", json!([{"id":"project","workspaceId":"new","slug":"KAN","name":"Project","createdAt":"x","position":0,"lastTaskNumber":1}]));
    sync::refresh(&fixture.shared, account, true).await.unwrap();
    let row = accounts::get(&fixture.shared, account).unwrap();
    assert_eq!(row.organizations.len(), 1);
    assert_eq!(row.organizations[0].id, "new");
    let listed = Implementation
        .issues(
            &fixture.shared,
            &IssueFilter {
                account: Some(account.into()),
                ..IssueFilter::default()
            },
            None,
            true,
        )
        .await
        .unwrap();
    assert_eq!(listed.rows.len(), 1);
    fake.set("/project", json!([]));
    fake.set("/workspace", json!([]));
    sync::refresh(&fixture.shared, account, true).await.unwrap();
    assert_eq!(
        accounts::get(&fixture.shared, account)
            .unwrap()
            .organizations,
        [] as [ensemblr_protocol::KaneoOrganization; 0]
    );
}

/// Verifies search finds every state independently of the list scope.
#[tokio::test]
async fn search_ignores_list_scope() {
    let fake = fake().await;
    let fixture = Fixture::with_config(|_| {}).await;
    let account = connect(&fixture.shared, &fake).await;
    for status in ["planned", "in-progress", "done"] {
        fake.set("/task/issue", json!({"id":"issue","projectId":"project","number":1,"title":"Needle","status":status,"priority":"high","createdAt":"x"}));
        sync::refresh(&fixture.shared, account, true).await.unwrap();
        for scope in [
            ensemblr_protocol::IssueScope::Unstarted,
            ensemblr_protocol::IssueScope::Started,
        ] {
            let found = Implementation
                .search(
                    &fixture.shared,
                    "Needle",
                    &IssueFilter {
                        account: Some(account.into()),
                        scope,
                        ..IssueFilter::default()
                    },
                )
                .await
                .unwrap();
            assert_eq!(found.rows.len(), 1, "{status} {scope:?}");
        }
    }
}

/// Verifies transient health does not invalidate a linked issue's account.
#[tokio::test]
async fn transient_health_preserves_account_resolution() {
    let fake = fake().await;
    let fixture = Fixture::with_config(|_| {}).await;
    let id = connect(&fixture.shared, &fake).await;
    let linked = Tracker::Kaneo(Box::new(KaneoIssueRef {
        organization: KaneoOrganizationId::new("org"),
        issue: KaneoIssueId::new("issue"),
        key: "KAN-1".into(),
        project: KaneoProjectId::new("project"),
    }));
    assert_eq!(
        Implementation.accounts(&fixture.shared)[0].owner.name,
        fake.endpoints.web.trim_start_matches("http://")
    );
    accounts::state(&fixture.shared, id, KaneoAccountState::Unreachable).unwrap();
    assert_eq!(
        Implementation.account_for(&fixture.shared, &linked),
        Some(id.into())
    );
}

/// Verifies a formerly connected instance's refused spec blocks Setup and agent writes despite cached projects.
#[tokio::test]
async fn spec_refusal_blocks_cached_project_health_and_tools() {
    use ensemblr_control::{Op, OpArgs, args};
    use ensemblr_core::{modes::SessionModes, setup::CheckProblem};
    let fake = fake().await;
    let fixture = Fixture::new().await;
    let shared = &fixture.shared;
    let account = connect(shared, &fake).await;
    sync::refresh(shared, account, true).await.unwrap();
    let project = shared.state.records().workspaces[&fixture.workspace]
        .workspace
        .project;
    let root = shared.state.records().projects[&project].place.path.clone();
    std::fs::create_dir_all(root.join(".ensemblr")).unwrap();
    std::fs::write(
        root.join(".ensemblr/settings.toml"),
        "[kaneo]
projects=['project']
",
    )
    .unwrap();
    assert_eq!(Implementation.check(shared), []);
    fake.drop_operation("GET", "/task/{id}");
    assert!(sync::refresh(shared, account, true).await.is_err());
    assert_eq!(
        Implementation.check(shared),
        vec![CheckProblem::KaneoSpecRefused]
    );
    assert_eq!(
        Implementation.accounts(shared)[0].state,
        ensemblr_protocol::TrackerAccountState::ReconnectRequired
    );
    let OpArgs::Workspace(parsed) = args::parse(
        Op::KaneoUpdateIssue,
        json!({"organization":"org","issueId":"issue","title":"must not write"}),
    )
    .unwrap() else {
        panic!("workspace operation");
    };
    let before = fake.requests().len();
    let reply =
        crate::control::ops::workspace::run(shared, &fixture.root(SessionModes::OFF), parsed)
            .await
            .unwrap();
    assert_eq!(reply["status"], "not-connected");
    assert_eq!(fake.requests().len(), before);
}

/// Verifies forced and ordinary continuations reconcile departed membership and recover after an invalidating failure.
#[tokio::test(start_paused = true)]
async fn paused_full_sync_recovers_after_departure() {
    for (force, invalidated) in [(false, false), (true, false), (false, true)] {
        let fake = fake().await;
        fake.without_rate_headers();
        let fixture = Fixture::with_config(|_| {}).await;
        let shared = &fixture.shared;
        let account = connect(shared, &fake).await;
        let lane = call::lane(shared, account);
        {
            let mut budget = lane.lock().await;
            for _ in 0..97 {
                assert_eq!(
                    budget.reserve(
                        tokio::time::Instant::now(),
                        ensemblr_kaneo::pacing::Spender::User
                    ),
                    ensemblr_kaneo::pacing::Decision::Ready
                );
            }
        }
        assert_eq!(
            sync::refresh(shared, account, true).await.unwrap_err(),
            problem::shared_failure(ensemblr_protocol::TrackerProblem::SyncPaused)
        );
        assert!(
            fake.requests()
                .iter()
                .any(|r| r == "GET /project?workspaceId=org")
        );
        tokio::time::advance(std::time::Duration::from_secs(61)).await;
        fake.advance(std::time::Duration::from_secs(61));
        if invalidated {
            fake.fail(ensemblr_kaneo::fake::Failure::Unreachable);
            assert!(sync::refresh(shared, account, false).await.is_err());
            fake.heal();
            sync::refresh(shared, account, false).await.unwrap();
            assert_eq!(
                fake.requests()
                    .iter()
                    .filter(|r| *r == "GET /project?workspaceId=org")
                    .count(),
                2
            );
        }
        let before = fake.requests().len();
        fake.set("/workspace", json!([]));
        fake.set("/project", json!([]));
        sync::refresh(shared, account, force || invalidated)
            .await
            .unwrap();
        assert_eq!(accounts::get(shared, account).unwrap().organizations, []);
        assert_eq!(
            accounts::get(shared, account).unwrap().state,
            KaneoAccountState::Connected
        );
        assert!(
            fake.requests()[before..]
                .iter()
                .any(|r| r == "GET /workspace")
        );
        assert!(
            !fake.requests()[before..]
                .iter()
                .any(|r| r == "GET /workspace/org/members")
        );
    }
}
