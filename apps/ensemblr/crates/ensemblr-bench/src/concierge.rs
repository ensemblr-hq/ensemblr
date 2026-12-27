//! Phase 13's Concierge load (`--concierge`; ADR 0124). During the load
//! window the bench plays Concierge's daemon: on the Bridge token from the
//! root's `control.json` it holds `takeConciergeMessages` open and
//! acknowledges each message as soon as it has it, while 50 fake agents
//! (Sessions on the `control-concierge` script) each call
//! `ensemblr_message_concierge` once a minute. It reports, without a
//! budget (ADR 0108 sets none for the Bridge):
//!
//! - each delivery, from the agent's call to its answer as the daemon
//!   recorded both, p50 and p99;
//! - `tools/list` for a Concierge Task token, round trip on loopback, p99;
//! - how often a poll with nothing to hand over answered before its wait
//!   ran out, which nothing should make it do (the mailbox never wakes an
//!   idle poll).

use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use ensemblr_bridge::ControlFile;
use ensemblr_bridge::ops::{
    self, Ack, ListConciergeProjects, MintConciergeToken, Minted, PROJECTS_MAX, Projects,
    TakeConciergeMessages, Taken,
};
use ensemblr_client::Client;
use ensemblr_core::paths::Places;
use ensemblr_core::timeline::EntryKind;
use ensemblr_core::{SessionId, WorkspaceId};
use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::task::JoinHandle;

use crate::control;
use crate::stats::{float, percentile};
use crate::{BenchError, ConciergeInfo, Scenario};

/// The script the agents play
/// (`apps/ensemblr/bench/scripts/control-concierge.jsonl`), named to sort
/// after `control`, the fake's default.
const SCRIPT: &str = "fake/control-concierge";

/// The tool whose calls are timed.
const TOOL: &str = "mcp__ensemblr__ensemblr_message_concierge";

/// How long the poller's polls wait.
const WAIT_MS: u32 = 25_000;

/// An empty answer this much before its wait ran out was woken.
const EARLY: Duration = Duration::from_secs(1);

/// How many `tools/list` calls are timed.
const LISTS: usize = 200;

/// The daemon's largest accepted timeline page.
const TIMELINE_PAGE: u32 = 500;

/// Runs the Concierge load beside the load window of `scenario`, with an
/// agent for each of its Sessions, round-robin over `workspaces`, opened and
/// read through `client`. The bench plays Concierge's daemon with the control
/// file under `root`. Once the window is over the agents are interrupted, and
/// one that already stopped is fine. Returns what it measured: the delivery
/// times, the `tools/list` time and the early polls.
///
/// # Errors
///
/// No control file, a mint or an agent that doesn't start, a poll that
/// fails, a timeline the daemon doesn't give.
pub(crate) async fn alongside(
    client: &Client,
    workspaces: &[WorkspaceId],
    scenario: &Scenario,
    root: &Path,
) -> Result<ConciergeInfo, BenchError> {
    let started = Instant::now();
    let file = control_file(root)?;
    let early = Arc::new(AtomicU64::new(0));
    let poller = tokio::spawn(poll(file.clone(), Arc::clone(&early)));
    let tools_list_p99_ms = tools_list(&file).await?;
    let agents = control::open(client, workspaces, scenario, SCRIPT).await?;
    tokio::time::sleep(scenario.load.saturating_sub(started.elapsed())).await;
    for agent in &agents {
        let _stopped = client.interrupt_session(*agent).await;
    }
    stop(poller).await?;
    let mut deliveries = Vec::new();
    for agent in &agents {
        deliveries.extend(delivered(client, *agent).await?);
    }
    deliveries.sort_unstable();
    Ok(ConciergeInfo {
        delivery_p50_ms: percentile(&deliveries, 500).map(float),
        delivery_p99_ms: percentile(&deliveries, 990).map(float),
        deliveries: u64::try_from(deliveries.len()).unwrap_or(u64::MAX),
        tools_list_p99_ms,
        idle_poll_wakeups: early.load(Ordering::Relaxed),
    })
}

/// Aborts `poller` and waits for it to be gone.
///
/// # Errors
///
/// The error its failed poll returned, even one that came as it was being
/// aborted, or that it panicked.
async fn stop(poller: JoinHandle<BenchError>) -> Result<(), BenchError> {
    poller.abort();
    match poller.await {
        Ok(error) => Err(error),
        Err(error) if error.is_cancelled() => Ok(()),
        Err(error) => Err(BenchError::Run(format!("the Concierge poller: {error}"))),
    }
}

/// The root's control file, as Concierge would read it.
fn control_file(root: &Path) -> Result<ControlFile, BenchError> {
    let path = Places::under(root).control_file();
    let bytes = std::fs::read(&path)
        .map_err(|error| BenchError::Setup(format!("reading {}: {error}", path.display())))?;
    ControlFile::parse(&bytes)
        .map_err(|error| BenchError::Setup(format!("the control file: {error}")))
}

