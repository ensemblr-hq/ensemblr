//! Opening Sessions and talking to them: `StartSession`, `SendMessage`,
//! and starting a recorded Session's Harness again after a restart or an
//! exit (spec 5). A first start is always new; a recorded Session resumes
//! as `ensemblr_core::resume::opening` says, and a resume that fails
//! answers `resume_failed`, never a fresh conversation.

use std::path::PathBuf;
use std::sync::Arc;

use ensemblr_base::ThinkingLevel;
use ensemblr_core::config::spec::SettingId;
use ensemblr_core::control::{Delegation, Lineage};
use ensemblr_core::events::WorkspaceEvent;
use ensemblr_core::followup::SendHow;
use ensemblr_core::message::{Message, PromptId};
use ensemblr_core::modes::SessionModes;
use ensemblr_core::resume::{Opening, opening};
use ensemblr_core::session::resolve;
use ensemblr_core::{
    HarnessId, HarnessSessionId, SessionId, SessionRecord, WorkspaceId, WorktreeId,
};
use ensemblr_harness::{Session, SessionStart, SpawnSettings, StartError};
use ensemblr_protocol::{Failure, NewSession, Response, ResumeProblem, SessionState};
use tokio::sync::mpsc;

use super::actor::{self, Command, Spawn};
use super::harness::{HarnessBackend, HarnessSession};
use super::launch::{self, Launch};
use super::naming;
use crate::control::launch::Caller;
use crate::hub::sessions::SessionFeed;
use crate::shared::Shared;
use crate::workspaces;

/// What a Session opens with: the user's `StartSession`, or a spawn of
/// the control layer's (phase 12), which names its lineage, its name and
/// whether its Harness starts now.
#[derive(Debug, Clone)]
pub(crate) struct Opened {
    /// The id its opener named, which no Session may have; `None` takes a
    /// new one.
    pub(crate) id: Option<SessionId>,
    /// Its Workspace, which must be live.
    pub(crate) workspace: WorkspaceId,
    /// The model id; `None` takes config.json's default.
    pub(crate) model: Option<String>,
    /// The thinking level; `None` takes config.json's, else the model's.
    pub(crate) thinking: Option<ThinkingLevel>,
    /// Its modes from the start.
    pub(crate) modes: SessionModes,
    /// Its linked directories from the start.
    pub(crate) linked: Vec<PathBuf>,
    /// The Child worktree it runs in for its whole life; `None` is the
    /// root worktree (ADR 0205).
    pub(crate) worktree: Option<WorktreeId>,
    /// Where it sits in its delegation tree; [`open`] pins its delegation.
    pub(crate) lineage: Lineage,
    /// Its tab's name, if it has one before its first message.
    pub(crate) name: Option<String>,
    /// Its first message.
    pub(crate) prompt: Option<Message>,
    /// The id the client picked for its first message (r12).
    pub(crate) prompt_id: Option<PromptId>,
    /// Its Harness starts now; else it starts with its first message, as
    /// a recorded Session's does (`spawn_chat_tab`'s empty tab).
    pub(crate) start: bool,
}

/// `StartSession`: opens a Session the user asked for, a root, →
/// `SessionStarted`.
pub(super) async fn start(shared: &Arc<Shared>, new: NewSession) -> Result<Response, Failure> {
    let NewSession {
        id,
        workspace,
        model,
        thinking,
        prompt,
        prompt_id,
        modes,
        linked,
        worktree,
    } = new;
    let opened = Opened {
        id,
        workspace,
        model,
        thinking,
        modes: modes.unwrap_or_default().normalized(),
        linked,
        worktree,
        lineage: Lineage::ROOT,
        name: None,
        prompt,
        prompt_id,
        start: true,
    };
    let feed = open(shared, opened).await?;
    Ok(Response::SessionStarted {
        summary: feed.summary(),
    })
}

