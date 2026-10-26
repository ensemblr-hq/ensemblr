//! Opening Sessions and talking to them: `StartSession`, `SendMessage`,
//! and starting a recorded Session's Harness again after a restart or an
//! exit (spec 5). A first start is always new; a recorded Session resumes
//! as `ensemblr_core::resume::opening` says, and a resume that fails
//! answers `resume_failed`, never a fresh conversation.

use std::sync::Arc;

use ensemblr_core::control::Lineage;
use ensemblr_core::events::WorkspaceEvent;
use ensemblr_core::followup::SendHow;
use ensemblr_core::message::Message;
use ensemblr_core::resume::{Opening, opening};
use ensemblr_core::session::resolve;
use ensemblr_core::{HarnessSessionId, SessionId, SessionRecord, WorkspaceId};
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

/// `StartSession`: opens a Session on the Harness its model runs on,
/// records it, starts the Harness new, and sends it its first message →
/// `SessionStarted`.
pub(super) async fn start(shared: &Arc<Shared>, new: NewSession) -> Result<Response, Failure> {
    let NewSession {
        workspace,
        model,
        thinking,
        prompt,
        modes,
        linked,
    } = new;
    if let Some(message) = &prompt {
        checked(message)?;
    }
    let harnesses = &shared.sessions.harnesses;
    let config = shared.state.user_config();
    let asked = model.as_deref().or(config.default_model.as_deref());
    harnesses
        .probed(asked.and_then(resolve).map(|(harness, _)| harness))
        .await;
    let choice = harnesses.choose(model.as_deref(), thinking, &config)?;
    let harness = choice.harness;
    let backend = harnesses
        .backend(harness)
        .ok_or(Failure::HarnessUnavailable { harness })?;
    let id = SessionId::from_uuid(uuid::Uuid::now_v7());
    crate::links::opened(shared, id, workspace, &linked)?;
    let launch = Launch {
        model: choice.harness_model,
        thinking: choice.thinking,
        linked: crate::links::for_launch(shared, id),
        control: Some(Caller {
            session: id,
            harness,
            lineage: Lineage::ROOT,
        }),
    };
    let settings = launch::settings(shared, workspace, launch)?;
    let own = HarnessSessionId::from_uuid(id.uuid());
    let picks = backend.picks_id();
    let record = SessionRecord {
        thinking: choice.thinking,
        harness_session: (!picks).then_some(own),
        modes: modes.unwrap_or_default().normalized(),
        ..SessionRecord::opened(harness, choice.model)
    };
    let opened = WorkspaceEvent::SessionOpened {
        session: id,
        harness,
        model: record.model.clone(),
        thinking: record.thinking,
        harness_session: record.harness_session,
        branch_of: None,
        modes: record.modes,
        lineage: record.lineage,
    };
    workspaces::record(shared, workspace, &opened, |_| Ok(()))?;
    let feed = Arc::new(SessionFeed::new(
        id,
        workspace,
        record,
        SessionState::Starting,
        false,
    ));
    shared.live.hub.put_session(Arc::clone(&feed));
    let session = match backend
        .start(&settings, SessionStart::New(own.to_base()))
        .await
    {
        Ok(session) => session,
        Err(error) => {
            tracing::warn!(session = %id, harness = harness.word(), %error, "a Harness didn't start");
            feed.set_state(&shared.live.hub, SessionState::Idle);
            return Err(Failure::HarnessStartFailed { harness });
        }
    };
    if picks {
        named(shared, workspace, id, &session)?;
    }
    let spawn = Spawn {
        id,
        workspace,
        harness,
        worktree: settings.working_directory.clone(),
        position: super::Position::default(),
        resumable: false,
        can_branch: backend.can_branch(),
    };
    let commands = actor::spawn(shared, &spawn, session, Arc::clone(&feed));
    if let Some(message) = prompt {
        deliver(shared, workspace, id, &commands, message, SendHow::Auto).await?;
    }
    Ok(Response::SessionStarted {
        summary: feed.summary(),
    })
}

/// Records the id a Harness that picks its own gave the conversation,
/// before anything is sent (Concierge ADR 0087).
fn named(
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
/// starts it again first, resumed.
pub(super) async fn send(
    shared: &Arc<Shared>,
    session: SessionId,
    message: Message,
    how: SendHow,
) -> Result<Response, Failure> {
    checked(&message)?;
    super::modes::check_send(shared, session)?;
    crate::links::settle(shared, session).await?;
    let commands = running(shared, session).await?;
    let (workspace, _) = super::recorded(shared, session)?;
    let disposition = deliver(shared, workspace, session, &commands, message, how).await?;
    Ok(Response::Sent { disposition })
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
    workspace: WorkspaceId,
    session: SessionId,
    commands: &mpsc::Sender<Command>,
    message: Message,
    how: SendHow,
) -> Result<ensemblr_core::followup::Disposition, Failure> {
    naming::first_message(shared, workspace, session, &message.text);
    super::command(session, commands, |done| Command::Send {
        message,
        how,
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
    let _one = shared.sessions.reopening.lock().await;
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
    let started = match resume(&backend, &settings, way).await {
        Ok(started) => started,
        Err(failure) => {
            feed.set_state(&shared.live.hub, before);
            return Err(failure);
        }
    };
    if way == Opening::Fresh {
        named(shared, workspace, session, &started)?;
    }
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
                    Failure::HarnessStartFailed { harness }
                }),
        },
        Opening::Fresh => backend
            .start(settings, SessionStart::new_session())
            .await
            .map_err(|error| {
                tracing::warn!(harness = harness.word(), %error, "a Harness didn't start");
                Failure::HarnessStartFailed { harness }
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
    Failure::ResumeFailed { harness, reason }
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
