//! The Workspace ops (Builder B): tabs and focus (broadcast on the control
//! subscription), the board, pull requests, the diff and its comments,
//! Linear behind its port and a double until phase 14, the Concierge's
//! own ops (phase 13 serves the origin), the gate's and the issue's
//! `/invoke` ops.
//!
//! Each handler runs after the dispatcher's decision, scope, spend and
//! confirmation, resolves the Workspace it acts on through
//! `dispatch::scope::target`, calls the service another phase owns, and
//! answers the op's result as Ensemblr 0.2's reference shapes it (ADR
//! 0107), fitted to `fit::MAX_AGENT_PAYLOAD_CHARS`.

mod board;
mod focus;
mod memory;
mod review;
mod settings;
pub(crate) mod trackers;

pub(crate) use board::{no_project, project_of};
pub(crate) use settings::validate_update_app_settings;

use std::collections::HashMap;
use std::future::Future;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use ensemblr_control::args::workspace::Args;
use ensemblr_control::envelope::Code;
use ensemblr_control::{Envelope, Origin, Reply};
use ensemblr_core::WorkspaceId;
use ensemblr_protocol::Failure;
use serde_json::Value;

use crate::shared::Shared;

/// What the Workspace ops keep between calls.
#[derive(Debug, Default)]
pub(crate) struct State {
    /// The Linear port: its rules, its cache, its backend.
    pub(crate) linear: trackers::Port,
    /// Kaneo caller memory, isolated from Linear list and metadata reads.
    pub(crate) kaneo: trackers::Port,
    /// When each Workspace's Checks panel was last pulled forward after a
    /// comment op: one pull per batch.
    checks_pulled: Mutex<HashMap<WorkspaceId, Instant>>,
}

/// Runs a Workspace op: each area routes its own.
pub(crate) fn run<'a>(
    shared: &'a Arc<Shared>,
    origin: &'a Origin,
    args: Args,
) -> impl Future<Output = Reply> + Send + 'a {
    Box::pin(async move {
        if let Some(reply) = focus::route(shared, origin, &args).await {
            return reply;
        }
        if let Some(reply) = super::worktree::route(shared, origin, &args).await {
            return reply;
        }
        if let Some(reply) = board::route(shared, origin, &args).await {
            return reply;
        }
        if let Some(reply) = review::route(shared, origin, &args).await {
            return reply;
        }
        if let Some(reply) = memory::route(shared, origin, &args) {
            return reply;
        }
        if let Some(answer) = trackers::route(shared, origin, &args).await {
            return Ok(answer);
        }
        settings::route(shared, origin, &args).await
    })
}

/// `answer`, an object, with `key` set to `value`.
fn with(mut answer: Value, key: &str, value: impl Into<Value>) -> Value {
    if let Some(object) = answer.as_object_mut() {
        object.insert(key.to_owned(), value.into());
    }
    answer
}

/// The envelope for a service's `failure` while doing `what`: the codes
/// the agent can act on, `internal` for the rest (logged).
fn failed(what: &str, failure: &Failure) -> Envelope {
    match failure {
        Failure::UnknownWorkspace { .. } | Failure::UnknownProject { .. } => Envelope::new(
            Code::NotFound,
            format!("{what}: Ensemblr doesn't know that workspace or project. List them first."),
        ),
        Failure::WorkspaceBusy { .. } => Envelope::new(
            Code::Conflict,
            format!("{what}: the workspace is busy with another change. Try again in a moment."),
        ),
        failure => {
            tracing::warn!(%failure, "{what}");
            Envelope::new(
                Code::Internal,
                format!("{what} failed in Ensemblr. Retry once; if it fails again, tell the user."),
            )
        }
    }
}

#[cfg(test)]
pub(crate) mod tests;
