//! A server started in this process, in a temporary directory, and what a
//! test asks it: the server's own tests, Concierge's compatibility tests
//! and Ensemblr's daemon's (phase 16). Behind the `testing` feature; never
//! in a release build. It signs in through a [`RecordingMailer`], runs on a
//! [`ManualClock`] and reaches nothing but loopback.

#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::missing_panics_doc,
    clippy::missing_errors_doc,
    clippy::must_use_candidate,
    reason = "a server or an answer that isn't what the helpers expect should fail the test"
)]

use std::fs;
use std::future::Future;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use ensemblr_base::{EmailAddress, MachineId};
use ensemblr_event::Hlc;
use ensemblr_sync::client::{ServerAddress, SyncClient};
use ensemblr_sync::wire::{MachineToken, WireEvent};
use futures_util::{SinkExt as _, StreamExt as _};
use serde_json::{Value, json};
use tempfile::TempDir;
use tokio::net::TcpStream;
use tokio::runtime::Runtime;
use tokio::sync::mpsc;
use tokio_tungstenite::tungstenite::client::IntoClientRequest as _;
use tokio_tungstenite::tungstenite::http::HeaderValue;
use tokio_tungstenite::tungstenite::{self, Message};
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream};
use uuid::Uuid;

use crate::{Config, ManualClock, RecordingMailer, RunningServer, start_with_clock};

/// How often the test servers check their push sockets' tokens.
pub const PUSH_INTERVAL: Duration = Duration::from_millis(200);

/// A push socket as the test opened it.
pub type RawSocket = WebSocketStream<MaybeTlsStream<TcpStream>>;

/// A push socket read in the background: what it pushed, then `None` when
/// it closed.
#[derive(Debug)]
pub struct PushSocket {
    pushes: mpsc::UnboundedReceiver<Option<Value>>,
}

/// A running server with its own database, mailer and clock.
#[derive(Debug)]
pub struct TestServer {
    pub runtime: Runtime,
    pub mailer: Arc<RecordingMailer>,
    pub clock: Arc<ManualClock>,
    server: Option<RunningServer>,
    config: Config,
    dir: TempDir,
    agent: ureq::Agent,
}

/// What the server answered.
#[derive(Debug)]
pub struct Answer {
    pub status: u16,
    pub body: Value,
    pub retry_after: Option<String>,
}

impl Answer {
    /// The `kind` of an error body.
    pub fn kind(&self) -> &str {
        self.body["kind"].as_str().unwrap_or("")
    }
}

/// What a page of the server answered, with its headers and raw body.
#[derive(Debug)]
pub struct Web {
    pub status: u16,
    headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

impl Web {
    /// The value of the header `name`, if the answer has one.
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(held, _)| held.eq_ignore_ascii_case(name))
            .map(|(_, value)| value.as_str())
    }

    /// The body as text.
    pub fn text(&self) -> String {
        String::from_utf8_lossy(&self.body).into_owned()
    }
}

/// Fails unless `items` is empty, and shows what is there when it isn't.
pub fn assert_none<T: std::fmt::Debug>(items: &[T]) {
    assert!(items.is_empty(), "expected nothing, found {items:?}");
}

/// The Machine id `n`.
pub fn machine(n: u128) -> MachineId {
    MachineId::from_uuid(Uuid::from_u128(n))
}

/// The email address `text`.
pub fn address(text: &str) -> EmailAddress {
    EmailAddress::parse(text).unwrap()
}

impl TestServer {
    /// A server with the defaults.
    pub fn start() -> Self {
        Self::start_with(|_| {})
    }

