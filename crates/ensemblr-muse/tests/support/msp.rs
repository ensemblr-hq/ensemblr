//! A bare MSP client over `muse serve`'s stdio, for tests of what the driver
//! rests on. It knows no driver type.
#![allow(dead_code, reason = "each test binary uses its own part")]

use std::collections::VecDeque;
use std::ffi::OsStr;
use std::path::Path;
use std::process::Stdio;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader, Lines};
use tokio::process::{Child, ChildStdin, ChildStdout, Command};
use tokio::time::timeout;

/// A fresh id in the `UUIDv7` shape MSP asks of a `commandId`.
pub(crate) fn command_id() -> String {
    static COUNT: AtomicU64 = AtomicU64::new(0);
    let millis = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();
    let count = COUNT.fetch_add(1, Ordering::Relaxed);
    let process = std::process::id();
    format!(
        "{:08x}-{:04x}-7000-8000-{:04x}{:08x}",
        millis >> 16,
        millis & 0xffff,
        process & 0xffff,
        count
    )
}

/// One `muse serve` and the messages it sent that nothing has read yet.
#[derive(Debug)]
pub(crate) struct Msp {
    _child: Child,
    stdin: ChildStdin,
    stdout: Lines<BufReader<ChildStdout>>,
    unread: VecDeque<Value>,
    next_id: u64,
    patience: Duration,
}

impl Msp {
    /// Starts `program serve --trust-workspace --disable-sandbox` with `flags`
    /// in `cwd`, in a process group of its own as the driver does, and says `initialize` with `experimentalApi`.
    ///
    /// `environment` is applied to this process's own, the wire hooks are
    /// switched on, and `patience` bounds every wait. Returns the client and
    /// kills the process when it drops.
    ///
    /// # Panics
    ///
    /// When the process can't start or answers with an error.
    pub(crate) async fn start(
        program: &Path,
        flags: &[&OsStr],
        cwd: &Path,
        environment: &[(std::ffi::OsString, Option<std::ffi::OsString>)],
        patience: Duration,
    ) -> Self {
        let mut command = Command::new(program);
        command
            .args(["serve", "--trust-workspace", "--disable-sandbox"])
            .args(flags)
            .current_dir(cwd)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .process_group(0)
            .kill_on_drop(true);
        for (name, value) in environment {
            match value {
                Some(value) => command.env(name, value),
                None => command.env_remove(name),
            };
        }
        command.env("MUSE_EXPERIMENTAL_MSP_CLIENT_HOOKS", "on");
        let mut child = command.spawn().expect("muse serve");
        let stdin = child.stdin.take().expect("muse's stdin");
        let stdout = BufReader::new(child.stdout.take().expect("muse's stdout")).lines();
        let mut msp = Self {
            _child: child,
            stdin,
            stdout,
            unread: VecDeque::new(),
            next_id: 0,
            patience,
        };
        msp.call(
            "initialize",
            json!({
                "clientInfo": {"name": "probe", "version": "0"},
                "capabilities": {"requestedCapabilities": ["sessionMcp", "userShell"], "experimentalApi": true},
            }),
        )
        .await;
        msp.send(&json!({"jsonrpc": "2.0", "method": "initialized", "params": {}}))
            .await;
        msp
    }

    /// Writes `message` as one line.
    async fn send(&mut self, message: &Value) {
        let line = format!("{message}\n");
        self.stdin
            .write_all(line.as_bytes())
            .await
            .expect("muse's stdin");
    }

    /// The next line `muse` writes. Cancel safe.
    async fn read(&mut self) -> Value {
        let line = self
            .stdout
            .next_line()
            .await
            .expect("muse's stdout")
            .expect("muse serve ended");
        serde_json::from_str(&line).expect("a line of JSON")
    }

    /// Sends the request `method` with `params` and returns its `result`,
    /// keeping what else arrives for [`Msp::next_message`].
    ///
    /// # Panics
    ///
    /// When `muse` answers with an error or not at all.
    pub(crate) async fn call(&mut self, method: &str, params: Value) -> Value {
        self.next_id += 1;
        let id = self.next_id;
        self.send(&json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}))
            .await;
        let patience = self.patience;
        timeout(patience, async {
            loop {
                let message = self.read().await;
                if message.get("method").is_none() && message["id"] == id {
                    assert!(message.get("error").is_none(), "{method}: {message}");
                    return message["result"].clone();
                }
                self.unread.push_back(message);
            }
        })
        .await
        .unwrap_or_else(|_| panic!("muse didn't answer {method}"))
    }

    /// The next notification or server request. Cancel safe.
    pub(crate) async fn next_message(&mut self) -> Value {
        match self.unread.pop_front() {
            Some(message) => message,
            None => self.read().await,
        }
    }

    /// Answers the server request `request` with `answer`, a `result` or an
    /// `error` member.
    pub(crate) async fn answer(&mut self, request: &Value, answer: &Value) {
        let mut reply = answer.clone();
        reply["jsonrpc"] = json!("2.0");
        reply["id"] = request["id"].clone();
        self.send(&reply).await;
    }
}
