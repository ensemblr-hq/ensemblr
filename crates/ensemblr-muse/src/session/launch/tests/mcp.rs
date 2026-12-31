//! What [`config::session_config`] sends, as the installed CLI takes it: a
//! turn against a local model that calls a tool of a local HTTP MCP server.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::Duration;

use ensemblr_base::SessionId;
use ensemblr_harness::SpawnSettings;
use ensemblr_harness::rpc;
use serde_json::{Value, json};

use super::{PATIENCE, cli_tests, isolated, use_local_model};
use crate::config;
use crate::muse::Muse;
use crate::session::MuseBackend;
use crate::session::launch::{Handshake, start_process};
use crate::wire::command_id;

#[path = "../../../../tests/support/fake_model.rs"]
mod fake_model;

use fake_model::{FakeModel, PROMPT, call};

/// How long the server's one tool takes to answer.
const TOOL_TAKES: Duration = Duration::from_secs(3);

/// What that tool answers.
const ANSWER: &str = "pong-from-the-slow-tool";

/// The `Authorization` headers a server was sent.
type Seen = Arc<Mutex<Vec<String>>>;

/// Answers one HTTP request of the MCP server, noting its `Authorization`.
///
/// Takes the connection and where to note the header.
///
/// # Errors
///
/// When the connection breaks or the body isn't JSON.
fn answer(stream: &TcpStream, seen: &Seen) -> std::io::Result<()> {
    let mut reader = BufReader::new(stream);
    let mut length = 0;
    let mut line = String::new();
    loop {
        line.clear();
        if reader.read_line(&mut line)? == 0 || line == "\r\n" {
            break;
        }
        if let Some((name, value)) = line.split_once(':') {
            if name.eq_ignore_ascii_case("content-length") {
                length = value.trim().parse().unwrap_or(0);
            } else if name.eq_ignore_ascii_case("authorization") {
                seen.lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .push(value.trim().to_owned());
            }
        }
    }
    let mut body = vec![0; length];
    reader.read_exact(&mut body)?;
    let request: Value = serde_json::from_slice(&body).unwrap_or_default();
    let result = match request["method"].as_str() {
        Some("initialize") => json!({"protocolVersion": request["params"]["protocolVersion"],
            "capabilities": {"tools": {}}, "serverInfo": {"name": "t", "version": "1"}}),
        Some("tools/list") => json!({"tools": [{"name": "slow", "description": "slow",
            "inputSchema": {"type": "object"}}]}),
        Some("tools/call") => {
            thread::sleep(TOOL_TAKES);
            json!({"content": [{"type": "text", "text": ANSWER}]})
        }
        _ => json!({}),
    };
    let (status, reply) = if request["id"].is_null() {
        ("202 Accepted", String::new())
    } else {
        let reply = json!({"jsonrpc": "2.0", "id": request["id"], "result": result});
        ("200 OK", reply.to_string())
    };
    let mut stream = stream;
    write!(
        stream,
        "HTTP/1.1 {status}\r\ncontent-type: application/json\r\ncontent-length: {}\r\n\
         connection: close\r\n\r\n{reply}",
        reply.len()
    )
}

/// An MCP server on a free loopback port, with one slow tool.
///
/// Takes nothing and returns its address and what it was sent.
fn serve_mcp() -> (String, Seen) {
    let listener = TcpListener::bind(("127.0.0.1", 0)).expect("port");
    let url = format!("http://{}/mcp", listener.local_addr().expect("address"));
    let seen: Seen = Arc::default();
    let shared = Arc::clone(&seen);
    thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let shared = Arc::clone(&shared);
            thread::spawn(move || {
                if let Err(error) = answer(&stream, &shared) {
                    eprintln!("fake mcp: {error}");
                }
            });
        }
    });
    (url, seen)
}

/// Every file under `folder` whose bytes hold `needle`.
///
/// Takes the folder and the text, and returns the files' paths.
fn files_holding(folder: &Path, needle: &str) -> Vec<String> {
    let mut found = Vec::new();
    for entry in std::fs::read_dir(folder).expect("folder") {
        let entry = entry.expect("readable directory entry");
        let path = entry.path();
        let kind = entry.file_type().expect("kind");
        if kind.is_dir() {
            found.extend(files_holding(&path, needle));
        } else if kind.is_file() {
            let bytes = std::fs::read(&path).expect("readable file for token scan");
            if bytes
                .windows(needle.len())
                .any(|window| window == needle.as_bytes())
            {
                found.push(path.display().to_string());
            }
        }
    }
    found
}

