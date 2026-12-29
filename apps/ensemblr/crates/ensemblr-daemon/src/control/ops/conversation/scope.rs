//! What the conversation ops share: the ids and records their arguments
//! name, what a caller spawns from, and what a Session's failure tells the
//! model. Who may call which on whom is `ensemblr_control::policy`'s.

use std::sync::Arc;

use ensemblr_base::ThinkingLevel;
use ensemblr_control::{Code, Envelope, Origin, args};
use ensemblr_core::control::{Lineage, SpawnKind};
use ensemblr_core::modes::SessionModes;
use ensemblr_core::{HarnessId, SessionId, SessionRecord, WorkspaceId, WorktreeId};
use ensemblr_protocol::{AgentFailure, Failure, Request};

use crate::sessions;
use crate::shared::Shared;

/// `name` as `origin` holds the tool, in backticks.
pub(super) fn tool(origin: &Origin, name: &str) -> String {
    format!("`{}`", origin.spelling.tool(name))
}

/// `answer` with `key` set to `field`; nothing for an answer that isn't an
/// object.
pub(super) fn put(answer: &mut serde_json::Value, key: &str, field: serde_json::Value) {
    if let Some(fields) = answer.as_object_mut() {
        fields.insert(key.to_owned(), field);
    }
}

/// The `not-found` envelope.
pub(super) fn not_found(error: impl Into<String>) -> Envelope {
    Envelope::new(Code::NotFound, error)
}

/// The `denied-scope` envelope.
pub(super) fn denied(error: impl Into<String>) -> Envelope {
    Envelope::new(Code::DeniedScope, error)
}

pub(super) use ensemblr_control::args::invalid;

/// The caller's own Session; `not-found` for a terminal or the Concierge,
/// which have none.
pub(super) fn own(origin: &Origin) -> Result<SessionId, Envelope> {
    origin.session().ok_or_else(|| {
        not_found(
            "You aren't a conversation of Ensemblr's (a terminal has none), so there is no \
             conversation of yours to act on. Name one by its `agentSessionId` instead.",
        )
    })
}

/// The Session `text` names.
pub(super) fn session_id(text: &str) -> Result<SessionId, Envelope> {
    args::id(text).ok_or_else(|| {
        invalid(format!(
            "`{text}` isn't a conversation id. Take one from `agentSessionId` or `chatTabId`."
        ))
    })
}

/// `session`'s Workspace and record, or `not-found`.
pub(super) fn recorded(
    shared: &Shared,
    origin: &Origin,
    session: SessionId,
) -> Result<(WorkspaceId, SessionRecord), Envelope> {
    sessions::recorded(shared, session).map_err(|_| {
        not_found(format!(
            "There is no conversation `{session}`. {} lists the ones there are.",
            tool(origin, "list_tabs")
        ))
    })
}

/// The Workspace a call works in: the caller's own, or, for the Concierge,
/// the one `named`. The dispatcher refused a Workspace agent naming another.
pub(super) fn home(origin: &Origin, named: Option<&str>) -> Result<WorkspaceId, Envelope> {
    if let Some(own) = origin.workspace {
        return Ok(own);
    }
    let text = named.ok_or_else(|| invalid("Name the Workspace with `workspaceId`."))?;
    args::id(text).ok_or_else(|| {
        invalid(format!(
            "`{text}` isn't a Workspace id. {} lists them.",
            tool(origin, "list_workspaces")
        ))
    })
}

/// What the caller spawns from: its own Session's record, when it is one.
#[derive(Debug, Clone)]
pub(super) struct Caller {
    pub(super) session: Option<SessionId>,
    pub(super) workspace: Option<WorkspaceId>,
    pub(super) harness: Option<HarnessId>,
    pub(super) lineage: Lineage,
    pub(super) model: Option<String>,
    pub(super) thinking: Option<ThinkingLevel>,
    pub(super) modes: SessionModes,
    /// The Child worktree it works in; `None` is the root worktree.
    pub(super) worktree: Option<WorktreeId>,
}

impl Caller {
    /// `origin`, with its Session's record when it has one.
    pub(super) fn of(shared: &Shared, origin: &Origin) -> Result<Self, Envelope> {
        let Some(session) = origin.session() else {
            return Ok(Self {
                session: None,
                workspace: origin.workspace,
                harness: None,
                lineage: origin.lineage,
                model: None,
                thinking: None,
                modes: SessionModes::default(),
                worktree: None,
            });
        };
        let (workspace, record) = recorded(shared, origin, session)?;
        Ok(Self {
            session: Some(session),
            workspace: Some(workspace),
            harness: Some(record.harness),
            lineage: record.lineage,
            model: record.model,
            thinking: record.thinking,
            modes: record.modes,
            worktree: record.worktree,
        })
    }