    /// A server with the defaults as `change` changes them.
    pub fn start_with(change: impl FnOnce(&mut Config)) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let mut config = Config {
            listen: "127.0.0.1:0".parse().unwrap(),
            database: dir.path().join("concierge.db"),
            address: Some("https://sync.example.com".to_owned()),
            push_interval: PUSH_INTERVAL,
            // Tests that move the clock end leases with `sweep_turns`, so
            // nothing races them.
            turn_sweep: None,
            ..Config::default()
        };
        change(&mut config);
        let runtime = Runtime::new().unwrap();
        let mailer = Arc::new(RecordingMailer::new());
        let clock = Arc::new(ManualClock::new());
        let agent = ureq::Agent::config_builder()
            .http_status_as_error(false)
            .proxy(None)
            .build()
            .into();
        let mut server = Self {
            runtime,
            mailer,
            clock,
            server: None,
            config,
            dir,
            agent,
        };
        server.boot();
        server
    }

    fn boot(&mut self) {
        let running = self
            .runtime
            .block_on(start_with_clock(
                self.config.clone(),
                Arc::clone(&self.mailer) as _,
                Arc::clone(&self.clock) as _,
            ))
            .unwrap();
        self.server = Some(running);
    }

    /// Stops the server and starts it again on the same database, with the
    /// config as `change` changes it.
    pub fn restart_with(&mut self, change: impl FnOnce(&mut Config)) {
        if let Some(server) = self.server.take() {
            self.runtime.block_on(server.shutdown()).unwrap();
        }
        change(&mut self.config);
        self.boot();
    }

    fn url(&self, path: &str) -> String {
        let address = self.server.as_ref().unwrap().local_addr();
        format!("http://{address}{path}")
    }

    pub fn post(&self, path: &str, body: &Value) -> Answer {
        self.post_from(path, body, None)
    }

    /// POSTs as if a reverse proxy on loopback forwarded it from `ip`.
    pub fn post_from(&self, path: &str, body: &Value, ip: Option<&str>) -> Answer {
        let mut request = self.agent.post(self.url(path));
        if let Some(ip) = ip {
            request = request.header("X-Forwarded-For", ip);
        }
        answer(request.send_json(body).unwrap())
    }

    /// POSTs `body` signed in with `token`.
    pub fn post_as(&self, path: &str, token: &str, body: &Value) -> Answer {
        answer(
            self.agent
                .post(self.url(path))
                .header("Authorization", format!("Bearer {token}"))
                .send_json(body)
                .unwrap(),
        )
    }

    /// POSTs `text` as a JSON body, whatever it holds.
    pub fn post_text(&self, path: &str, text: &str) -> Answer {
        answer(
            self.agent
                .post(self.url(path))
                .header("Content-Type", "application/json")
                .send(text)
                .unwrap(),
        )
    }

    pub fn get(&self, path: &str, token: Option<&str>) -> Answer {
        let mut request = self.agent.get(self.url(path));
        if let Some(token) = token {
            request = request.header("Authorization", format!("Bearer {token}"));
        }
        answer(request.call().unwrap())
    }

    pub fn delete(&self, path: &str, token: &str) -> Answer {
        answer(
            self.agent
                .delete(self.url(path))
                .header("Authorization", format!("Bearer {token}"))
                .call()
                .unwrap(),
        )
    }

    /// GETs a page, sending `cookie` if there is one. Redirects aren't
    /// followed.
    pub fn web_get(&self, path: &str, cookie: Option<&str>) -> Web {
        let mut request = web_agent().get(self.url(path));
        if let Some(cookie) = cookie {
            request = request.header("Cookie", cookie);
        }
        web(request.call().unwrap())
    }

    /// POSTs an HTML form to a page. Redirects aren't followed.
    pub fn web_post(&self, path: &str, form: &str) -> Web {
        web(web_agent()
            .post(self.url(path))
            .header("Content-Type", "application/x-www-form-urlencoded")
            .send(form)
            .unwrap())
    }

    /// Asks for a code for `email`.
    pub fn request_code(&self, email: &str) -> Answer {
        self.post("/v1/codes", &json!({ "email": email }))
    }

    /// Tries to sign `machine` in with `code`.
    pub fn try_sign_in(&self, email: &str, code: &str, machine: MachineId) -> Answer {
        self.post(
            "/v1/sign-in",
            &json!({
                "email": email,
                "code": code,
                "machine": machine.to_string(),
                "machine_name": format!("machine {machine}"),
            }),
        )
    }

    /// The code last mailed to `email`.
    pub fn code_for(&self, email: &str) -> String {
        self.mailer
            .last_code(&address(email))
            .unwrap()
            .as_str()
            .to_owned()
    }

    /// Signs `machine` in to `email`'s Account, answering its token.
    pub fn sign_in(&self, email: &str, machine: MachineId) -> String {
        let sent = self.request_code(email);
        assert_eq!(sent.status, 200, "{sent:?}");
        let signed_in = self.try_sign_in(email, &self.code_for(email), machine);
        assert_eq!(signed_in.status, 200, "{signed_in:?}");
        signed_in.body["token"].as_str().unwrap().to_owned()
    }

    /// The ids of the Machines signed in to the token's Account.
    pub fn machine_ids(&self, token: &str) -> Vec<String> {
        let account = self.get("/v1/account", Some(token));
        assert_eq!(account.status, 200, "{account:?}");
        account.body["machines"]
            .as_array()
            .unwrap()
            .iter()
            .map(|machine| machine["id"].as_str().unwrap().to_owned())
            .collect()
    }

    /// Where the server listens.
    pub fn address(&self) -> std::net::SocketAddr {
        self.server.as_ref().unwrap().local_addr()
    }

    /// A client of this server, as the daemon makes one.
    pub fn client(&self) -> SyncClient {
        let address = self.server.as_ref().unwrap().local_addr();
        SyncClient::new(ServerAddress::parse(&format!("http://{address}")).unwrap())
    }

    /// Signs `machine` in to `email`'s Account, answering its token as the
    /// client takes it.
    pub fn machine_token(&self, email: &str, machine: MachineId) -> MachineToken {
        MachineToken::new(self.sign_in(email, machine))
    }

    /// Runs `future`, which may use the client, on the server's runtime.
    pub fn run<T>(&self, future: impl Future<Output = T>) -> T {
        self.runtime.block_on(future)
    }

    /// Ends the turn leases that have run out by the test clock.
    pub fn sweep_turns(&self) {
        self.runtime
            .block_on(self.server.as_ref().unwrap().sweep_turns());
    }

    /// A directory for the files the test uploads and downloads.
    pub fn files(&self) -> &Path {
        self.dir.path()
    }

    /// The server's database, which a test may read to see what the server
    /// holds.
    pub fn database(&self) -> PathBuf {
        self.config.database.clone()
    }

    /// Where the server keeps its blobs.
    pub fn blobs_dir(&self) -> PathBuf {
        self.dir.path().join("blobs")
    }

    /// PUTs `bytes` to `path` as a body of unknown length, which the
    /// server can only hold to its limit as it reads.
    pub fn put_streamed(&self, path: &str, token: &str, mut bytes: &[u8]) -> Answer {
        answer(
            self.agent
                .put(self.url(path))
                .header("Authorization", format!("Bearer {token}"))
                .header("Content-Type", "application/octet-stream")
                .send(ureq::SendBody::from_reader(&mut bytes))
                .unwrap(),
        )
    }

    /// Opens a push socket with `token` and keeps reading it in the
    /// background, so it answers the server's pings as a Machine's does,
    /// or answers the HTTP status that refused it.
    pub fn connect_push(&self, token: &str) -> Result<PushSocket, u16> {
        let mut socket = self.connect_push_raw(token)?;
        let (sender, pushes) = mpsc::unbounded_channel();
        self.runtime.spawn(async move {
            while let Some(message) = socket.next().await {
                match message {
                    Ok(Message::Text(text)) => {
                        let push = serde_json::from_str(text.as_str()).unwrap();
                        let _ = sender.send(Some(push));
                    }
                    Ok(Message::Close(_)) | Err(_) => break,
                    Ok(_) => {}
                }
            }
            let _ = sender.send(None);
        });
        Ok(PushSocket { pushes })
    }

    /// The next JSON message pushed down `socket`, or `None` once it
    /// closes. Gives up after a few seconds.
    pub fn next_push(&self, socket: &mut PushSocket) -> Option<Value> {
        self.runtime.block_on(async {
            tokio::time::timeout(Duration::from_secs(5), socket.pushes.recv())
                .await
                .expect("nothing was pushed in time")
                .flatten()
        })
    }

    /// Opens a push socket that nothing reads until the test does, so it
    /// answers no pings until then, or answers the HTTP status that
    /// refused it.
    pub fn connect_push_raw(&self, token: &str) -> Result<RawSocket, u16> {
        let address = self.server.as_ref().unwrap().local_addr();
        let mut request = format!("ws://{address}/v1/push")
            .into_client_request()
            .unwrap();
        request.headers_mut().insert(
            "authorization",
            HeaderValue::from_str(&format!("Bearer {token}")).unwrap(),
        );
        match self
            .runtime
            .block_on(tokio_tungstenite::connect_async(request))
        {
            Ok((socket, _)) => Ok(socket),
            Err(tungstenite::Error::Http(response)) => Err(response.status().as_u16()),
            Err(error) => panic!("couldn't connect: {error}"),
        }
    }

    /// Sends `text` down a raw push socket.
    pub fn send_raw(&self, socket: &mut RawSocket, text: String) {
        self.runtime
            .block_on(socket.send(Message::Text(text.into())))
            .unwrap();
    }

    /// The next JSON message on a raw push socket, or `None` once it
    /// closes. Gives up after a few seconds.
    pub fn next_raw_push(&self, socket: &mut RawSocket) -> Option<Value> {
        self.runtime.block_on(async {
            tokio::time::timeout(Duration::from_secs(5), async {
                while let Some(message) = socket.next().await {
                    match message {
                        Ok(Message::Text(text)) => {
                            return Some(serde_json::from_str(text.as_str()).unwrap());
                        }
                        Ok(Message::Close(_)) | Err(_) => return None,
                        Ok(_) => {}
                    }
                }
                None
            })
            .await
            .expect("nothing was pushed in time")
        })
    }

    /// A config file for the CLI that names this server's database.
    pub fn config_file(&self) -> PathBuf {
        let path = self.dir.path().join("config.toml");
        fs::write(
            &path,
            format!(
                "database = '{}'\n[mail]\ntransport = \"log\"\n",
                self.config.database.display()
            ),
        )
        .unwrap();
        path
    }
}

