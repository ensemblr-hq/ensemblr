//! The Task's Connectors while its `claude` runs (ADR 0056): asking it
//! which MCP servers it loaded, folding the answer into the catalog (a
//! `codex`'s Codex apps alone, ADR 0096),
//! deciding about the ones new to it, probing the catalog for the Programs
//! it runs on the host, and telling the user below Full access about the
//! ones that didn't start.

use std::fmt;
use std::future::pending;
use std::mem;

use concierge_core::{AccessLevel, Harness};
use ensemblr_harness::{
    McpServer, McpServerState, McpServerStatus, PendingMcpStatus, SessionError,
};

use super::{Actor, Slot, describe};
use crate::connectors::{self, Failed};
use crate::task::Sandboxed;

/// Where the running `claude` stands with the report of its MCP servers.
#[derive(Default)]
pub(super) enum McpStatus {
    /// Not asked yet: it hasn't started its first turn.
    #[default]
    Unasked,
    /// Asked; the servers the turn's start listed wait with it, for a
    /// `claude` that turns the question down.
    Waiting {
        status: PendingMcpStatus,
        init: Vec<McpServer>,
    },
    /// Answered; the next turn's start asks again.
    Answered,
    /// Turned down: this `claude` doesn't answer it, so it isn't asked
    /// again.
    TurnedDown,
}

impl fmt::Debug for McpStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unasked => f.write_str("Unasked"),
            Self::Waiting { init, .. } => f
                .debug_struct("Waiting")
                .field("init", init)
                .finish_non_exhaustive(),
            Self::Answered => f.write_str("Answered"),
            Self::TurnedDown => f.write_str("TurnedDown"),
        }
    }
}

/// The report of the running `claude`'s MCP servers, once it arrives.
/// Cancel safe, so the actor can wait on it beside everything else.
pub(super) async fn next_mcp_status(
    state: &mut McpStatus,
) -> Result<Vec<McpServerStatus>, SessionError> {
    match state {
        McpStatus::Waiting { status, .. } => status.await,
        McpStatus::Unasked | McpStatus::Answered | McpStatus::TurnedDown => pending().await,
    }
}

impl Actor {
    /// A turn of the running `claude` started, listing its MCP servers.
    /// Each start asks it for the full report, which says how each server
    /// is reached, what tools it offers and why one failed, so the catalog
    /// follows servers that finish starting or change later. While a
    /// question is still out, or after this `claude` turned one down, the
    /// start's own list only adds servers that failed since.
    pub(super) async fn on_init(&mut self, servers: Vec<McpServer>) {
        if matches!(
            self.mcp_status,
            McpStatus::Waiting { .. } | McpStatus::TurnedDown
        ) {
            let failed = failed_in_init(&servers);
            self.report_failed(failed).await;
            return;
        }
        let Slot::Running(session) = &mut self.session else {
            return;
        };
        match session.request_mcp_status() {
            Ok(status) => {
                self.mcp_status = McpStatus::Waiting {
                    status,
                    init: servers,
                };
            }
            // It has exited, which arrives as the end of its events.
            Err(error) => {
                tracing::debug!(task = %self.task.id(), error = %describe(&error), "couldn't ask claude for its MCP servers");
                self.mcp_status = McpStatus::TurnedDown;
            }
        }
    }