/// Opens a Session on the Harness its model runs on and records it, with
/// its lineage's delegation pinned (ADR 0111). A Workspace held for a
/// Move refuses the open (ADR 0194). Holds the Session's start lock from
/// the duplicate check until its actor is running, or until the feed is
/// published if its Harness is deferred. Returns the feed.
///
/// # Errors
///
/// What choosing the model, launching or recording fails with.
pub(crate) async fn open(
    shared: &Arc<Shared>,
    opened: Opened,
) -> Result<Arc<SessionFeed>, Failure> {
    if let Some(message) = &opened.prompt {
        checked(message)?;
    }
    shared.state.refuse_if_held(opened.workspace)?;
    if let Some(child) = opened.worktree {
        workspaces::live_child(shared, opened.workspace, child)?;
    }
    let harnesses = &shared.sessions.harnesses;
    let config = shared.state.user_config();
    let asked = opened.model.as_deref().or(config.default_model.as_deref());
    harnesses
        .probed(asked.and_then(resolve).map(|(harness, _)| harness))
        .await;
    let choice = harnesses.choose(opened.model.as_deref(), opened.thinking, &config)?;
    let harness = choice.harness;
    let backend = harnesses
        .backend(harness)
        .ok_or(Failure::HarnessUnavailable { harness })?;
    let id = opened
        .id
        .unwrap_or_else(|| SessionId::from_uuid(uuid::Uuid::now_v7()));
    let start_lock = shared.sessions.reopening(id).await;
    if taken(shared, id) {
        return Err(Failure::InvalidRequest {
            field: "id".to_owned(),
        });
    }
    crate::links::opened(shared, id, opened.workspace, &opened.linked)?;
    let lineage = pinned(shared, harness, opened.lineage);
    let settings = if opened.start {
        let launch = Launch {
            model: choice.harness_model.clone(),
            thinking: choice.thinking,
            linked: crate::links::for_launch(shared, id),
            control: Some(Caller {
                session: id,
                harness,
                lineage,
            }),
            worktree: opened.worktree,
        };
        Some(launch::settings(shared, opened.workspace, launch)?)
    } else {
        None
    };
    let feed = {
        let _order = shared.sessions.tab_order(opened.workspace).await;
        record_opened(shared, &opened, id, choice, lineage, backend.picks_id())?
    };
    let Some(settings) = settings else {
        return Ok(feed);
    };
    let first = First {
        workspace: opened.workspace,
        id,
        backend,
        settings,
        prompt: opened.prompt,
        prompt_id: opened.prompt_id,
    };
    begin(shared, first, &feed, start_lock).await?;
    Ok(feed)
}

/// Whether a Session has `id` already, live or recorded.
pub(super) fn taken(shared: &Shared, id: SessionId) -> bool {
    shared.live.hub.session(id).is_some()
        || shared
            .state
            .records()
            .workspaces
            .values()
            .any(|entry| entry.workspace.sessions.contains_key(&id))
}

/// Records a Session [`open`] opens, and its name if it has one, and puts
/// its feed in the hub: `Starting` when its Harness starts now, else idle.
fn record_opened(
    shared: &Shared,
    opened: &Opened,
    id: SessionId,
    choice: super::harnesses::Choice,
    lineage: Lineage,
    picks: bool,
) -> Result<Arc<SessionFeed>, Failure> {
    let own = HarnessSessionId::from_uuid(id.uuid());
    let record = SessionRecord {
        thinking: choice.thinking,
        harness_session: (!picks).then_some(own),
        modes: opened.modes.normalized(),
        lineage,
        worktree: opened.worktree,
        name: opened.name.clone(),
        ..SessionRecord::opened(choice.harness, choice.model)
    };
    let rank = super::tabs::record_opened(shared, opened.workspace, id, &record, |_| Ok(()))?;
    if let Some(name) = &opened.name {
        let named = WorkspaceEvent::SessionRenamed {
            session: id,
            name: name.clone(),
        };
        workspaces::record(shared, opened.workspace, &named, |_| Ok(()))?;
    }
    let state = if opened.start {
        SessionState::Starting
    } else {
        SessionState::Idle
    };
    let record = SessionRecord { rank, ..record };
    let feed = Arc::new(SessionFeed::new(id, opened.workspace, record, state, false));
    shared.live.hub.put_session(Arc::clone(&feed));
    Ok(feed)
}