impl Drop for TestServer {
    fn drop(&mut self) {
        if let Some(server) = self.server.take() {
            let _ = self.runtime.block_on(server.shutdown());
        }
    }
}

/// An agent that shows redirects as they come.
fn web_agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .http_status_as_error(false)
        .max_redirects(0)
        .max_redirects_will_error(false)
        .proxy(None)
        .build()
        .into()
}

fn web(mut response: ureq::http::Response<ureq::Body>) -> Web {
    let headers = response
        .headers()
        .iter()
        .map(|(name, value)| {
            (
                name.as_str().to_owned(),
                String::from_utf8_lossy(value.as_bytes()).into_owned(),
            )
        })
        .collect();
    Web {
        status: response.status().as_u16(),
        headers,
        body: response.body_mut().read_to_vec().unwrap(),
    }
}

fn answer(mut response: ureq::http::Response<ureq::Body>) -> Answer {
    let status = response.status().as_u16();
    let retry_after = response
        .headers()
        .get("retry-after")
        .and_then(|value| value.to_str().ok())
        .map(str::to_owned);
    let text = response.body_mut().read_to_string().unwrap();
    let body = if text.is_empty() {
        Value::Null
    } else {
        serde_json::from_str(&text).unwrap_or(Value::String(text))
    };
    Answer {
        status,
        body,
        retry_after,
    }
}

/// An event with an envelope that says nothing but who wrote it and when:
/// the server can only store it. The payload stands for a sealed one the
/// server never opens (ADR 0098).
pub fn opaque(machine: MachineId, sequence: u64, hlc: Hlc, payload: &[u8]) -> WireEvent {
    WireEvent {
        machine,
        sequence,
        hlc: hlc.to_packed(),
        task: None,
        scope: None,
        key: "plain".to_owned(),
        starts_task: false,
        invites: None,
        removes: None,
        sealed: Vec::new(),
        blobs: Vec::new(),
        tombstone: false,
        payload: STANDARD.encode(payload),
    }
}

/// A scope that is no subject's: a Project's id, say.
pub fn scope(n: u128) -> Uuid {
    Uuid::from_u128(n)
}
