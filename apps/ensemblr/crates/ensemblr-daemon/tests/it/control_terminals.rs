//! The terminal ops through the control server (phase 12, rows 9–14 and
//! 30), called as a Session with the token its process was given: a shell
//! started, listed, typed into and read back; a heavy line typed at it
//! refused, and so are the `ensemblr` CLI and, while AFK is on, what AFK's
//! list holds; the shell's agent mark and its own terminal origin; the run
//! scripts; a foreign or unknown terminal refused; stopping and closing. They need part B's
//! dispatcher, which step 0 has refusing everything.
#![expect(
    clippy::unwrap_used,
    reason = "the helpers outside #[test] functions fail the test on a broken fixture"
)]

use crate::support::control::{Endpoint, control_fake, endpoint, ok, refused};
use crate::support::sessions::{World, eventually};
use ensemblr_core::modes::ModeChange;
use serde_json::{Value, json};

/// Starts a shell as `found`'s Session: its id.
async fn shell(found: &Endpoint) -> String {
    let started = ok(found, "startTerminal", &json!({"kind": "spawn"})).await;
    started["terminalId"].as_str().unwrap().to_owned()
}

/// Waits until the terminal's output holds `text`: the whole output.
pub(crate) async fn shows(found: &Endpoint, terminal: &str, text: &str) -> String {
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

/// Types `input` into a new shell and waits for `text` in its output: the
/// whole output, with the endpoint it came from.
async fn typed(world: &World, input: &str, text: &str) -> (Endpoint, String) {
    let found = endpoint(world).await;
    let terminal = shell(&found).await;
    ok(
        &found,
        "writeTerminal",
        &json!({"terminalId": terminal, "input": input}),
    )
    .await;
    let output = shows(&found, &terminal, text).await;
    (found, output)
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
async fn a_line_the_gate_refuses_is_refused_and_nothing_typed() {
    let world = World::new(control_fake(), None).await;
    let found = endpoint(&world).await;
    let terminal = shell(&found).await;
    let cases = [
        (
            "cargo test --workspace\n",
            vec!["mcp__ensemblr__ensemblr_run_queued"],
            "echo fine\n",
        ),
        (
            "codex exec 'review this'\n",
            vec![
                "`codex exec` starts another agent",
                "mcp__ensemblr__ensemblr_start_conversation",
                "Nothing was typed.",
            ],
            "codex login status\n",
        ),
        (
            "ensemblr integrations export infisical\n",
            vec![
                "Agents reach Ensemblr through its control tools, not its socket.",
                "Nothing was typed.",
            ],
            "echo ensemblr\n",
        ),
    ];

    for (refused_line, fragments, passing_line) in cases {
        let (code, error) = refused(
            &found,
            "writeTerminal",
            &json!({"terminalId": terminal, "input": refused_line}),
        )
        .await;

        assert_eq!(code, "denied-scope", "{refused_line}");
        for fragment in fragments {
            assert!(error.contains(fragment), "{refused_line}: {error}");
        }
        ok(
            &found,
            "writeTerminal",
            &json!({"terminalId": terminal, "input": passing_line}),
        )
        .await;
    }
    world.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_heavy_line_typed_in_two_parts_is_refused_once_joined() {
    let world = World::new(control_fake(), None).await;
    let found = endpoint(&world).await;
    let terminal = shell(&found).await;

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
async fn a_line_on_afks_list_is_typed_only_while_afk_is_off() {
    let world = World::new(control_fake(), None).await;
    let found = endpoint(&world).await;
    let terminal = shell(&found).await;
    let write = |input: &str| json!({"terminalId": terminal, "input": input});
    let afk = async |on| {
        world
            .client
            .set_session_modes(found.session, ModeChange::Afk(on))
            .await
            .unwrap();
    };

    ok(&found, "writeTerminal", &write("echo up-$((40 + 2))\n")).await;
    shows(&found, &terminal, "up-42").await;
    afk(true).await;
    let (code, error) = refused(&found, "writeTerminal", &write("gh pr merge 1\n")).await;
    assert_eq!(code, "denied-permission");
    assert!(
        error.starts_with("`gh pr merge` merges a pull request. AFK never merges"),
        "{error}"
    );
    assert!(error.ends_with("Nothing was typed."), "{error}");
    ok(&found, "writeTerminal", &write("true || gh pr ")).await;
    let (code, _) = refused(&found, "writeTerminal", &write("merge 2\n")).await;
    assert_eq!(code, "denied-permission");
    ok(&found, "writeTerminal", &write("\u{3}")).await;
    ok(&found, "writeTerminal", &write("echo away-$((40 + 2))\n")).await;
    let output = shows(&found, &terminal, "away-42").await;
    assert!(!output.contains("merge"), "{output}");

    afk(false).await;
    ok(
        &found,
        "writeTerminal",
        &write("true || gh pr merge 1; echo back-$((40 + 2))\n"),
    )
    .await;
    shows(&found, &terminal, "back-42").await;
    world.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_shell_a_session_starts_carries_its_agent_mark() {
    let world = World::new(control_fake(), None).await;

    let (_, output) = typed(
        &world,
        "echo \"mark=[$ENSEMBLR_AGENT]\"\n",
        "mark=[session:",
    )
    .await;

    assert!(output.contains("@/"), "{output}");
    world.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_shell_holds_the_workspaces_terminal_origin_not_the_sessions() {
    let world = World::new(control_fake(), None).await;

    let (found, output) = typed(
        &world,
        "echo role=$ENSEMBLR_CONTROL_ROLE token=$ENSEMBLR_CONTROL_TOKEN\n",
        "role=orchestrator token=",
    )
    .await;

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