    /// The lineage of what it spawns as `kind` in `workspace`: below it,
    /// as `Lineage::spawned` proves; a terminal's, the Concierge's or an
    /// automation run's spawn is a root of its own (they sit on no tree),
    /// and an automation run's records which run started it.
    pub(super) fn spawns(&self, workspace: WorkspaceId, kind: SpawnKind) -> Lineage {
        match self.session {
            Some(session) => Lineage::spawned(
                session,
                Some(&self.lineage),
                self.workspace == Some(workspace),
                kind,
            ),
            None => self.lineage.automation.map_or(
                Lineage {
                    spawn: Some(SpawnKind::Peer),
                    ..Lineage::ROOT
                },
                Lineage::started_by,
            ),
        }
    }
}

/// Opens `target`'s closed tab again, last among its Workspace's, so its
/// parent's message resumes it. A tab closed mid-turn still runs that
/// turn and stops after it, so it opens only once it has stopped.
pub(super) async fn reopen(
    shared: &Arc<Shared>,
    origin: &Origin,
    target: SessionId,
) -> Result<(), Envelope> {
    if shared.sessions.commands(target).is_some() {
        return Err(Envelope::new(
            Code::Conflict,
            format!(
                "`{target}`'s tab was closed while it worked, and it stops once its turn ends. \
                 Wait for it with {} naming it in `targets`, then send again to open its tab.",
                tool(origin, "wait_for_agents")
            ),
        ));
    }
    sessions::handle(shared, Request::ReopenSession { session: target })
        .await
        .map_err(|failure| failed(origin, &failure))?;
    Ok(())
}

/// What `failure` tells the model, with what to do instead.
pub(super) fn failed(origin: &Origin, failure: &Failure) -> Envelope {
    if let Some(envelope) = super::super::worktree::failure_envelope(origin, failure) {
        return envelope;
    }
    match failure {
        Failure::UnknownSession { session } | Failure::SessionClosed { session } => {
            not_found(format!(
                "The conversation `{session}` is gone or its tab is closed. Only the agent that \
                 started a sub-agent can open its tab again; otherwise start a fresh one with {}.",
                tool(origin, "start_conversation")
            ))
        }
        Failure::UnknownModel { model } => invalid(format!(
            "No Harness here runs `{model}`. {} lists the models you may use.",
            tool(origin, "list_models")
        )),
        Failure::HarnessUnavailable { harness } | Failure::HarnessStartFailed { harness, .. } => {
            not_found(format!(
                "{} isn't available on this machine now. Pick a model of another Harness from {}.",
                harness.word(),
                tool(origin, "list_models")
            ))
        }
        Failure::ModelOnOtherHarness { model, harness } => invalid(format!(
            "`{model}` runs on {}, not on this conversation's Harness, and a conversation keeps its \
             Harness. Pick one of its own models, or start a new conversation.",
            harness.word()
        )),
        Failure::Agent(AgentFailure::PlanReviewPending { .. }) => Envelope::new(
            Code::Conflict,
            "That conversation's plan waits for the user's review, so it takes no message until \
             they decide. Wait for their decision.",
        ),
        Failure::CommandUnavailable { command } if command == sessions::USERS_EXPLORE => {
            denied(format!(
                "Only the user can start `/{command}` in a running conversation, because it may \
                 close issues. Ask them to type it there."
            ))
        }
        Failure::TurnRunning => Envelope::new(
            Code::Conflict,
            "That conversation is busy with a turn and takes no message until it ends. Wait for \
             it, then send again.",
        ),
        Failure::NoLiveWorkspace | Failure::UnknownWorkspace { .. } => not_found(
            "That Workspace has no live worktree (it's archived or gone), so nothing can run there.",
        ),
        failure => {
            tracing::warn!(?failure, "a conversation op failed");
            Envelope::new(
                Code::Internal,
                "Ensemblr couldn't do that. Retry once; if it fails again, say so in your report.",
            )
        }
    }
}

/// The tab's title an agent asked for, trimmed; `None` for none.
///
/// `asked` is the caller's `title` argument, if it passed one.
pub(super) fn title(asked: Option<&str>) -> Option<String> {
    asked
        .map(str::trim)
        .filter(|title| !title.is_empty())
        .map(str::to_owned)
}