/// Polls `file`'s server until aborted, acknowledging each message with the
/// next poll, and counts in `early` the empty answers that came early. It
/// returns only when a poll fails, with why.
async fn poll(file: ControlFile, early: Arc<AtomicU64>) -> BenchError {
    let mut acks = Vec::new();
    loop {
        let args = TakeConciergeMessages {
            wait_ms: Some(WAIT_MS),
            acks: std::mem::take(&mut acks),
        };
        let asked = Instant::now();
        let body = ops::invoke_body(ops::TAKE, &args).to_string();
        let answer = match post(&file, &file.token, "/invoke", &body).await {
            Ok(answer) => answer,
            Err(error) => return error,
        };
        let taken = match ops::answer::<Taken>(&answer) {
            Ok(taken) => taken,
            Err(error) => {
                return BenchError::Run(format!("taking Concierge's messages: {error}"));
            }
        };
        if taken.messages.is_empty()
            && asked.elapsed() + EARLY < Duration::from_millis(u64::from(WAIT_MS))
        {
            early.fetch_add(1, Ordering::Relaxed);
        }
        acks = taken
            .messages
            .into_iter()
            .map(|message| Ack {
                id: message.id,
                delivered: true,
                reason: None,
            })
            .collect();
    }
}

/// Mints a Concierge Task token linking every Project and times [`LISTS`]
/// `tools/list` calls with it: their p99, ms.
async fn tools_list(file: &ControlFile) -> Result<Option<f64>, BenchError> {
    let body = ops::invoke_body(ops::LIST_PROJECTS, &ListConciergeProjects {}).to_string();
    let answer = post(file, &file.token, "/invoke", &body).await?;
    let projects: Vec<String> = ops::answer::<Projects>(&answer)
        .map_err(|error| BenchError::Setup(format!("listing Ensemblr's Projects: {error}")))?
        .projects
        .into_iter()
        .take(PROJECTS_MAX)
        .map(|project| project.project_id)
        .collect();
    let mint = MintConciergeToken::new("bench", "Bench", projects);
    let body = ops::invoke_body(ops::MINT, &mint).to_string();
    let answer = post(file, &file.token, "/invoke", &body).await?;
    let token = ops::answer::<Minted>(&answer)
        .map_err(|error| BenchError::Setup(format!("minting a Concierge Task token: {error}")))?
        .token;
    let list = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list"}).to_string();
    let mut took = Vec::with_capacity(LISTS);
    for _ in 0..LISTS {
        let asked = Instant::now();
        let answer = post(file, &token, "/mcp", &list).await?;
        took.push(asked.elapsed());
        let tools: Value = serde_json::from_slice(&answer).unwrap_or_default();
        if !tools.pointer("/result/tools").is_some_and(Value::is_array) {
            return Err(BenchError::Run("tools/list gave no tools".to_owned()));
        }
    }
    took.sort_unstable();
    Ok(percentile(&took, 990).map(|took| took.as_secs_f64() * 1e3))
}

/// Each `message_concierge` call `agent` made that was answered, refusals
/// left out, from the call to its answer as the daemon recorded both, ms.
async fn delivered(client: &Client, agent: SessionId) -> Result<Vec<u64>, BenchError> {
    let page = client
        .read_timeline(agent, None, TIMELINE_PAGE)
        .await
        .map_err(|error| BenchError::Run(format!("reading an agent's timeline: {error}")))?;
    let mut calls = Vec::new();
    let mut took = Vec::new();
    for entry in page.entries {
        match entry.kind {
            EntryKind::ToolCall { call, tool, .. } if tool == TOOL => calls.push((call, entry.at)),
            EntryKind::ToolResult {
                call,
                is_error: false,
                ..
            } => {
                if let Some((_, at)) = calls.iter().find(|(id, _)| *id == call) {
                    took.push(u64::try_from(entry.at - at).unwrap_or(0));
                }
            }
            _ => {}
        }
    }
    Ok(took)
}

/// The answer's body to a `POST` of `body` to `path` with `token`. One request a
/// connection, as Concierge's daemon sends them.
async fn post(
    file: &ControlFile,
    token: &str,
    path: &str,
    body: &str,
) -> Result<Vec<u8>, BenchError> {
    let failed = |error: std::io::Error| BenchError::Run(format!("the control server: {error}"));
    let address = file
        .url
        .strip_prefix("http://")
        .ok_or_else(|| BenchError::Setup("the control file's URL".to_owned()))?;
    let request = format!(
        "POST {path} HTTP/1.1\r\nHost: {address}\r\nAuthorization: Bearer {token}\r\n\
         Content-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    let mut stream = TcpStream::connect(address).await.map_err(failed)?;
    stream.write_all(request.as_bytes()).await.map_err(failed)?;
    let mut read = Vec::new();
    stream.read_to_end(&mut read).await.map_err(failed)?;
    let split = read
        .windows(4)
        .position(|window| window == b"\r\n\r\n")
        .ok_or_else(|| BenchError::Run("an answer with no body".to_owned()))?;
    Ok(read.split_off(split + 4))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn a_poll_the_server_never_answers_says_why() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        drop(listener);
        let mut file = ControlFile::new(0, "t", "0", "/");
        file.url = url;

        let error = poll(file, Arc::new(AtomicU64::new(0))).await;

        assert!(error.to_string().contains("control server"), "{error}");
    }

    #[tokio::test]
    async fn stopping_a_poller_keeps_the_failure_of_a_finished_one() {
        let finished = tokio::spawn(async { BenchError::Run("a poll failed".to_owned()) });
        while !finished.is_finished() {
            tokio::task::yield_now().await;
        }
        let failed = stop(finished).await.unwrap_err();
        assert!(failed.to_string().contains("a poll failed"), "{failed}");

        stop(tokio::spawn(std::future::pending())).await.unwrap();
    }
}