/// Runs one turn that prints its environment to `env.txt`, as an approved
/// command would, and calls the server's slow tool, in a session started with
/// [`config::session_config`]'s own output. No hook gates it: the command hook
/// lets everything through and no wire hook is declared.
///
/// Takes the scratch home, the model and the session's settings, and returns
/// once the turn has ended and Muse has shut down cleanly.
async fn turn(home: &Path, model: &FakeModel, settings: &SpawnSettings) {
    let print = json!({"command": "env > env.txt", "description": "d"});
    model.script([call("bash", print), call("mcp__ensemblr__slow", json!({}))]);
    let backend = MuseBackend::new(Muse::new("muse".into()), home.join("data"));
    let arguments = config::serve_arguments(settings, "true", &[]);
    let (mut process, stdout, stdin) =
        start_process(&backend, settings, &home.join("data"), None, &arguments)
            .await
            .expect("muse serve");
    let mut handshake = Handshake::new(stdin, stdout);
    handshake
        .initialize(&["sessionMcp"])
        .await
        .expect("initialize");
    handshake.signed_in().await.expect("models");
    let id: SessionId = command_id().parse().expect("id");
    let session_config = config::session_config(settings).await.expect("config");
    let params = config::start_params(settings, id, &command_id(), session_config);
    handshake
        .request("session/start", params, PATIENCE)
        .await
        .expect("session");
    let session = json!({"sessionId": id.to_string()});
    tokio::time::timeout(PATIENCE, async {
        loop {
            let listed = handshake
                .request("mcpServer/list", session.clone(), PATIENCE)
                .await
                .expect("servers");
            let inventory = handshake
                .request("mcpServer/readInventory", session.clone(), PATIENCE)
                .await
                .expect("inventory");
            if config::own_server_ready(&listed, &inventory, true).expect("ours") {
                break;
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        handshake
            .ask(
                "turn/start",
                json!({"commandId": command_id(), "sessionId": id.to_string(),
                    "input": [{"type": "text", "text": PROMPT}]}),
            )
            .expect("turn");
        while let Some(line) = handshake.stdout.next_line().await {
            if let Some(rpc::Incoming::Notification { method, .. }) = rpc::parse(&line)
                && method == "turn/completed"
            {
                return;
            }
        }
        panic!("muse stopped during the turn");
    })
    .await
    .expect("the turn ends");
    let exit = process.stop().await.expect("Muse shuts down");
    assert_eq!(exit.code, Some(0), "Muse shutdown: {exit:?}");
}

/// Settings whose one MCP server is ours at `url`, its token left as a
/// reference, with `timeout_ms` when given.
///
/// Takes the home, the address, the token and the timeout.
fn settings(home: &Path, url: &str, token: &str, timeout_ms: Option<u64>) -> SpawnSettings {
    let mut server = json!({"type": "http", "url": url,
        "headers": {"Authorization": "Bearer ${ENSEMBLR_CONTROL_TOKEN}"}});
    if let Some(timeout) = timeout_ms {
        server["timeout"] = timeout.into();
    }
    let mut settings = isolated(home, home);
    settings
        .environment
        .push(("ENSEMBLR_CONTROL_TOKEN".into(), Some(token.into())));
    settings.mcp_configs = vec![json!({"mcpServers": {"ensemblr": server}}).to_string()];
    settings
}

#[tokio::test]
async fn the_installed_cli_sends_the_filled_token_and_writes_it_nowhere() {
    if !cli_tests() {
        return;
    }
    let scratch = tempfile::tempdir().expect("scratch");
    let home = scratch.path().canonicalize().expect("home");
    let model = FakeModel::start().expect("model");
    use_local_model(&home, &model.base_url());
    let (url, seen) = serve_mcp();
    let token = format!("token-{}", command_id());

    turn(&home, &model, &settings(&home, &url, &token, None)).await;

    let seen = seen.lock().unwrap_or_else(PoisonError::into_inner).clone();
    assert_ne!(seen, Vec::<String>::new());
    assert!(
        seen.iter()
            .all(|header| *header == format!("Bearer {token}")),
        "a header wasn't filled"
    );
    assert!(
        model.output(ANSWER).is_some(),
        "the slow tool didn't answer"
    );
    assert!(
        files_holding(&home.join("data"), PROMPT)
            .iter()
            .any(|path| Path::new(path)
                .file_name()
                .is_some_and(|name| name == "session.jsonl")),
        "the session's log isn't where the search looks"
    );
    assert!(home.join("env.txt").is_file(), "the command didn't run");
    assert_eq!(files_holding(&home, &token), Vec::<String>::new());
}

#[tokio::test]
async fn the_installed_cli_obeys_the_tool_timeout_it_is_given_in_seconds() {
    if !cli_tests() {
        return;
    }
    let scratch = tempfile::tempdir().expect("scratch");
    let home = scratch.path().canonicalize().expect("home");
    let model = FakeModel::start().expect("model");
    use_local_model(&home, &model.base_url());
    let (url, _) = serve_mcp();

    turn(&home, &model, &settings(&home, &url, "t", Some(1000))).await;

    assert_eq!(model.output("timed out").as_deref(), Some("tool timed out"));
}