/// A new Session's Harness, and what it is sent first.
struct First {
    workspace: WorkspaceId,
    id: SessionId,
    backend: HarnessBackend,
    settings: SpawnSettings,
    prompt: Option<Message>,
    prompt_id: Option<PromptId>,
}

/// Starts `first`'s Harness new, its actor, and sends its first message.
/// `start_lock` is let go once the actor runs.
async fn begin(
    shared: &Arc<Shared>,
    first: First,
    feed: &Arc<SessionFeed>,
    start_lock: tokio::sync::OwnedMutexGuard<()>,
) -> Result<(), Failure> {
    let First {
        workspace,
        id,
        backend,
        settings,
        prompt,
        prompt_id,
    } = first;
    let harness = backend.harness();
    let own = HarnessSessionId::from_uuid(id.uuid());
    let mut session = match backend
        .start(&settings, SessionStart::New(own.to_base()))
        .await
    {
        Ok(session) => session,
        Err(error) => {
            tracing::warn!(session = %id, harness = harness.word(), %error, "a Harness didn't start");
            feed.set_state(&shared.live.hub, SessionState::Idle);
            return Err(Failure::HarnessStartFailed {
                harness,
                cause: ensemblr_core::failure::StartCause::Unknown,
                detail: None,
            });
        }
    };
    if backend.picks_id() {
        named(shared, workspace, id, &session)?;
    }
    crate::control::launch::ready(&mut session, harness).await;
    let spawn = Spawn {
        id,
        workspace,
        harness,
        worktree: settings.working_directory.clone(),
        position: super::Position::default(),
        resumable: false,
        can_branch: backend.can_branch(),
    };
    let commands = actor::spawn(shared, &spawn, session, Arc::clone(feed));
    drop(start_lock);
    if let Some(message) = prompt {
        let how = (SendHow::Auto, prompt_id);
        deliver(shared, (workspace, id), &commands, message, how).await?;
    }
    Ok(())
}

/// `lineage` with its delegation pinned for a Session on `harness` (ADR
/// 0111, Q8): a root on Claude Code delegates as
/// `app.providers.claudeSubagentMode` says when it opens, a root on Codex
/// or Pi through Ensemblr, and every descendant through Ensemblr.
fn pinned(shared: &Shared, harness: HarnessId, lineage: Lineage) -> Lineage {
    let native = lineage.depth == 0
        && harness == HarnessId::ClaudeCode
        && crate::user_config::resolved(shared)
            .into_iter()
            .find(|setting| setting.id == SettingId::ClaudeSubagentMode)
            .is_some_and(|setting| setting.value.as_str() == Some("native"));
    let delegation = if native {
        Delegation::Native
    } else {
        Delegation::Ensemblr
    };
    Lineage {
        delegation,
        ..lineage
    }
}

/// Records the id a Harness that picks its own gave the conversation,
/// before anything is sent (Concierge ADR 0087).
pub(super) fn named(
    shared: &Shared,
    workspace: WorkspaceId,
    session: SessionId,
    started: &HarnessSession,
) -> Result<(), Failure> {
    let event = WorkspaceEvent::SessionHarnessStarted {
        session,
        harness_session: HarnessSessionId::of(started.session_id()),
    };
    workspaces::record(shared, workspace, &event, |_| Ok(()))
}

