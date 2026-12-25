//! Review routing and machine update authority over the Ensemblr Bridge.

use super::*;

#[tokio::test(flavor = "multi_thread")]
async fn a_concierge_review_reports_to_its_starter_and_refuses_another_task() {
    let world = World::new(
        control_fake(),
        Some(r#"{"app":{"models":{"reviewModel":"fake/control-env"}}}"#),
    )
    .await;
    let file = control_file(&world);
    let linked = projects(&file).await.remove(0);
    let token = mint_for(&file, "task-a", vec![linked.project_id.clone()])
        .await
        .unwrap()
        .token;
    let create = json!({"projectId": linked.project_id, "name": "review-work"});
    let (created, error) = tool(&file, &token, "ensemblr_create_workspace", &create).await;
    assert!(!error, "{created}");
    let args = json!({"workspaceId": created["workspaceId"]});
    let (started, error) = tool(&file, &token, "ensemblr_start_review", &args).await;
    assert!(!error, "{started}");
    let session = started["agentSessionId"].as_str().unwrap().parse().unwrap();
    let (reviewer, _) = endpoint_of(&world, session).await;
    assert_eq!(
        written_by(&file, reviewer).await.task.as_deref(),
        Some("task-a")
    );
    let (existing, error) = tool(&file, &token, "ensemblr_start_review", &args).await;
    assert!(!error && existing["reused"] == true, "{existing}");
    let other = mint_for(&file, "task-b", vec![linked.project_id])
        .await
        .unwrap()
        .token;
    let (refused, error) = tool(&file, &other, "ensemblr_start_review", &args).await;
    assert!(error && refused["code"] == "denied-scope", "{refused}");
    world.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn machine_update_hints_use_the_bridge_token_without_a_bridge_task() {
    use ensemblr_bridge::updates::ExchangeUpdates;

    let world = World::new(control_fake(), None).await;
    let file = control_file(&world);
    let task_token = mint(&file, "task-1").await.unwrap();
    let args = json!(ExchangeUpdates {
        available: Some("999.0.0".into()),
        restarting: Some("999.0.0".into()),
    });

    let refused = invoke(&file, &task_token, ops::EXCHANGE_UPDATES, &args).await;
    assert_eq!(refused.json()["code"], "denied-scope");
    let answer = invoke(&file, &file.token, ops::EXCHANGE_UPDATES, &args).await;
    let reply: ExchangeUpdates = ops::answer(&answer.body).unwrap();
    assert_eq!(reply.available, None);
    assert_eq!(reply.restarting, None);
}