    /// The running `claude` reported its MCP servers, or turned the
    /// question down. A report goes into the catalog; either way, the user
    /// hears about the servers that didn't start. `answer` is the report or
    /// the refusal; nothing is returned.
    ///
    /// The catalog is built from what Claude Code reports (ADR 0056), and
    /// from the Codex apps Codex reports (ADR 0096): the fold takes nothing
    /// else from a Codex report. Another Harness reads its own
    /// configuration, whose servers aren't Claude Code's. A `claude` that
    /// stopped first is ignored, since its answer is out of date. One that
    /// turns the question down is logged once and not asked again, and its
    /// Connectors stay as the catalog last had them. The probe runs after the
    /// report, so it doesn't start the servers beside it.
    pub(super) async fn mcp_status_answered(
        &mut self,
        answer: Result<Vec<McpServerStatus>, SessionError>,
    ) {
        let init = match mem::replace(&mut self.mcp_status, McpStatus::Answered) {
            McpStatus::Waiting { init, .. } => init,
            McpStatus::Unasked | McpStatus::Answered | McpStatus::TurnedDown => Vec::new(),
        };
        let builds_catalog = matches!(self.task.harness(), Harness::ClaudeCode | Harness::Codex);
        let failed = match answer {
            Ok(servers) => {
                if builds_catalog {
                    connectors::refresh(&self.shared, &servers, &self.connectors.reporter).await;
                }
                self.decide_new(&servers).await;
                failed_in_report(&servers)
            }
            Err(SessionError::Exited) => return,
            Err(error) => {
                tracing::info!(task = %self.task.id(), error = %describe(&error), "claude didn't report its MCP servers; the Connectors it loaded aren't known");
                self.mcp_status = McpStatus::TurnedDown;
                failed_in_init(&init)
            }
        };
        if let Some(directory) = self.connectors.probe.take()
            && self.task.harness() == Harness::ClaudeCode
        {
            connectors::probe_after_launch(
                &self.shared,
                directory,
                self.connectors.reporter.overridden.clone(),
            );
        }
        self.report_failed(failed).await;
    }

    /// Decides about the servers in `servers` that the running `claude`'s
    /// settings didn't: the catalog didn't know them when it started, so
    /// nothing left them out or made them ask, whatever the Task's layers
    /// say. The calls to one that is Off are refused and one that is Ask
    /// first always asks, until the next `claude`, which the catalog now
    /// tells.
    async fn decide_new(&mut self, servers: &[McpServerStatus]) {
        let new = self.connectors.undecided(servers);
        if new.is_empty() {
            return;
        }
        let task = self.task.clone();
        match self
            .shared
            .store
            .read(move |reader| connectors::task_layers(reader, &task))
            .await
        {
            Ok(layers) => self.connectors.decide(new, &layers),
            Err(error) => {
                tracing::warn!(task = %self.task.id(), %error, "couldn't read the Task's Connectors; the servers new to its claude stay as Claude Code loaded them");
            }
        }
    }

    /// Tells the user, below Full access, about the Connectors in `failed`
    /// that the running `claude` hasn't told them about yet, with the hosts
    /// its sandbox's proxy refused so far.
    async fn report_failed(&mut self, failed: Vec<Failed>) {
        let level = self.task.access().level();
        if level == AccessLevel::FullAccess {
            return;
        }
        let failed: Vec<Failed> = failed
            .into_iter()
            .filter(|server| !self.failed_servers.contains(&server.name))
            .collect();
        if failed.is_empty() {
            return;
        }
        self.failed_servers
            .extend(failed.iter().map(|server| server.name.clone()));
        let refused = self
            .sandbox
            .as_ref()
            .map(|sandboxed: &Sandboxed| sandboxed.prepared.refused_hosts())
            .unwrap_or_default();
        let (text, remedy) = connectors::servers_failed(
            &self.shared.sandboxing.settings_file(),
            &failed,
            level,
            &refused,
        );
        self.notice_with(text, Some(remedy)).await;
    }
}

/// The servers a turn's start lists as failed, without a reason: the start
/// gives none.
fn failed_in_init(servers: &[McpServer]) -> Vec<Failed> {
    servers
        .iter()
        .filter(|server| server.status == "failed")
        .map(|server| Failed {
            name: server.name.clone(),
            reason: None,
        })
        .collect()
}

/// The servers a report says failed, with Claude Code's reason.
fn failed_in_report(servers: &[McpServerStatus]) -> Vec<Failed> {
    servers
        .iter()
        .filter(|server| server.state == McpServerState::Failed)
        .map(|server| Failed {
            name: server.name.clone(),
            reason: server.error.clone(),
        })
        .collect()
}
