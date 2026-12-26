//! Delivery review regressions through daemon and agent seams.
use super::*;

/// Verifies a failed endpoint change leaves the previous account's credential usable only at its original endpoint.
#[tokio::test]
async fn reconnect_save_failure_preserves_endpoint_credential() {
    let old = fake().await;
    old.expect_bearer("fixture-value");
    let new = fake().await;
    let fixture = Fixture::with_config(|_| {}).await;
    let shared = &fixture.shared;
    let account = connect(shared, &old).await;
    shared.state.store().local(|sql| {
        sql.execute_batch("CREATE TRIGGER refuse_kaneo_save BEFORE INSERT ON kaneo_accounts BEGIN SELECT RAISE(ABORT, 'fixture save failure'); END;")?;
        Ok(())
    }).unwrap();
    assert!(
        handle(
            shared,
            R::KaneoConnect {
                address: old.endpoints.web.clone(),
                api_address: Some(new.endpoints.api.clone()),
                key: SecretValue::new("second-endpoint-fixture".into()),
                kind: KaneoCredentialKind::ApiKey,
                expires_at: None,
            }
        )
        .await
        .is_err()
    );
    let _: ensemblr_kaneo::model::User = call::request(shared, account, "GET", "/user/me", None)
        .await
        .unwrap();
}

/// Verifies both dashboard links and agent detail calls use opaque ids without trying the ticket route.
#[tokio::test]
async fn opaque_ids_resolve_dashboard_and_agent_detail() {
    use ensemblr_control::{Op, OpArgs, args};
    use ensemblr_core::modes::SessionModes;
    let fake = fake().await;
    let fixture = Fixture::with_config(|_| {}).await;
    let account = connect(&fixture.shared, &fake).await;
    let response = handle(
        &fixture.shared,
        R::ResolveKaneoLink {
            account,
            link: format!(
                "{}/dashboard/workspace/org/project/project/task/issue",
                fake.endpoints.web
            ),
        },
    )
    .await;
    assert!(response.is_ok(), "{response:?}");
    let OpArgs::Workspace(parsed) = args::parse(
        Op::KaneoGetIssue,
        json!({"organization":"org","issueId":"issue"}),
    )
    .unwrap() else {
        panic!("workspace operation")
    };
    let reply = crate::control::ops::workspace::run(
        &fixture.shared,
        &fixture.root(SessionModes::OFF),
        parsed,
    )
    .await
    .unwrap();
    assert_eq!(reply["status"], "ok");
    assert!(
        !fake
            .requests()
            .iter()
            .any(|r| r.starts_with("GET /task/by-ticket-id/issue"))
    );
}

/// Verifies a title-only create succeeds through the agent tool after its required list.
#[tokio::test]
async fn title_only_create_uses_valid_body() {
    use ensemblr_control::{Op, OpArgs, args};
    use ensemblr_core::modes::SessionModes;
    let fake = fake().await;
    let fixture = Fixture::with_config(|_| {}).await;
    connect(&fixture.shared, &fake).await;
    let origin = fixture.root(SessionModes::OFF);
    for (op, input) in [
        (Op::KaneoListIssues, json!({"organization":"org"})),
        (
            Op::KaneoCreateIssue,
            json!({"organization":"org","teamId":"project","title":"Minimal"}),
        ),
    ] {
        let OpArgs::Workspace(parsed) = args::parse(op, input).unwrap() else {
            panic!("workspace operation")
        };
        let reply = crate::control::ops::workspace::run(&fixture.shared, &origin, parsed)
            .await
            .unwrap();
        assert_eq!(reply["status"], "ok", "{reply}");
    }
    assert_eq!(
        fake.requests()
            .iter()
            .filter(|r| *r == "POST /task/project")
            .count(),
        1
    );
}