/// `SendMessage` → `Sent`. A recorded Session whose Harness doesn't run
/// starts it again first, resumed. The control layer's follow-ups come
/// here too, as `SendHow::Queue`.
pub(crate) async fn send(
    shared: &Arc<Shared>,
    session: SessionId,
    message: Message,
    how: (SendHow, Option<PromptId>),
) -> Result<Response, Failure> {
    checked(&message)?;
    let (workspace, record) = super::recorded(shared, session)?;
    // A Workspace held for a Move starts no turn (ADR 0194), whoever asks:
    // the control layer's follow-ups come through here too.
    shared.state.refuse_if_held(workspace)?;
    if !actor::activity::bypasses_send_check(record.harness, &message) {
        super::modes::check_send(shared, session)?;
    }
    crate::links::settle(shared, session).await?;
    let commands = running(shared, session).await?;
    let disposition = deliver(shared, (workspace, session), &commands, message, how).await?;
    Ok(Response::Sent { disposition })
}

/// Checks that an agent-authored prompt cannot trigger a user-only goal action.
pub(crate) fn check_agent_message(message: &Message) -> Result<(), Failure> {
    if actor::activity::goal_args(message).is_some() {
        return Err(Failure::Unsupported);
    }
    Ok(())
}

/// Delivers an agent-authored prompt through the normal send checks.
pub(crate) async fn send_agent(
    shared: &Arc<Shared>,
    session: SessionId,
    message: Message,
    how: SendHow,
) -> Result<Response, Failure> {
    check_agent_message(&message)?;
    send(shared, session, message, (how, None)).await
}

/// Refuses a message whose tokens don't fit its text, before anything
/// starts: the prompt is composed by cutting the text at them.
pub(super) fn checked(message: &Message) -> Result<(), Failure> {
    message.check().map_err(|_| Failure::InvalidRequest {
        field: "message".to_owned(),
    })
}

/// Names the Session, and the Workspace, from the user's message if they
/// still need a name, then gives the actor the message. The name comes
/// first, so the answer doesn't wait on the store once the turn runs.
async fn deliver(
    shared: &Arc<Shared>,
    (workspace, session): (WorkspaceId, SessionId),
    commands: &mpsc::Sender<Command>,
    message: Message,
    (how, prompt_id): (SendHow, Option<PromptId>),
) -> Result<ensemblr_core::followup::Disposition, Failure> {
    naming::first_message(shared, workspace, session, &message.own_words());
    super::command(session, commands, |done| Command::Send {
        message,
        how,
        prompt_id,
        done,
    })
    .await
}

/// Where `session`'s commands go, starting its Harness again if it doesn't
/// run. One start at a time, so two messages never start two Harnesses.
pub(super) async fn running(
    shared: &Arc<Shared>,
    session: SessionId,
) -> Result<mpsc::Sender<Command>, Failure> {
    if let Some(commands) = shared.sessions.commands(session) {
        return Ok(commands);
    }
    let _one = shared.sessions.reopening(session).await;
    if let Some(commands) = shared.sessions.commands(session) {
        return Ok(commands);
    }
    reopen(shared, session).await
}

/// Starts a recorded Session's Harness again, as [`opening`] says.
async fn reopen(
    shared: &Arc<Shared>,
    session: SessionId,
) -> Result<mpsc::Sender<Command>, Failure> {
    let (workspace, record) = super::recorded(shared, session)?;
    if record.closed {
        return Err(Failure::SessionClosed { session });
    }
    let harness = record.harness;
    shared.sessions.harnesses.probed(Some(harness)).await;
    let backend = shared
        .sessions
        .harnesses
        .backend(harness)
        .ok_or(Failure::HarnessUnavailable { harness })?;
    let launch = Launch {
        model: harness_model(&record),
        thinking: record.thinking,
        linked: crate::links::for_launch(shared, session),
        control: Some(Caller {
            session,
            harness,
            lineage: record.lineage,
        }),
        worktree: record.worktree,
    };
    let settings = launch::settings(shared, workspace, launch)?;
    let feed = shared
        .live
        .hub
        .session(session)
        .ok_or(Failure::UnknownSession { session })?;
    let before = feed.summary().state;
    feed.set_state(&shared.live.hub, SessionState::Starting);
    let own = HarnessSessionId::from_uuid(session.uuid());
    let way = opening(&record, own, backend.picks_id());
    let mut started = match resume(&backend, &settings, way).await {
        Ok(started) => started,
        Err(failure) => {
            feed.set_state(&shared.live.hub, before);
            return Err(failure);
        }
    };
    if way == Opening::Fresh {
        named(shared, workspace, session, &started)?;
    }
    crate::control::launch::ready(&mut started, harness).await;
    feed.set_state(&shared.live.hub, SessionState::Idle);
    let spawn = Spawn {
        id: session,
        workspace,
        harness,
        worktree: settings.working_directory.clone(),
        position: shared.sessions.position(session),
        resumable: record.resumable,
        can_branch: backend.can_branch(),
    };
    Ok(actor::spawn(shared, &spawn, started, feed))
}

