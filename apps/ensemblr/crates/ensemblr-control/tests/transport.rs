//! The control server's transport (phase 12's §8 test 4): the token on
//! every route, the Host and Origin guards, the body cap, the methods, the
//! connection cap, a hang-up or the server's stop dropping the call, and
//! the deadline detaching one that outlasts it. A real server on a stub dispatcher.
#[allow(
    dead_code,
    reason = "each test binary uses a different part of the support module"
)]
mod transport_support;

use std::time::Duration;

use ensemblr_control::Op;
use ensemblr_control::server::Config;
use ensemblr_core::AutomationName;
use serde_json::json;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use transport_support::{Happened, PATIENCE, head, post, read_answer, send, serve, with_body};

const UNKNOWN: &str = "This control token has ended: Ensemblr restarted, or the process it was made for is gone. Your Ensemblr tools come back with your next turn. Finish this one without them and say what is left.";

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn every_route_wants_a_live_token() {
    let served = serve(Config::default());
    let host = format!("127.0.0.1:{}", served.port());
    let stranger = ensemblr_control::Token::from_bytes([7; 16]);
    for (method, path) in [
        ("GET", "/health"),
        ("POST", "/invoke"),
        ("POST", "/mcp"),
        ("GET", "/nowhere"),
    ] {
        for token in [None, Some(&stranger)] {
            let raw = with_body(&head(method, path, &host, token, &[]), "{}");
            let answer = send(served.port(), raw.as_bytes()).await;
            assert_eq!(answer.status, 401, "{method} {path}");
            assert_eq!(
                answer.json(),
                json!({"ok": false, "code": "denied-permission", "error": UNKNOWN})
            );
        }
    }
    let raw = head("GET", "/health", &host, Some(&served.token), &[]) + "\r\n";
    let answer = send(served.port(), raw.as_bytes()).await;
    assert_eq!((answer.status, answer.json()), (200, json!({"ok": true})));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn only_a_loopback_host_and_origin_get_in() {
    let served = serve(Config::default());
    let port = served.port();
    let health = |host: &str, extra: &[(&str, &str)]| {
        head("GET", "/health", host, Some(&served.token), extra) + "\r\n"
    };
    let refused = [
        "localhost.",
        "127.0.0.2",
        "127.1",
        "0.0.0.0",
        "[::1]",
        "user@localhost",
        "localhost.evil.com",
        "evil.com:80",
    ];
    for host in refused {
        let answer = send(port, health(host, &[]).as_bytes()).await;
        assert_eq!(answer.status, 403, "{host}");
    }
    for host in [format!("127.0.0.1:{port}"), "LOCALHOST".to_owned()] {
        let answer = send(port, health(&host, &[]).as_bytes()).await;
        assert_eq!(answer.status, 200, "{host}");
    }
    let host = format!("127.0.0.1:{port}");
    let foreign = send(
        port,
        health(&host, &[("Origin", "http://evil.com")]).as_bytes(),
    )
    .await;
    assert_eq!(foreign.status, 403);
    assert!(foreign.header("access-control-allow-origin").is_none());
    let local = send(
        port,
        health(&host, &[("Origin", "http://localhost:3000")]).as_bytes(),
    )
    .await;
    assert_eq!(local.status, 200);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_body_past_the_cap_is_refused_as_it_streams() {
    let served = serve(Config::default());
    let host = format!("127.0.0.1:{}", served.port());
    let mut raw = head(
        "POST",
        "/invoke",
        &host,
        Some(&served.token),
        &[("Transfer-Encoding", "chunked")],
    )
    .into_bytes();
    raw.extend_from_slice(b"\r\n");
    let body = vec![b' '; 1_000_001];
    raw.extend_from_slice(format!("{:x}\r\n", body.len()).as_bytes());
    raw.extend_from_slice(&body);
    raw.extend_from_slice(b"\r\n0\r\n\r\n");

    let answer = send(served.port(), &raw).await;

    assert_eq!(answer.status, 413);
    assert_eq!(served.stub.seen.lock().unwrap().started.len(), 0);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_methods_and_paths_the_server_doesnt_serve() {
    let served = serve(Config::default());
    let host = format!("127.0.0.1:{}", served.port());
    for method in ["GET", "DELETE"] {
        let raw = head(method, "/mcp", &host, Some(&served.token), &[]) + "\r\n";
        let answer = send(served.port(), raw.as_bytes()).await;
        assert_eq!(answer.status, 405, "{method}");
        assert_eq!(answer.header("allow"), Some("POST"));
    }
    let raw = head("GET", "/elsewhere", &host, Some(&served.token), &[]) + "\r\n";
    assert_eq!(send(served.port(), raw.as_bytes()).await.status, 404);
    let not_json = with_body(
        &head("POST", "/invoke", &host, Some(&served.token), &[]),
        "{op",
    );
    assert_eq!(send(served.port(), not_json.as_bytes()).await.status, 400);
    let unknown = post(&served, "/invoke", &json!({"op": "launchRockets"}), &[]);
    assert_eq!(send(served.port(), unknown.as_bytes()).await.status, 400);
    let no_op = post(&served, "/invoke", &json!({"args": {}}), &[]);
    assert_eq!(send(served.port(), no_op.as_bytes()).await.status, 400);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn invoke_answers_every_envelope_with_a_200() {
    let served = serve(Config::default());
    let call = |op: &str, args| post(&served, "/invoke", &json!({"op": op, "args": args}), &[]);

    let status = send(
        served.port(),
        call("getWorkspaceStatus", json!({})).as_bytes(),
    )
    .await;
    assert_eq!(status.status, 200);
    assert_eq!(
        status.json(),
        json!({"ok": true, "result": {"workspaceId": "w", "status": "in-progress"}})
    );
    let refused = send(
        served.port(),
        call("setName", json!({"title": "x"})).as_bytes(),
    )
    .await;
    assert_eq!(refused.status, 200);
    assert_eq!(refused.json()["code"], "denied-scope");
    let bad = send(
        served.port(),
        call("setName", json!({"label": "x"})).as_bytes(),
    )
    .await;
    assert_eq!(
        (bad.status, bad.json()["code"].clone()),
        (200, json!("invalid-args"))
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_withheld_op_is_refused_before_its_arguments_are_parsed() {
    let served = serve(Config::default());
    let automation = served
        .registry
        .mint_automation(
            "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d01".parse().unwrap(),
            AutomationName::new("factory-dispatch").unwrap(),
            "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d02".parse().unwrap(),
        )
        .unwrap();
    let host = format!("127.0.0.1:{}", served.port());
    let body = json!({"op": "getAppSettings", "args": {"nope": 1}}).to_string();

    for (token, code) in [
        (&served.token, "denied-scope"),
        (&automation, "denied-permission"),
    ] {
        let call = with_body(&head("POST", "/invoke", &host, Some(token), &[]), &body);
        let refused = send(served.port(), call.as_bytes()).await;
        assert_eq!(refused.json()["code"], code, "{}", refused.text());
    }
    assert_eq!(served.stub.seen.lock().unwrap().started, Vec::<Op>::new());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_connection_past_the_cap_waits_for_one_to_close() {
    let served = serve(Config {
        connections: 4,
        ..Config::default()
    });
    let port = served.port();
    let mut held = Vec::new();
    for _ in 0..4 {
        held.push(TcpStream::connect(("127.0.0.1", port)).await.unwrap());
    }
    let raw = head(
        "GET",
        "/health",
        &format!("127.0.0.1:{port}"),
        Some(&served.token),
        &[],
    ) + "\r\n";
    let mut waiting = TcpStream::connect(("127.0.0.1", port)).await.unwrap();
    waiting.write_all(raw.as_bytes()).await.unwrap();
    let mut reading = Box::pin(async move { read_answer(&mut waiting).await });

    let early = tokio::time::timeout(Duration::from_millis(300), &mut reading).await;
    assert!(early.is_err(), "the fifth connection was served at once");
    drop(held.pop());
    let answer = tokio::time::timeout(PATIENCE, reading).await.unwrap();
    assert_eq!(answer.status, 200);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_caller_hanging_up_drops_its_call() {
    let served = serve(Config::default());
    for (op, args) in [
        ("waitForAgents", json!({})),
        (
            "askUserQuestion",
            json!({"questions": [{"question": "Which?", "options": [{"label": "a"}, {"label": "b"}]}]}),
        ),
    ] {
        let raw = post(&served, "/invoke", &json!({"op": op, "args": args}), &[]);
        let mut stream = TcpStream::connect(("127.0.0.1", served.port()))
            .await
            .unwrap();
        stream.write_all(raw.as_bytes()).await.unwrap();
        let op = Op::from_name(op).unwrap();
        served.until(Happened::Started, op).await;

        drop(stream);

        served.until(Happened::Dropped, op).await;
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_call_past_the_deadline_times_out_and_runs_on() {
    let served = serve(Config {
        deadline: Duration::from_millis(50),
        ..Config::default()
    });
    let raw = post(&served, "/invoke", &json!({"op": "listModels"}), &[]);

    let answer = send(served.port(), raw.as_bytes()).await;

    assert_eq!(answer.status, 200);
    assert_eq!(answer.json()["code"], "timeout");
    served.until(Happened::Finished, Op::ListModels).await;
    assert!(!served.happened(Happened::Dropped, Op::ListModels));
    assert_eq!(served.running.dispatched(), 1);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn stopping_the_server_drops_a_call_that_outlasted_the_deadline() {
    let served = serve(Config {
        deadline: Duration::from_millis(50),
        ..Config::default()
    });
    let raw = post(&served, "/invoke", &json!({"op": "listRunScripts"}), &[]);
    let answer = send(served.port(), raw.as_bytes()).await;
    assert_eq!(answer.json()["code"], "timeout");

    drop(served.running);

    let deadline = tokio::time::Instant::now() + PATIENCE;
    while !served
        .stub
        .seen
        .lock()
        .unwrap()
        .dropped
        .contains(&Op::ListRunScripts)
    {
        assert!(tokio::time::Instant::now() < deadline, "the call ran on");
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_released_token_is_refused_at_once() {
    let served = serve(Config::default());
    let session = "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d71".parse().unwrap();
    assert!(served.registry.release_session(session));
    let raw = post(
        &served,
        "/invoke",
        &json!({"op": "getWorkspaceStatus"}),
        &[],
    );
    assert_eq!(send(served.port(), raw.as_bytes()).await.status, 401);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_token_released_during_the_body_upload_is_refused() {
    let served = serve(Config::default());
    let session = "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d71".parse().unwrap();
    let raw = post(
        &served,
        "/invoke",
        &json!({"op": "getWorkspaceStatus"}),
        &[("Expect", "100-continue")],
    );
    let head_end = raw.find("\r\n\r\n").unwrap() + 4;
    let (started, body) = raw.as_bytes().split_at(head_end);
    let mut stream = TcpStream::connect(("127.0.0.1", served.port()))
        .await
        .unwrap();
    stream.write_all(started).await.unwrap();
    // The server sends 100 Continue once it passed the token check and
    // started reading the body.
    let mut continued = Vec::new();
    while !continued.ends_with(b"\r\n\r\n") {
        let mut byte = [0];
        tokio::time::timeout(PATIENCE, stream.read_exact(&mut byte))
            .await
            .unwrap()
            .unwrap();
        continued.push(byte[0]);
    }
    assert!(continued.starts_with(b"HTTP/1.1 100"));

    assert!(served.registry.release_session(session));
    stream.write_all(body).await.unwrap();

    assert_eq!(read_answer(&mut stream).await.status, 401);
    assert_eq!(served.running.dispatched(), 0);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn stopping_the_server_drops_the_calls_still_running() {
    let served = serve(Config::default());
    let asked = json!({"op": "askUserQuestion", "args": {"questions": [
        {"question": "Which?", "options": [{"label": "a"}, {"label": "b"}]},
    ]}});
    let mut invoked = TcpStream::connect(("127.0.0.1", served.port()))
        .await
        .unwrap();
    let raw = post(&served, "/invoke", &asked, &[]);
    invoked.write_all(raw.as_bytes()).await.unwrap();
    let waits = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call",
                       "params": {"name": "ensemblr_wait_for_agents", "arguments": {}}});
    let mut streamed = TcpStream::connect(("127.0.0.1", served.port()))
        .await
        .unwrap();
    let sse = ("Accept", "application/json, text/event-stream");
    let raw = post(&served, "/mcp", &waits, &[sse]);
    streamed.write_all(raw.as_bytes()).await.unwrap();
    served.until(Happened::Started, Op::AskUserQuestion).await;
    served.until(Happened::Started, Op::WaitForAgents).await;

    drop(served.running);

    let deadline = tokio::time::Instant::now() + PATIENCE;
    for op in [Op::AskUserQuestion, Op::WaitForAgents] {
        while !served.stub.seen.lock().unwrap().dropped.contains(&op) {
            assert!(tokio::time::Instant::now() < deadline, "{op:?} ran on");
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    }
    assert_eq!(read_answer(&mut invoked).await.status, 503);
}