/// Verifies an explicit edit is blocked after spec refusal and allowed only after a passing recheck.
#[tokio::test]
async fn spec_refusal_blocks_explicit_update_and_recovers() {
    let fake = fake().await;
    let fixture = Fixture::with_config(|_| {}).await;
    let shared = &fixture.shared;
    let account = connect(shared, &fake).await;
    sync::refresh(shared, account, true).await.unwrap();
    fake.drop_operation("GET", "/asset/{id}");
    assert!(sync::refresh(shared, account, true).await.is_err());
    let before = fake.requests().len();
    let edit = || R::UpdateIssue {
        account: Some(account.into()),
        issue: LinearIssueId::new("issue"),
        patch: ensemblr_protocol::IssuePatch {
            title: Some("Edited".into()),
            ..Default::default()
        },
    };
    assert!(crate::integrations::handle(shared, edit()).await.is_err());
    assert_eq!(fake.requests().len(), before);
    fake.set("/openapi", json!({"invalid":"contract"}));
    assert!(sync::refresh(shared, account, true).await.is_err());
    let before = fake.requests().len();
    assert!(crate::integrations::handle(shared, edit()).await.is_err());
    assert_eq!(fake.requests().len(), before);
    fake.set("/openapi", serde_json::Value::Null);
    fake.restore_operation("GET", "/asset/{id}");
    let before_recovery = fake
        .requests()
        .iter()
        .filter(|r| *r == "GET /openapi")
        .count();
    sync::refresh(shared, account, true).await.unwrap();
    assert_eq!(
        fake.requests()
            .iter()
            .filter(|r| *r == "GET /openapi")
            .count()
            - before_recovery,
        1
    );
    assert!(crate::integrations::handle(shared, edit()).await.is_ok());
}

/// Verifies an unchanged authenticated hundred-task board refresh consumes no per-task label requests.
#[tokio::test(start_paused = true)]
async fn authenticated_hundred_task_delta_stays_within_budget() {
    let fake = fake().await;
    let fixture = Fixture::with_config(|_| {}).await;
    for number in 2..=100 {
        fake.set(&format!("/task/issue-{number}"),json!({"id":format!("issue-{number}"),"projectId":"project","number":number,"title":"Issue","status":"to-do","priority":"low","createdAt":"x"}));
    }
    let account = connect(&fixture.shared, &fake).await;
    sync::refresh(&fixture.shared, account, true).await.unwrap();
    let before = fake.requests().len();
    tokio::time::advance(std::time::Duration::from_secs(31)).await;
    sync::refresh(&fixture.shared, account, false)
        .await
        .unwrap();
    let requests = fake.requests();
    assert!(requests.len() - before < 10);
    assert!(
        !requests[before..]
            .iter()
            .any(|r| r.starts_with("GET /label/task/"))
    );
}

/// Verifies a created issue survives label quota failure with its identity and failed labels in the reply.
#[tokio::test]
async fn label_failure_returns_created_issue_without_second_post() {
    let fake = fake().await;
    fake.without_rate_headers();
    fake.set(
        "/label/workspace/org",
        json!([{"id":"label","name":"Important","color":"red","createdAt":"x","updatedAt":"x"}]),
    );
    let fixture = Fixture::with_config(|_| {}).await;
    let shared = &fixture.shared;
    let account = connect(shared, &fake).await;
    sync::refresh(shared, account, true).await.unwrap();
    let lane = call::lane(shared, account);
    {
        let mut budget = lane.lock().await;
        let now = tokio::time::Instant::now();
        budget.observe(now, left(1), None);
    }
    let created = port::create(
        shared,
        account,
        &crate::control::ops::workspace::trackers::NewIssue {
            team_id: "project".into(),
            title: "Keep me".into(),
            description: Some("Description".into()),
            state_id: None,
            assignee_id: None,
            priority: None,
            label_ids: vec!["label".into()],
            project_id: None,
        },
    )
    .await;
    assert!(created.is_ok(), "{created:?}");
    let value = serde_json::to_value(created.unwrap()).unwrap();
    assert!(value["id"].as_str().is_some_and(|id| !id.is_empty()));
    assert!(value.to_string().contains("Important"));
    assert_eq!(
        fake.requests()
            .iter()
            .filter(|r| *r == "POST /task/project")
            .count(),
        1
    );
}

