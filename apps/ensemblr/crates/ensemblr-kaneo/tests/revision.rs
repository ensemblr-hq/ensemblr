#![cfg(feature = "fake")]
use ensemblr_kaneo::{
    Credential, KaneoError, Token, client,
    fake::{Failure, FakeKaneo},
    pacing::{Decision, Pacer, Quota, Spender},
    spec,
};
use serde_json::{Value, json};
use std::time::Duration;
use tokio::time::Instant;

/// Verifies template parameter names do not reject the pinned instance's operations.
#[test]
fn pinned_parameter_names_match_but_missing_methods_do_not() {
    let mut paths = json!({});
    for op in spec::REQUIRED {
        let path = match op.path {
            "/workspace/{id}/members" => "/workspace/{workspaceId}/members",
            "/label/workspace/{id}" => "/label/workspace/{workspaceId}",
            "/label/task/{id}" => "/label/task/{taskId}",
            "/task/by-ticket-id/{ticket}" => "/task/by-ticket-id/{ticketId}",
            other => other,
        };
        paths[path][op.method.to_ascii_lowercase()] = json!({});
    }
    let mut document = json!({"paths":paths});
    spec::check(&document).unwrap();
    document["paths"]["/task/{id}"]
        .as_object_mut()
        .unwrap()
        .remove("patch");
    assert!(
        matches!(spec::check(&document),Err(KaneoError::SpecMismatch{missing,..}) if missing==["PATCH /task/{id}"])
    );
    document["paths"]["/task/{id}"]["patch"] = json!({});
    let endpoint = document["paths"]
        .as_object_mut()
        .unwrap()
        .remove("/label/task/{taskId}")
        .unwrap();
    document["paths"]["/label/tasks/{taskId}"] = endpoint;
    assert!(spec::check(&document).is_err());
}
/// Verifies successful zero quota and 429 backoff from actual fake response headers.
#[tokio::test(start_paused = true)]
async fn pacing_observes_response_headers_and_recovers() {
    let fake = FakeKaneo::start().await.unwrap();
    fake.sign_in_to(json!({"id":"u"}));
    let credential = Credential::ApiKey(Token::new("key".into()));
    for _ in 0..99 {
        client::get::<Value>(&fake.endpoints, &credential, "/user/me", None)
            .await
            .unwrap();
    }
    let mut pacer = Pacer::new();
    assert_eq!(
        pacer.reserve(Instant::now(), Spender::User),
        Decision::Ready
    );
    let answer = client::get::<Value>(&fake.endpoints, &credential, "/user/me", None)
        .await
        .unwrap();
    assert_eq!(
        answer.quota,
        Quota {
            limit: Some(100),
            remaining: Some(0),
            resets_in: Some(Duration::from_secs(60)),
        }
    );
    assert_eq!(answer.retry_after, None);
    pacer.observe(Instant::now(), answer.quota, answer.retry_after);
    assert_eq!(
        pacer.reserve(Instant::now(), Spender::User),
        Decision::Wait(Duration::from_secs(60))
    );
    tokio::time::advance(Duration::from_secs(60)).await;
    fake.advance(Duration::from_secs(60));
    assert_eq!(
        pacer.reserve(Instant::now(), Spender::User),
        Decision::Ready
    );
    fake.fail(Failure::RateLimited);
    let error = client::get::<Value>(&fake.endpoints, &credential, "/user/me", None)
        .await
        .unwrap_err();
    let KaneoError::RateLimited { retry_after } = error else {
        panic!("expected a rate limit")
    };
    assert_eq!(retry_after, Some(Duration::from_secs(60)));
    pacer.refused(Instant::now(), retry_after);
    assert_eq!(
        pacer.reserve(Instant::now(), Spender::User),
        Decision::Wait(Duration::from_secs(60))
    );
    tokio::time::advance(Duration::from_secs(59)).await;
    assert_eq!(
        pacer.reserve(Instant::now(), Spender::User),
        Decision::Wait(Duration::from_secs(1))
    );
    tokio::time::advance(Duration::from_secs(1)).await;
    fake.advance(Duration::from_secs(60));
    fake.heal();
    assert_eq!(
        pacer.reserve(Instant::now(), Spender::User),
        Decision::Ready
    );
    let answer = client::get::<Value>(&fake.endpoints, &credential, "/user/me", None)
        .await
        .unwrap();
    assert_eq!(answer.retry_after, None);
}
/// Verifies description pages, Label write responses, ranked-search envelopes and binary assets.
#[tokio::test]
async fn fake_responses_follow_pinned_shapes() {
    let fake = FakeKaneo::start().await.unwrap();
    let credential = Credential::ApiKey(Token::new("key".into()));
    fake.describe("issue", "description");
    let description = client::get::<Value>(
        &fake.endpoints,
        &credential,
        "/task/issue/description",
        None,
    )
    .await
    .unwrap()
    .data;
    assert_eq!(
        description,
        json!({"content":"description","version":"1","nextOffset":null})
    );
    for method in ["PUT", "DELETE"] {
        let label = client::request::<ensemblr_kaneo::model::Label>(
            &fake.endpoints,
            Some(&credential),
            method,
            "/label/l/task",
            if method == "PUT" {
                Some(json!({"taskId":"issue"}))
            } else {
                None
            },
        )
        .await
        .unwrap()
        .data;
        assert_eq!(label.id, "l");
        assert_eq!(
            label.task_id.as_deref(),
            if method == "PUT" { Some("issue") } else { None }
        );
    }
    let search = client::get::<Value>(
        &fake.endpoints,
        &credential,
        "/search?q=needle&workspaceId=org",
        None,
    )
    .await
    .unwrap()
    .data;
    assert_eq!(
        search,
        json!({"results":[],"totalCount":0,"searchQuery":"needle"})
    );
    let bytes = vec![0, 255, 1, 128, 42];
    fake.asset("image", bytes.clone());
    assert_eq!(
        client::get_bytes(&fake.endpoints, &credential, "/asset/image")
            .await
            .unwrap()
            .data,
        bytes
    );
}

/// Verifies oversized primary and related page numbers return empty pages without terminating the handler.
#[tokio::test]
async fn oversized_board_page_is_empty() {
    let fake = FakeKaneo::start().await.unwrap();
    let credential = Credential::ApiKey(Token::new("key".into()));
    fake.set(
        "/task/a",
        json!({"id":"a","title":"Issue","projectId":"p","status":"planned"}),
    );
    let path = format!(
        "/task/tasks/p?page={}&limit=2&relatedPage={}",
        usize::MAX,
        usize::MAX
    );
    let answer = client::get::<Value>(&fake.endpoints, &credential, &path, None)
        .await
        .unwrap();
    assert_eq!(answer.data["pagination"]["total"], 1);
    assert_eq!(answer.data["data"]["plannedTasks"], json!([]));
    assert_eq!(answer.data["data"]["archivedTasks"], json!([]));
    assert_eq!(answer.data["data"]["columns"], json!([]));
}
