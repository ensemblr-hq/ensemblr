//! Who a conversation op may act on (the conversation's half of phase
//! 12's §3.6), and what a Session's failure tells the model. A write acts
//! only in the caller's own Workspace; a manager reaches only its own
//! immediate leaves; nobody waits on an ancestor, on themselves or across
//! branches of their tree (it would deadlock).

use std::sync::Arc;

use ensemblr_base::ThinkingLevel;
use ensemblr_control::{Code, Envelope, Origin};
use ensemblr_core::control::{Lineage, MAX_DEPTH, SpawnKind};
use ensemblr_core::modes::SessionModes;
use ensemblr_core::{HarnessId, SessionId, SessionRecord, WorkspaceId, WorktreeId};
use ensemblr_policy::Role;
use ensemblr_protocol::{AgentFailure, Failure, Request};

use crate::sessions;
use crate::shared::Shared;
use crate::state::Records;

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

/// The `invalid-args` envelope.
pub(super) fn invalid(error: impl Into<String>) -> Envelope {
    Envelope::new(Code::InvalidArgs, error)
}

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
    text.trim().parse().map_err(|_| {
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

/// The Workspace a call works in: the caller's own, or, for the
/// Concierge, the one it names. A Workspace agent naming another is
/// refused.
pub(super) fn home(origin: &Origin, named: Option<&str>) -> Result<WorkspaceId, Envelope> {
    let named = named
        .map(|text| {
            text.trim().parse::<WorkspaceId>().map_err(|_| {
                invalid(format!(
                    "`{text}` isn't a Workspace id. {} lists them.",
                    tool(origin, "list_workspaces")
                ))
            })
        })
        .transpose()?;
    match (origin.workspace, named) {
        (Some(own), None) => Ok(own),
        (Some(own), Some(named)) if named == own => Ok(own),
        (Some(_), Some(_)) => Err(denied(
            "That Workspace isn't yours: you act only in your own. Leave out `workspaceId`.",
        )),
        (None, Some(named)) => Ok(named),
        (None, None) => Err(invalid("Name the Workspace with `workspaceId`.")),
    }
}

/// A write on `workspace`'s Session: refused unless it is the caller's
/// own Workspace (the Concierge may act in any).
pub(super) fn writes_in(origin: &Origin, workspace: WorkspaceId) -> Result<(), Envelope> {
    match origin.workspace {
        Some(own) if own != workspace => Err(denied(
            "That conversation is in another Workspace: you change only your own Workspace's.",
        )),
        _ => Ok(()),
    }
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
            None => Lineage {
                spawn: Some(SpawnKind::Peer),
                automation: self.lineage.automation,
                ..Lineage::ROOT
            },
        }
    }
}

/// The Sessions above `session`, its parent first.
pub(super) fn ancestors(records: &Records, session: SessionId) -> Vec<SessionId> {
    let parent_of = |id: SessionId| {
        records
            .workspaces
            .values()
            .find_map(|entry| entry.workspace.sessions.get(&id))
            .and_then(|record| record.lineage.parent)
    };
    let mut found = Vec::new();
    let mut at = session;
    // A tree is at most MAX_DEPTH deep, and a peer's chain a few more; the
    // cap keeps a corrupt cycle from looping.
    for _ in 0..usize::from(MAX_DEPTH) * 4 {
        let Some(parent) = parent_of(at) else { break };
        if found.contains(&parent) || parent == session {
            break;
        }
        found.push(parent);
        at = parent;
    }
    found
}

/// Whether `target` is a sub-agent `parent` opened itself, one level down.
pub(super) fn own_child(record: &SessionRecord, parent: SessionId) -> bool {
    record.lineage.parent == Some(parent) && record.lineage.spawn == Some(SpawnKind::Child)
}

/// A manager may steer, wait on or close only its own immediate leaves.
pub(super) fn manager_reaches(
    origin: &Origin,
    record: &SessionRecord,
    target: SessionId,
) -> Result<(), Envelope> {
    match (origin.role(), origin.session()) {
        (Role::Manager, Some(caller)) if !own_child(record, caller) => Err(denied(format!(
            "`{target}` isn't one of your own sub-agents: you reach only the leaves you started."
        ))),
        _ => Ok(()),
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
pub(super) fn title(asked: Option<&str>) -> Option<String> {
    asked
        .map(str::trim)
        .filter(|title| !title.is_empty())
        .map(str::to_owned)
}

/// A Session id as the model reads it.
pub(super) fn id(session: SessionId) -> String {
    session.to_string()
}