/// Verifies the agent receives chronological comments and reports comments excluded by the reply limit.
#[tokio::test]
async fn agent_comments_are_ordered_and_bounded() {
    use ensemblr_control::{Op, OpArgs, args};
    use ensemblr_core::modes::SessionModes;
    let fake = fake().await;
    let fixture = Fixture::with_config(|_| {}).await;
    connect(&fixture.shared, &fake).await;
    let origin = fixture.root(SessionModes::OFF);
    for (id, day) in [("later", "02"), ("earlier", "01")] {
        fake.comment_on("issue",json!({"id":id,"taskId":"issue","userId":"user","content":id,"createdAt":format!("2026-01-{day}T00:00:00Z"),"updatedAt":"x","user":{"name":"User","image":null}}));
    }
    let get = || {
        let OpArgs::Workspace(parsed) = args::parse(
            Op::KaneoGetIssue,
            json!({"organization":"org","issueId":"issue"}),
        )
        .unwrap() else {
            panic!("workspace operation")
        };
        crate::control::ops::workspace::run(&fixture.shared, &origin, parsed)
    };
    let reply = get().await.unwrap();
    assert_eq!(reply["issue"]["comments"][0]["id"], "earlier");
    assert_eq!(reply["issue"]["comments"][1]["id"], "later");
    let mut bare = reply["issue"].clone();
    bare.as_object_mut().unwrap().remove("comments");
    let overhead =
        json!({"id":"boundary","body":"","author":"User","createdAt":"2026-01-03T00:00:00Z"})
            .to_string()
            .len();
    fake.set("/comment/issue",json!([{"id":"boundary","taskId":"issue","userId":"user","content":"x".repeat(ensemblr_control::fit::MAX_AGENT_PAYLOAD_CHARS - bare.to_string().len() - overhead - 10),"createdAt":"2026-01-03T00:00:00Z","updatedAt":"x","user":{"name":"User","image":null}}]));
    let boundary = get().await.unwrap();
    assert!(boundary.to_string().len() <= ensemblr_control::fit::MAX_AGENT_PAYLOAD_CHARS);
    fake.set("/comment/issue", json!([]));
    for number in 3..=12 {
        fake.comment_on("issue",json!({"id":format!("comment-{number}"),"taskId":"issue","userId":"user","content":"x".repeat(9000),"createdAt":format!("2026-01-{number:02}T00:00:00Z"),"updatedAt":"x","user":{"name":"User","image":null}}));
    }
    let reply = get().await.unwrap();
    assert!(reply["omittedComments"].as_u64().unwrap() > 0);
    assert!(reply.to_string().len() <= ensemblr_control::fit::MAX_AGENT_PAYLOAD_CHARS);
    assert_eq!(
        reply["issue"]["comments"]
            .as_array()
            .unwrap()
            .last()
            .unwrap()["id"],
        "comment-12"
    );
}

/// Verifies project discovery resumes at the second organization after a quota pause without duplicating the first.
#[tokio::test(start_paused = true)]
async fn project_discovery_keeps_organization_cursor_across_pause() {
    let fake = fake().await;
    fake.without_rate_headers();
    fake.seed(ensemblr_kaneo::model::Organization {
        id: "other".into(),
        name: "Other".into(),
        slug: "other".into(),
        logo: None,
        description: None,
        created_at: "x".into(),
        role: None,
    });
    fake.set("/project",json!([
        {"id":"project","workspaceId":"org","slug":"KAN","name":"First","createdAt":"x","position":0,"lastTaskNumber":1},
        {"id":"other-project","workspaceId":"other","slug":"OTHER","name":"Second","createdAt":"x","position":1,"lastTaskNumber":1}
    ]));
    let fixture = Fixture::with_config(|_| {}).await;
    let shared = &fixture.shared;
    let account = connect(shared, &fake).await;
    call::lane(shared, account)
        .lock()
        .await
        .observe(tokio::time::Instant::now(), left(5), None);
    assert!(sync::refresh(shared, account, true).await.is_err());
    assert!(
        fake.requests()
            .iter()
            .any(|r| r == "GET /project?workspaceId=org")
    );
    tokio::time::advance(std::time::Duration::from_secs(61)).await;
    fake.advance(std::time::Duration::from_secs(61));
    sync::refresh(shared, account, false).await.unwrap();
    assert_eq!(
        fake.requests()
            .iter()
            .filter(|r| *r == "GET /project?workspaceId=org")
            .count(),
        1
    );
    assert_eq!(
        fake.requests()
            .iter()
            .filter(|r| *r == "GET /project?workspaceId=other")
            .count(),
        1
    );
    assert_eq!(
        port::metadata(shared, account, false)
            .await
            .unwrap()
            .control
            .teams
            .len(),
        2
    );
}