/// Starts `backend` the way `way` says. A resume that fails is
/// `resume_failed`: `not_found` when the Harness has no such conversation,
/// `refused` otherwise. It never falls back to a new conversation.
async fn resume(
    backend: &HarnessBackend,
    settings: &SpawnSettings,
    way: Opening,
) -> Result<HarnessSession, Failure> {
    let harness = backend.harness();
    match way {
        Opening::Resume(id) => backend
            .start(settings, SessionStart::Resume(id.to_base()))
            .await
            .map_err(|error| resume_failed(backend, &error)),
        Opening::NewElseResume(id) => match backend.start(settings, SessionStart::New(id.to_base())).await {
            Ok(started) => Ok(started),
            Err(new) => backend
                .start(settings, SessionStart::Resume(id.to_base()))
                .await
                .map_err(|resumed| {
                    tracing::warn!(harness = harness.word(), %new, %resumed, "a Harness started neither new nor resumed");
                    Failure::HarnessStartFailed { harness, cause: ensemblr_core::failure::StartCause::Unknown, detail: None, }
                }),
        },
        Opening::Fresh => backend
            .start(settings, SessionStart::new_session())
            .await
            .map_err(|error| {
                tracing::warn!(harness = harness.word(), %error, "a Harness didn't start");
                Failure::HarnessStartFailed { harness, cause: ensemblr_core::failure::StartCause::Unknown, detail: None, }
            }),
    }
}

fn resume_failed(backend: &HarnessBackend, error: &StartError) -> Failure {
    let harness = backend.harness();
    let reason = if backend.not_found(error) {
        ResumeProblem::NotFound
    } else {
        ResumeProblem::Refused
    };
    tracing::warn!(harness = harness.word(), %error, ?reason, "a Harness didn't resume");
    Failure::ResumeFailed {
        harness,
        reason,
        detail: None,
    }
}

/// The model `record`'s Harness is told: its id without the Harness's
/// `<word>/` prefix.
pub(super) fn harness_model(record: &SessionRecord) -> Option<String> {
    let model = record.model.as_deref()?;
    let bare = resolve(model)
        .filter(|(harness, _)| *harness == record.harness)
        .map_or(model, |(_, bare)| bare);
    Some(bare.to_owned())
}

#[cfg(test)]
mod tests {
    use ensemblr_core::{HarnessId, SessionRecord};

    use super::harness_model;

    #[test]
    fn a_harness_is_told_its_model_without_its_prefix() {
        let record = |model: &str| SessionRecord::opened(HarnessId::Fake, Some(model.to_owned()));

        assert_eq!(harness_model(&record("fake/e2e")).as_deref(), Some("e2e"));
        assert_eq!(harness_model(&record("opus")).as_deref(), Some("opus"));
        assert_eq!(
            harness_model(&record("pi/mistral/large")).as_deref(),
            Some("pi/mistral/large"),
            "another Harness's prefix stays"
        );
        assert_eq!(
            harness_model(&SessionRecord::opened(HarnessId::Fake, None)),
            None
        );
    }
}
