//! A sub-agent's shell holds no control token, and a Root still types into
//! every shell of its Workspace, the user's included (ADR 0177): a Leaf
//! that types into a shell holding the Root's token would act as a Root.
#![expect(
    clippy::unwrap_used,
    reason = "the helpers outside #[test] functions fail the test on a broken fixture"
)]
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
use std::path::Path;
use std::sync::Arc;

use ensemblr_fake_harness::Script;
use ensemblr_protocol::StartTerminal;
use serde_json::{Value, json};

use control::{control_fake, endpoint, ok};
use support::sessions::{World, eventually};

/// A tool step calling the control tool `op` with `input`.
fn step(op: &str, input: &Value) -> String {
    json!({
        "step": "tool",
        "name": format!("mcp__ensemblr__ensemblr_{op}"),
        "input": input,
        "result": "scripted",
        "permission": {"wait_ms": 30_000_000, "on_timeout": "deny"},
    })
    .to_string()
}

/// The control fake with a root that starts a manager that starts a leaf
/// that starts a shell.
fn tree() -> ensemblr_fake_harness::FakeConfig {
    let mut config = control_fake();
    let scripts = Arc::make_mut(&mut config.scripts);
    for (name, text) in [
        (
            "tree-root",
            step(
                "start_conversation",
                &json!({"prompt": "Go.", "model": "fake/tree-manager", "wait": true}),
            ),
        ),
        (
            "tree-manager",
            step(
                "start_conversation",
                &json!({"prompt": "Go.", "model": "fake/tree-leaf", "wait": true}),
            ),
        ),
        (
            "tree-leaf",
            step("start_terminal", &json!({"kind": "spawn"})),
        ),
    ] {
        let script = Script::parse(Path::new(&format!("{name}.jsonl")), &text).unwrap();
        scripts.insert(name.to_owned(), script);
    }
    config
}

/// Waits until `terminal`'s output holds `text`.
async fn shows(found: &control::Endpoint, terminal: &str, text: &str) {
    eventually(async || {
        let read = ok(
            found,
            "readTerminalOutput",
            &json!({"terminalId": terminal}),
        )
        .await;
        read["output"]
            .as_str()
            .is_some_and(|output| output.contains(text))
            .then_some(())
    })
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_leafs_shell_has_no_control_token_and_a_root_types_into_every_shell() {
    let world = World::new(tree(), None).await;
    let found = endpoint(&world).await;
    let users = world
        .client
        .start_terminal(world.workspace, StartTerminal::Shell)
        .await
        .unwrap()
        .id
        .to_string();
    let root = world.open("tree-root", "Go.").await.id;
    let mut follow = world.follow(root).await;
    follow.until_idle().await;

    let listed = ok(&found, "listTerminals", &json!({})).await;
    let leafs = listed["terminals"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|entry| entry["kind"] == "shell")
        .filter_map(|entry| entry["terminalId"].as_str())
        .find(|id| *id != users)
        .unwrap()
        .to_owned();

    // The user's shell holds the Workspace's token, and a Root types there.
    ok(
        &found,
        "writeTerminal",
        &json!({"terminalId": users, "input": "echo user=${ENSEMBLR_CONTROL_TOKEN:-none}\n"}),
    )
    .await;
    shows(&found, &users, "user=[redacted:ENSEMBLR_CONTROL_TOKEN]").await;
    // The Leaf's holds none.
    ok(
        &found,
        "writeTerminal",
        &json!({"terminalId": leafs, "input": "echo leaf=${ENSEMBLR_CONTROL_TOKEN:-none}\n"}),
    )
    .await;
    shows(&found, &leafs, "leaf=none").await;
    world.shutdown().await;
}
