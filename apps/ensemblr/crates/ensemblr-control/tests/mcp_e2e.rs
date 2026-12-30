//! MCP over the control server, end to end (phase 12's §8 test 5), with a
//! hand-written JSON-RPC client: `initialize` in each version, the 202s,
//! `ping`, `tools/call` and its errors, the SSE stream of a blocking op at
//! a 20 ms heartbeat, and `notifications/cancelled`. The real clients are
//! the live tests'.
#[allow(
    dead_code,
    reason = "each test binary uses a different part of the support module"
)]
mod transport_support;

use std::time::Duration;

use ensemblr_control::Op;
use ensemblr_control::origin::{Origin, OriginKind};
use ensemblr_control::server::{Config, PROTOCOL_VERSIONS};
use ensemblr_core::control::{Lineage, SpawnKind};
use ensemblr_core::{HarnessId, SessionId};
use ensemblr_policy::Spelling;
use serde_json::{Value, json};
use tokio::io::AsyncWriteExt;
use tokio::net::TcpStream;
use transport_support::{Happened, PATIENCE, Served, post, read_answer, send, serve};

const SSE: (&str, &str) = ("Accept", "application/json, text/event-stream");

async fn rpc(served: &Served, message: &Value) -> transport_support::Answer {
    send(served.port(), post(served, "/mcp", message, &[]).as_bytes()).await
}