/// Verifies 150 labelled tasks retain the first related page on every task page.
#[tokio::test]
async fn related_board_pages_retain_tasks_and_labels() {
    let fake = fake().await;
    for number in 1..=150 {
        let id = format!("planned-{number:03}");
        fake.set(&format!("/task/{id}"),json!({"id":id,"projectId":"project","number":number+1,"title":"Planned","status":"planned","priority":"low","createdAt":"x"}));
        fake.set(
            &format!("/label/task/{id}"),
            json!([{"id":format!("label-{number:03}"),"name":"Important","color":"red"}]),
        );
    }
    let fixture = Fixture::with_config(|_| {}).await;
    let account = connect(&fixture.shared, &fake).await;
    sync::refresh(&fixture.shared, account, true).await.unwrap();
    let metadata = cache::tables(&fixture.shared, account).unwrap();
    for number in 1..=150 {
        assert_eq!(
            metadata.issue_labels[&format!("planned-{number:03}")].len(),
            1
        );
    }
    assert!(
        fake.requests()
            .iter()
            .any(|r| r.ends_with("page=2&limit=100&relatedPage=1"))
    );
}

/// Verifies related labels merge by task id and both paging cursors survive a quota pause.
#[tokio::test(start_paused = true)]
async fn related_labels_resume_after_quota_pause() {
    let fake = fake().await;
    fake.without_rate_headers();
    for number in 1..=39 {
        fake.set(&format!("/task/planned-{number}"), json!({"id":format!("planned-{number}"),"projectId":"project","number":number+1,"title":"Planned","status":"planned","priority":"low","createdAt":"x"}));
    }
    fake.set(
        "/label/task/issue",
        json!(
            (1..=150)
                .map(|n| json!({"id":format!("label-{n:03}"),"name":"Important","color":"red"}))
                .collect::<Vec<_>>()
        ),
    );
    let fixture = Fixture::with_config(|_| {}).await;
    let shared = &fixture.shared;
    let account = connect(shared, &fake).await;
    call::lane(shared, account)
        .lock()
        .await
        .observe(tokio::time::Instant::now(), left(7), None);
    assert!(sync::refresh(shared, account, true).await.is_err());
    assert!(
        fake.requests()
            .iter()
            .any(|r| r.ends_with("page=1&limit=100&relatedPage=1"))
    );
    assert!(
        !fake
            .requests()
            .iter()
            .any(|r| r.ends_with("page=1&limit=100&relatedPage=2"))
    );
    tokio::time::advance(std::time::Duration::from_secs(61)).await;
    fake.advance(std::time::Duration::from_secs(61));
    sync::refresh(shared, account, false).await.unwrap();
    assert_eq!(
        cache::tables(shared, account).unwrap().issue_labels["issue"].len(),
        150
    );
    assert_eq!(
        fake.requests()
            .iter()
            .filter(|r| r.ends_with("page=1&limit=100&relatedPage=1"))
            .count(),
        1
    );
    assert!(
        fake.requests()
            .iter()
            .any(|r| r.ends_with("page=1&limit=100&relatedPage=2"))
    );
}

/// Verifies a missing opaque id keeps `NotFound` instead of trying an invalid ticket lookup.
#[tokio::test]
async fn missing_opaque_id_stays_not_found() {
    let fake = fake().await;
    let fixture = Fixture::with_config(|_| {}).await;
    let account = connect(&fixture.shared, &fake).await;
    let error = reads::task(&fixture.shared, account, "deleted-opaque")
        .await
        .unwrap_err();
    assert_eq!(
        problem::code(&error),
        ensemblr_protocol::TrackerProblem::NotFound
    );
}

/// Verifies a successful endpoint change removes the previous endpoint's credential.
#[tokio::test]
async fn reconnect_cleans_previous_endpoint_credential() {
    let old = fake().await;
    let new = fake().await;
    let fixture = Fixture::with_config(|_| {}).await;
    let shared = &fixture.shared;
    let account = connect(shared, &old).await;
    handle(
        shared,
        R::KaneoConnect {
            address: old.endpoints.web.clone(),
            api_address: Some(new.endpoints.api.clone()),
            key: SecretValue::new("second-endpoint-fixture".into()),
            kind: KaneoCredentialKind::ApiKey,
            expires_at: None,
        },
    )
    .await
    .unwrap();
    assert!(
        shared
            .integrations
            .keyring
            .get(&crate::integrations::keyring::kaneo_key(
                account,
                &old.endpoints.api
            ))
            .await
            .unwrap()
            .is_none()
    );
}

