//! The daemon's control server (phase 12, Builder A): it listens on
//! loopback once the daemon starts and reports itself; a Session's
//! Harness is given its token, which the server knows until the process
//! ends; the fake's control call goes through it, its answer the call's
//! result. Temporary folders only; no live control server is ever called.

#[allow(
    dead_code,
    reason = "each test binary uses a different part of the control helpers"
)]
#[path = "control_transport/support.rs"]
mod control;
#[allow(
    dead_code,
    reason = "each test binary uses a different part of the support module"
)]
mod support;

use control::{control_fake, endpoint, http, played};
use serde_json::Value;
use support::sessions::{World, eventually};

#[tokio::test(flavor = "multi_thread")]
async fn the_daemon_serves_control_on_loopback_and_reports_it() {
    let world = World::new(control_fake(), None).await;
    let status = world.client.control_status().await.unwrap();
    let port = status.port.expect("the control server listens");

    let found = endpoint(&world).await;

    assert_eq!(found.address, format!("127.0.0.1:{port}"));
    assert_eq!(found.token.len(), 32);
    let refused = http(&found.address, "GET", "/health", None, "").await;
    assert_eq!(refused.status, 401);
    assert_eq!(refused.json()["code"], "denied-permission");
    let health = http(&found.address, "GET", "/health", Some(&found.token), "").await;
    assert_eq!(
        (health.status, health.json()),
        (200, serde_json::json!({"ok": true}))
    );
    let status = world.client.control_status().await.unwrap();
    assert!(status.origins >= 1, "{status:?}");
    world.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_fakes_control_call_reaches_the_server_and_its_answer_is_the_result() {
    let world = World::new(control_fake(), None).await;
    let before = world.client.control_status().await.unwrap().dispatched;

    let (_, results) = played(&world, "control-status").await;

    let (output, _) = results.first().expect("the call's result");
    let answer: Value = serde_json::from_str(output).unwrap();
    assert!(answer.is_object(), "{output}");
    assert_ne!(output, "scripted");
    let after = world.client.control_status().await.unwrap().dispatched;
    assert_eq!(after, before + 1);
    world.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_sessions_token_goes_when_its_harness_process_ends() {
    let world = World::new(control_fake(), None).await;
    let found = endpoint(&world).await;

    world.client.close_session(found.session).await.unwrap();

    eventually(async || {
        let answer = http(&found.address, "GET", "/health", Some(&found.token), "").await;
        (answer.status == 401).then_some(())
    })
    .await;
    world.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs part B"]
async fn a_fakes_status_call_answers_the_workspaces_status() {
    let world = World::new(control_fake(), None).await;

    let (_, results) = played(&world, "control-status").await;

    let (output, is_error) = results.first().expect("the call's result");
    assert!(!is_error, "{output}");
    let answer: Value = serde_json::from_str(output).unwrap();
    assert_eq!(answer["workspaceId"], world.workspace.to_string());
    world.shutdown().await;
}