fn call(id: u64, tool: &str, arguments: &Value) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "method": "tools/call",
           "params": {"name": tool, "arguments": arguments}})
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn initialize_answers_in_the_clients_version_or_the_newest() {
    let served = serve(Config::default());
    for version in PROTOCOL_VERSIONS.iter().copied().chain(["1999-01-01"]) {
        let answer = rpc(
            &served,
            &json!({"jsonrpc": "2.0", "id": 1, "method": "initialize",
                    "params": {"protocolVersion": version, "capabilities": {},
                               "clientInfo": {"name": "test", "version": "1"}}}),
        )
        .await;
        let result = &answer.json()["result"];
        let expected = if version == "1999-01-01" {
            "2025-11-25"
        } else {
            version
        };
        assert_eq!(result["protocolVersion"], expected);
        assert_eq!(result["serverInfo"]["name"], "ensemblr");
        assert_eq!(
            result["capabilities"],
            json!({"tools": {"listChanged": false}})
        );
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn notifications_are_accepted_and_ping_answers() {
    let served = serve(Config::default());
    for method in ["notifications/initialized", "notifications/cancelled"] {
        let answer = rpc(&served, &json!({"jsonrpc": "2.0", "method": method})).await;
        assert_eq!(answer.status, 202, "{method}");
        assert_eq!(answer.body.len(), 0);
    }
    let pong = rpc(
        &served,
        &json!({"jsonrpc": "2.0", "id": "p", "method": "ping"}),
    )
    .await;
    assert_eq!(
        pong.json(),
        json!({"jsonrpc": "2.0", "id": "p", "result": {}})
    );
    let list = rpc(
        &served,
        &json!({"jsonrpc": "2.0", "id": 3, "method": "tools/list"}),
    )
    .await;
    assert!(list.json()["result"]["tools"].is_array());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_tool_call_answers_its_result_or_a_tool_error() {
    let served = serve(Config::default());

    let status = rpc(
        &served,
        &call(1, "ensemblr_get_workspace_status", &json!({})),
    )
    .await;
    let result = &status.json()["result"];
    assert_eq!(result["isError"], false);
    let text = result["content"][0]["text"].as_str().unwrap();
    assert_eq!(
        serde_json::from_str::<Value>(text).unwrap(),
        json!({"workspaceId": "w", "status": "in-progress"})
    );

    let withheld = rpc(
        &served,
        &call(2, "ensemblr_set_name", &json!({"title": "x"})),
    )
    .await;
    let result = &withheld.json()["result"];
    assert_eq!(result["isError"], true);
    let text = result["content"][0]["text"].as_str().unwrap();
    assert_eq!(
        serde_json::from_str::<Value>(text).unwrap()["code"],
        "denied-scope"
    );

    let bad = rpc(&served, &call(3, "ensemblr_set_name", &json!({"nope": 1}))).await;
    assert_eq!(bad.json()["result"]["isError"], true);
    let unknown = rpc(&served, &call(4, "ensemblr_get_session_brief", &json!({}))).await;
    assert_eq!(unknown.json()["error"]["code"], -32602);
    let batch = rpc(
        &served,
        &json!([{"jsonrpc": "2.0", "id": 5, "method": "ping"}]),
    )
    .await;
    assert_eq!(
        (batch.status, batch.json()["error"]["code"].clone()),
        (200, json!(-32600))
    );
    let nothing = rpc(
        &served,
        &json!({"jsonrpc": "2.0", "id": 6, "method": "resources/list"}),
    )
    .await;
    assert_eq!(nothing.json()["error"]["code"], -32601);
}

/// The `data:` payloads and comment lines of an SSE body, in order.
fn events(body: &str) -> Vec<String> {
    body.split("\n\n")
        .filter(|event| !event.is_empty())
        .map(|event| {
            event
                .lines()
                .find_map(|line| line.strip_prefix("data: "))
                .unwrap_or(event)
                .to_owned()
        })
        .collect()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_blocking_call_streams_heartbeats_then_its_answer() {
    let served = serve(Config {
        heartbeat: Duration::from_millis(20),
        ..Config::default()
    });
    let mut asked = call(9, "ensemblr_wait_for_job", &json!({}));
    asked["params"]["_meta"] = json!({"progressToken": "t"});

    let answer = send(
        served.port(),
        post(&served, "/mcp", &asked, &[SSE]).as_bytes(),
    )
    .await;

    assert_eq!(answer.header("content-type"), Some("text/event-stream"));
    let events = events(&answer.text());
    let (last, beats) = events.split_last().unwrap();
    assert!(beats.len() >= 3, "{beats:?}");
    for beat in beats {
        let beat: Value = serde_json::from_str(beat).unwrap();
        assert_eq!(beat["method"], "notifications/progress");
        assert_eq!(beat["params"]["progressToken"], "t");
    }
    let last: Value = serde_json::from_str(last).unwrap();
    assert_eq!(
        (last["id"].clone(), last["result"]["isError"].clone()),
        (json!(9), json!(false))
    );

    let quiet = call(10, "ensemblr_wait_for_job", &json!({}));
    let answer = send(
        served.port(),
        post(&served, "/mcp", &quiet, &[SSE]).as_bytes(),
    )
    .await;
    assert!(
        answer.text().contains(": keepalive\n\n"),
        "{}",
        answer.text()
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_non_blocking_call_answers_json_even_to_a_streaming_client() {
    let served = serve(Config::default());
    let asked = call(1, "ensemblr_get_workspace_status", &json!({}));
    let answer = send(
        served.port(),
        post(&served, "/mcp", &asked, &[SSE]).as_bytes(),
    )
    .await;
    assert_eq!(answer.header("content-type"), Some("application/json"));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn notifications_cancelled_drops_the_call_it_names() {
    let served = serve(Config::default());
    let asked = call(
        7,
        "ensemblr_ask_user_question",
        &json!({"questions": [{"question": "Which?", "options": [{"label": "a"}, {"label": "b"}]}]}),
    );
    let mut waiting = TcpStream::connect(("127.0.0.1", served.port()))
        .await
        .unwrap();
    waiting
        .write_all(post(&served, "/mcp", &asked, &[]).as_bytes())
        .await
        .unwrap();
    served.until(Happened::Started, Op::AskUserQuestion).await;

    let cancel = json!({"jsonrpc": "2.0", "method": "notifications/cancelled",
                        "params": {"requestId": 7, "reason": "user"}});
    assert_eq!(rpc(&served, &cancel).await.status, 202);

    let answer = tokio::time::timeout(PATIENCE, read_answer(&mut waiting))
        .await
        .unwrap();
    assert_eq!(answer.json()["error"]["code"], -32800);
    served.until(Happened::Dropped, Op::AskUserQuestion).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_tool_list_is_cut_per_audience() {
    let served = serve(Config::default());
    let names = |answer: &transport_support::Answer| -> Vec<String> {
        answer.json()["result"]["tools"]
            .as_array()
            .unwrap()
            .iter()
            .map(|tool| tool["name"].as_str().unwrap().to_owned())
            .collect()
    };
    let list = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list"});
    let root = names(&rpc(&served, &list).await);
    assert!(
        root.iter()
            .any(|name| name == "ensemblr_start_conversation")
    );

    let parent: SessionId = "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d72".parse().unwrap();
    let leaf = served
        .registry
        .mint(Origin {
            memory: ensemblr_control::audience::MemoryUse::Off,
            kind: OriginKind::Session {
                session: "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d73".parse().unwrap(),
                harness: HarnessId::ClaudeCode,
            },
            workspace: None,
            lineage: Lineage::spawned(parent, None, true, SpawnKind::Child),
            has_chat_tab: true,
            spelling: Spelling::Mcp,
        })
        .unwrap();
    let as_leaf = Served {
        token: leaf,
        ..served
    };
    let leaf_tools = names(&rpc(&as_leaf, &list).await);
    assert!(
        !leaf_tools
            .iter()
            .any(|name| name == "ensemblr_start_conversation")
    );

    let workspace = "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d00".parse().unwrap();
    let terminal = as_leaf.registry.terminal(workspace, "ws:w:run").unwrap();
    let as_terminal = Served {
        token: terminal,
        ..as_leaf
    };
    let terminal_tools = names(&rpc(&as_terminal, &list).await);
    assert!(
        !terminal_tools
            .iter()
            .any(|name| name == "ensemblr_set_name")
    );
}
