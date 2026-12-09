//! The terminal ops through the control server (phase 12, rows 9–14 and
//! 30), called as a Session with the token its process was given: a shell
//! started, listed, typed into and read back; a heavy line typed at it
//! refused, and so is the `ensemblr` CLI; the shell's agent mark and its own
//! terminal origin; the run scripts; a foreign
//! or unknown terminal refused; stopping and closing. They need part B's
//! dispatcher, which step 0 has refusing everything.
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

use control::{Endpoint, control_fake, endpoint, ok, refused};
use serde_json::{Value, json};
use support::sessions::{World, eventually};

/// Starts a shell as `found`'s Session: its id.
async fn shell(found: &Endpoint) -> String {
    let started = ok(found, "startTerminal", &json!({"kind": "spawn"})).await;
    started["terminalId"].as_str().unwrap().to_owned()
}

/// Waits until the terminal's output holds `text`: the whole output.
async fn shows(found: &Endpoint, terminal: &str, text: &str) -> String {
    eventually(async || {
        let read = ok(
            found,
            "readTerminalOutput",
            &json!({"terminalId": terminal}),
        )
        .await;
        let output = read["output"].as_str().unwrap_or_default().to_owned();
        output.contains(text).then_some(output)
    })
    .await
}

#[tokio::test(flavor = "multi_thread")]
async fn a_shell_is_started_listed_typed_into_and_read_back() {
    let world = World::new(control_fake(), None).await;
    let found = endpoint(&world).await;
    let terminal = shell(&found).await;

    let listed = ok(&found, "listTerminals", &json!({})).await;
    let entry = listed["terminals"]
        .as_array()
        .unwrap()
        .iter()
        .find(|entry| entry["terminalId"] == terminal.as_str())
        .cloned()
        .unwrap();
    assert_eq!(
        (entry["kind"].clone(), entry["running"].clone()),
        (json!("shell"), json!(true))
    );

    let written = ok(
        &found,
        "writeTerminal",
        &json!({"terminalId": terminal, "input": "echo control-$((40 + 2))\n"}),
    )
    .await;
    assert_eq!(written, json!({"terminalId": terminal, "written": true}));
    shows(&found, &terminal, "control-42").await;

    let stopped = ok(
        &found,
        "stopTerminal",
        &json!({"terminalId": terminal, "close": true}),
    )
    .await;
    assert_eq!(stopped["closed"], true);
    let after = ok(&found, "listTerminals", &json!({})).await;
    assert!(
        !after["terminals"]
            .as_array()
            .unwrap()
            .iter()
            .any(|entry| entry["terminalId"] == terminal.as_str())
    );
    world.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_heavy_line_typed_at_a_shell_is_refused_and_nothing_typed() {
    let world = World::new(control_fake(), None).await;
    let found = endpoint(&world).await;
    let terminal = shell(&found).await;

    let (code, error) = refused(
        &found,
        "writeTerminal",
        &json!({"terminalId": terminal, "input": "cargo test --workspace\n"}),
    )
    .await;
    assert_eq!(code, "denied-scope");
    assert!(
        error.contains("mcp__ensemblr__ensemblr_run_queued"),
        "{error}"
    );

    // Typed in two parts, the line is still the one it joins into.
    ok(
        &found,
        "writeTerminal",
        &json!({"terminalId": terminal, "input": "cargo "}),
    )
    .await;
    let (code, _) = refused(
        &found,
        "writeTerminal",
        &json!({"terminalId": terminal, "input": "build\n"}),
    )
    .await;
    assert_eq!(code, "denied-scope");
    world.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_harness_launch_typed_at_a_shell_is_refused_and_nothing_typed() {
    let world = World::new(control_fake(), None).await;
    let found = endpoint(&world).await;
    let terminal = shell(&found).await;

    let (code, error) = refused(
        &found,
        "writeTerminal",
        &json!({"terminalId": terminal, "input": "codex exec 'review this'\n"}),
    )
    .await;
    assert_eq!(code, "denied-scope");
    assert!(
        error.contains("`codex exec` starts another agent"),
        "{error}"
    );
    assert!(
        error.contains("mcp__ensemblr__ensemblr_start_conversation"),
        "{error}"
    );
    assert!(error.contains("Nothing was typed."), "{error}");

    ok(
        &found,
        "writeTerminal",
        &json!({"terminalId": terminal, "input": "codex login status\n"}),
    )
    .await;
    world.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_shell_a_session_starts_carries_its_agent_mark() {
    let world = World::new(control_fake(), None).await;
    let found = endpoint(&world).await;
    let terminal = shell(&found).await;

    ok(
        &found,
        "writeTerminal",
        &json!({"terminalId": terminal, "input": "echo \"mark=[$ENSEMBLR_AGENT]\"\n"}),
    )
    .await;

    let output = shows(&found, &terminal, "mark=[session:").await;
    assert!(output.contains("@/"), "{output}");
    world.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_ensemblr_cli_typed_at_a_shell_is_refused_and_nothing_typed() {
    let world = World::new(control_fake(), None).await;
    let found = endpoint(&world).await;
    let terminal = shell(&found).await;

    let (code, error) = refused(
        &found,
        "writeTerminal",
        &json!({"terminalId": terminal, "input": "ensemblr integrations export infisical\n"}),
    )
    .await;

    assert_eq!(code, "denied-scope");
    assert!(
        error.contains("Agents reach Ensemblr through its control tools, not its socket."),
        "{error}"
    );
    assert!(error.contains("Nothing was typed."), "{error}");
    ok(
        &found,
        "writeTerminal",
        &json!({"terminalId": terminal, "input": "echo ensemblr\n"}),
    )
    .await;
    world.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_shell_holds_the_workspaces_terminal_origin_not_the_sessions() {
    let world = World::new(control_fake(), None).await;
    let found = endpoint(&world).await;
    let terminal = shell(&found).await;

    ok(
        &found,
        "writeTerminal",
        &json!({"terminalId": terminal, "input": "echo role=$ENSEMBLR_CONTROL_ROLE token=$ENSEMBLR_CONTROL_TOKEN\n"}),
    )
    .await;
    let output = shows(&found, &terminal, "role=orchestrator token=").await;

    // The output an agent reads never carries a live token.
    assert!(!output.contains(&found.token));
    assert!(
        output.contains("[redacted:ENSEMBLR_CONTROL_TOKEN]"),
        "{output}"
    );
    world.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_terminal_ops_refuse_what_isnt_there() {
    let world = World::new(control_fake(), None).await;
    let found = endpoint(&world).await;

    let unknown = "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d6e";
    let (code, _) = refused(
        &found,
        "readTerminalOutput",
        &json!({"terminalId": unknown}),
    )
    .await;
    assert_eq!(code, "not-found");
    let (code, _) = refused(&found, "stopTerminal", &json!({"kind": "run"})).await;
    assert_eq!(code, "not-found");
    let (code, _) = refused(
        &found,
        "startTerminal",
        &json!({"kind": "run", "scriptName": "nope"}),
    )
    .await;
    assert_eq!(code, "not-found");
    let (code, _) = refused(&found, "listTerminals", &json!({"workspaceId": unknown})).await;
    assert_eq!(code, "not-found");
    let scripts: Value = ok(&found, "listRunScripts", &json!({})).await;
    assert!(scripts["scripts"].is_array());
    world.shutdown().await;
}