/// Verifies sign-out deletes the entire credential family and failed metadata deletion restores it.
#[tokio::test]
async fn sign_out_cleans_endpoint_family_and_restores_on_failure() {
    let old = fake().await;
    let new = fake().await;
    let fixture = Fixture::with_config(|_| {}).await;
    let shared = &fixture.shared;
    let account = connect(shared, &old).await;
    handle(
        shared,
        R::KaneoConnect {
            address: old.endpoints.web.clone(),
            api_address: Some(new.endpoints.api.clone()),
            key: SecretValue::new("second-endpoint-fixture".into()),
            kind: KaneoCredentialKind::ApiKey,
            expires_at: None,
        },
    )
    .await
    .unwrap();
    let old_key = crate::integrations::keyring::kaneo_key(account, &old.endpoints.api);
    let new_key = crate::integrations::keyring::kaneo_key(account, &new.endpoints.api);
    let legacy_key = ensemblr_secrets::Key::new(format!("kaneo:{account}:credential"));
    for key in [&old_key, &legacy_key] {
        shared
            .integrations
            .keyring
            .set(
                key,
                "fixture",
                &ensemblr_secrets::Secret::from("fixture-value".to_owned()),
            )
            .await
            .unwrap();
    }
    shared.state.store().local(|sql| {
        sql.execute_batch("CREATE TRIGGER refuse_kaneo_delete BEFORE DELETE ON kaneo_accounts BEGIN SELECT RAISE(ABORT, 'fixture delete failure'); END;")?;
        Ok(())
    }).unwrap();
    assert!(handle(shared, R::KaneoSignOut { account }).await.is_err());
    for (key, expected) in [
        (&old_key, "fixture-value"),
        (&new_key, "second-endpoint-fixture"),
        (&legacy_key, "fixture-value"),
    ] {
        assert_eq!(
            shared
                .integrations
                .keyring
                .get(key)
                .await
                .unwrap()
                .unwrap()
                .as_str(),
            Some(expected)
        );
    }
    assert!(accounts::get(shared, account).is_ok());
    shared
        .state
        .store()
        .local(|sql| {
            sql.execute_batch("DROP TRIGGER refuse_kaneo_delete")?;
            Ok(())
        })
        .unwrap();
    handle(shared, R::KaneoSignOut { account }).await.unwrap();
    for key in [&old_key, &new_key, &legacy_key] {
        assert!(
            shared
                .integrations
                .keyring
                .get(key)
                .await
                .unwrap()
                .is_none()
        );
    }
    assert_eq!(
        shared
            .integrations
            .keyring
            .delete_prefix(&legacy_key)
            .await
            .unwrap(),
        0
    );
}

/// Verifies a local cache failure after POST returns the created identity without a duplicate POST.
#[tokio::test]
async fn create_cache_failure_keeps_created_identity() {
    let fake = fake().await;
    let fixture = Fixture::with_config(|_| {}).await;
    let shared = &fixture.shared;
    let account = connect(shared, &fake).await;
    sync::refresh(shared, account, true).await.unwrap();
    shared.state.store().local(|sql| {
        sql.execute_batch("CREATE TRIGGER refuse_issue_insert BEFORE INSERT ON kaneo_issues BEGIN SELECT RAISE(ABORT, 'fixture cache failure'); END;")?;
        Ok(())
    }).unwrap();
    let result = port::create(
        shared,
        account,
        &crate::control::ops::workspace::trackers::NewIssue {
            team_id: "project".into(),
            title: "Keep me".into(),
            description: None,
            state_id: None,
            assignee_id: None,
            priority: None,
            label_ids: Vec::new(),
            project_id: None,
        },
    )
    .await
    .unwrap();
    assert_ne!(result.id, "");
    assert_eq!(
        fake.requests()
            .iter()
            .filter(|r| *r == "POST /task/project")
            .count(),
        1
    );
}

/// Verifies a created task whose row can't be interpreted is still named by its id.
#[tokio::test]
async fn unreadable_created_task_is_identified_by_id() {
    let fake = fake().await;
    let fixture = Fixture::with_config(|_| {}).await;
    let account = connect(&fixture.shared, &fake).await;
    let info = accounts::get(&fixture.shared, account).unwrap();
    let task = serde_json::from_value(serde_json::json!({
        "id": "task-9", "projectId": "unknown", "title": "Keep me", "number": null,
        "status": "planned", "priority": "no-priority", "createdAt": "2026-01-01T00:00:00Z"
    }))
    .unwrap();
    let issue = port::created_identity(&info, &cache::Tables::default(), &task);
    assert_eq!(issue.identifier, "task-9");
}
