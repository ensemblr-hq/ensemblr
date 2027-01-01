//! Opening Sessions and talking to them: `StartSession`, `SendMessage`,
//! and starting a recorded Session's Harness again after a restart or an
//! exit (spec 5). A first start is always new; a recorded Session resumes
//! as `ensemblr_core::resume::opening` says, and a resume that fails
//! answers `resume_failed`, never a fresh conversation.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

use ensemblr_base::ThinkingLevel;
use ensemblr_core::config::spec::SettingId;
use ensemblr_core::control::{Delegation, Lineage};
use ensemblr_core::events::WorkspaceEvent;
use ensemblr_core::failure::{DetailSource, FailureDetail, StartCause};
use ensemblr_core::followup::{Disposition, SendHow};
use ensemblr_core::message::{Message, PromptId};
use ensemblr_core::modes::SessionModes;
use ensemblr_core::resume::{Opening, opening};
use ensemblr_core::session::resolve;
use ensemblr_core::{
    HarnessId, HarnessSessionId, SessionId, SessionRecord, WorkspaceId, WorktreeId,
};
use ensemblr_harness::{Session, SessionStart, SpawnSettings, StartError};
use ensemblr_protocol::{
    Failure, NewSession, ProblemKind, Response, ResumeProblem, SessionProblem, SessionState,
};
use rusqlite::Transaction;
use tokio::sync::{OwnedMutexGuard, mpsc, oneshot};

use super::actor::{self, Command, Spawn, continue_at::Armed};
use super::harness::HarnessBackend;
use super::launch::{self, Launch};
use super::naming;
use crate::control::bridge::{Claim, StartedBy};
use crate::control::launch::Caller;
use crate::hub::sessions::SessionFeed;
use crate::shared::Shared;
use crate::store::StoreError;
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
    /// The model id; `None` takes config.json's default, unless `harness`
    /// names one.
    pub(crate) model: Option<String>,
    /// With no `model`, the Harness to open on, on its own default model,
    /// whatever config.json's default is: Hand off's "same model".
    pub(crate) harness: Option<HarnessId>,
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
    /// Its tab's name, if it has one before its first message: an agent's
    /// choice, never the user's, so `set_name` may replace it.
    pub(crate) name: Option<String>,
    /// Its first message.
    pub(crate) prompt: Option<Message>,
    /// The id the client picked for its first message (r12).
    pub(crate) prompt_id: Option<PromptId>,
    /// Its Harness starts now; else it starts with its first message, as
    /// a recorded Session's does (`spawn_chat_tab`'s empty tab).
    pub(crate) start: bool,
    /// The Concierge Task that starts it, recorded as its tree's reply
    /// target before its tab is visible to anyone.
    pub(crate) started_by: Option<StartedBy>,
    /// The brief that goes before `prompt` for `started_by`.
    pub(crate) brief: Option<String>,
}

/// `StartSession`: opens a Session the user asked for, a root, →
/// `SessionStarted`.
pub(super) async fn start(shared: &Arc<Shared>, new: NewSession) -> Result<Response, Failure> {
    start_on(shared, new, None, Lineage::ROOT).await
}

/// [`start`], on `harness`'s own default model when `new` names no model,
/// and with `lineage`: a root's, which the app's Review Changes marks as a
/// review.
pub(crate) async fn start_on(
    shared: &Arc<Shared>,
    new: NewSession,
    harness: Option<HarnessId>,
    lineage: Lineage,
) -> Result<Response, Failure> {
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
        harness,
        thinking,
        modes: modes.unwrap_or_default().normalized(),
        linked,
        worktree,
        lineage,
        name: None,
        prompt,
        prompt_id,
        start: true,
        started_by: None,
        brief: None,
    };
    let feed = open(shared, opened).await?;
    Ok(Response::SessionStarted {
        summary: feed.summary(),
    })
}

/// The Harness and model `opened` opens on, once the probe has found
/// whether that Harness runs: its model's, else its Harness's own default,
/// else config.json's default.
///
/// # Errors
///
/// What choosing fails with.
async fn chosen(shared: &Shared, opened: &Opened) -> Result<super::harnesses::Choice, Failure> {
    let harnesses = &shared.sessions.harnesses;
    let config = shared.state.user_config();
    if let (None, Some(harness)) = (opened.model.as_deref(), opened.harness) {
        harnesses.probed(Some(harness)).await;
        let thinking = opened.thinking.or(config.default_thinking);
        return harnesses.own_default(harness, thinking);
    }
    let asked = opened.model.as_deref().or(config.default_model.as_deref());
    harnesses
        .probed(asked.and_then(resolve).map(|(harness, _)| harness))
        .await;
    harnesses.choose(opened.model.as_deref(), opened.thinking, &config)
}

/// Opens a Session on the Harness its model runs on and records it, with
/// its lineage's delegation pinned (ADR 0111). A Workspace held for a
/// Move refuses the open (ADR 0194). Holds the Session's start lock from
/// the duplicate check through the first command's enqueue, or until the
/// feed is published if its Harness is deferred. Returns the feed.
///
/// # Errors
///
/// What choosing the model, launching or recording fails with.
pub(crate) async fn open(
    shared: &Arc<Shared>,
    opened: Opened,
) -> Result<Arc<SessionFeed>, Failure> {
    open_if(shared, opened, |_| Ok(())).await
}

/// [`open`], unless `may` fails in the transaction that records the Session: then
/// none is recorded and no Harness starts. `may` runs with the store locked, so
/// it reads only what it is given. Its result is retained until the record and
/// feed are installed, then dropped before Harness startup.
///
/// # Errors
///
/// What [`open`] fails with, and `internal` when `may` does.
pub(crate) async fn open_if<G: Send>(
    shared: &Arc<Shared>,
    opened: Opened,
    may: impl FnOnce(&Transaction<'_>) -> Result<G, StoreError> + Send,
) -> Result<Arc<SessionFeed>, Failure> {
    if let Some(message) = &opened.prompt {
        checked(message)?;
    }
    shared.state.refuse_if_held(opened.workspace)?;
    if let Some(child) = opened.worktree {
        workspaces::live_child(shared, opened.workspace, child)?;
    }
    let choice = chosen(shared, &opened).await?;
    let harness = choice.harness;
    let backend = shared
        .sessions
        .harnesses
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
        crate::memory::settled(shared).await;
        Some(launch::settings(shared, opened.workspace, launch)?)
    } else {
        None
    };
    let mut provisional = Provisional {
        shared,
        id,
        by: opened.started_by.clone(),
    };
    let feed = {
        let _order = shared.sessions.tab_order(opened.workspace).await;
        #[cfg(test)]
        workspaces::pause::pause_for_test(shared, workspaces::pause::PauseAt::BeforeSession).await;
        let picks = backend.picks_id();
        let mut admission = None;
        let local = |sql: &Transaction<'_>| {
            admission = Some(may(sql)?);
            Ok(())
        };
        let feed = record_opened(shared, &opened, id, choice, lineage, picks, local)?;
        drop(admission);
        feed
    };
    #[cfg(test)]
    workspaces::pause::pause_for_test(shared, workspaces::pause::PauseAt::BeforeHarness).await;
    let Some(settings) = settings else {
        provisional.by = None;
        return Ok(feed);
    };
    let first = First {
        workspace: opened.workspace,
        id,
        backend,
        settings,
        prompt: opened.prompt,
        prompt_id: opened.prompt_id,
        claim: opened.started_by.clone().map(|by| Claim {
            by,
            brief: opened.brief,
        }),
    };
    let begun = begin(shared, first, &feed, start_lock, &mut provisional).await;
    begun.map(|()| {
        provisional.by = None;
        feed
    })
}

/// The record of the Concierge Task starting a Session, forgotten if the
/// open ends or is dropped before the first prompt is handed to the Session's
/// actor, whose commit decides from then on (ADR 0256).
struct Provisional<'a> {
    shared: &'a Shared,
    id: SessionId,
    /// The starter; `None` once the record is no longer provisional.
    by: Option<StartedBy>,
}

impl Drop for Provisional<'_> {
    /// Forgets the record if it is still the starter's and untold.
    fn drop(&mut self) {
        if let Some(by) = &self.by {
            self.shared
                .control
                .bridge
                .started
                .forget_untold(self.id, by);
        }
    }
}

/// Whether a Session has `id` already, live or recorded.
pub(super) fn taken(shared: &Shared, id: SessionId) -> bool {
    shared.live.hub.session(id).is_some() || shared.state.records().session(id).is_some()
}

/// Records a Session [`open`] opens, and its name if it has one, and puts
/// its feed in the hub: `Starting` when its Harness starts now, else idle.
/// The Concierge Task that starts it is recorded in `Started` first, so no
/// one who finds its tab can steer it before its starter is known.
///
/// `opened` is what was asked for and `id` the Session's; `choice` is the
/// Harness and model it opens on, `lineage` its pinned lineage, `picks`
/// whether its Harness picks its own conversation id, and `may` what its record
/// commits with. Returns the feed.
///
/// # Errors
///
/// What recording the Session or its name fails with.
fn record_opened(
    shared: &Shared,
    opened: &Opened,
    id: SessionId,
    choice: super::harnesses::Choice,
    lineage: Lineage,
    picks: bool,
    may: impl FnOnce(&Transaction<'_>) -> Result<(), StoreError>,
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
    if let Some(by) = &opened.started_by {
        shared.control.bridge.started.record(id, by.clone());
    }
    super::tabs::record_opened(shared, opened.workspace, id, &record, may)?;
    if let Some(name) = &opened.name {
        crate::control::ops::conversation::rename_tab(shared, opened.workspace, id, name)?;
    }
    let state = if opened.start {
        SessionState::Starting
    } else {
        SessionState::Idle
    };
    super::opened(shared, id, state, false)
}

/// A new Session's Harness, and what it is sent first.
struct First {
    workspace: WorkspaceId,
    id: SessionId,
    backend: HarnessBackend,
    settings: SpawnSettings,
    prompt: Option<Message>,
    prompt_id: Option<PromptId>,
    /// What a Concierge Task's first message asks of the actor.
    claim: Option<Claim>,
}

/// Starts `first`'s Harness new, its actor, and sends its first message.
/// Releases `start_lock` after enqueueing the first message, if any, and
/// disarms `provisional` as it hands that message to the actor.
async fn begin(
    shared: &Arc<Shared>,
    first: First,
    feed: &Arc<SessionFeed>,
    start_lock: OwnedMutexGuard<()>,
    provisional: &mut Provisional<'_>,
) -> Result<(), Failure> {
    let First {
        workspace,
        id,
        backend,
        settings,
        prompt,
        prompt_id,
        claim,
    } = first;
    let harness = backend.harness();
    let own = HarnessSessionId::from_uuid(id.uuid());
    let since = Instant::now();
    let mut session = match backend
        .start(&settings, SessionStart::New(own.to_base()))
        .await
    {
        Ok(session) => session,
        Err(error) => {
            let failure = start_failed(shared, workspace, harness, &error);
            show_problem(shared, feed, SessionState::Idle, &failure);
            return Err(failure);
        }
    };
    if backend.picks_id()
        && let Err(failure) = named(shared, workspace, id, session.as_ref())
    {
        feed.set_state(&shared.live.hub, SessionState::Idle);
        return Err(failure);
    }
    crate::control::launch::ready(session.as_mut(), harness).await;
    let spawn = Spawn {
        id,
        workspace,
        harness,
        worktree: settings.working_directory.clone(),
        position: super::Position::default(),
        resumable: false,
        can_branch: backend.can_branch(),
        pi_wired: crate::control::launch::pi_wired(&settings),
        native_memory: settings.native_memory,
        since,
    };
    let commands = actor::spawn(shared, &spawn, session, Arc::clone(feed));
    if let Some(message) = prompt {
        let how = Delivery::Prompt(SendHow::Auto, prompt_id, claim);
        let starter = provisional.by.take();
        deliver(
            shared,
            (workspace, id),
            &commands,
            message,
            how,
            None,
            start_lock,
        )
        .await
        .inspect_err(|_| provisional.by = starter)?;
    }
    Ok(())
}

/// `lineage` with its delegation pinned for a Session on `harness` (ADR
/// 0111, Q8): a root on Claude Code delegates as
/// `app.providers.claudeSubagentMode` says when it opens, a root on Codex,
/// Pi or Muse Code through Ensemblr, and every descendant through Ensemblr.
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
    started: &dyn Session,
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
    send_message(
        shared,
        session,
        message,
        Delivery::Prompt(how.0, how.1, None),
        None,
    )
    .await
}

/// Carries a durable queued row to the actor that will admit or deliver it.
pub(super) async fn send_queued(
    shared: &Arc<Shared>,
    session: SessionId,
    message: Message,
    prompt_id: PromptId,
) -> Result<Response, Failure> {
    send_message(shared, session, message, Delivery::Queued(prompt_id), None).await
}

/// Which actor command uses the message's routing and validation.
#[derive(Clone)]
enum Delivery {
    Prompt(SendHow, Option<PromptId>, Option<Claim>),
    Queued(PromptId),
}

/// Delivers the scheduled `message` only if `armed` still owns its reset
/// when the actor receives the prompt.
pub(super) async fn send_reset(
    shared: &Arc<Shared>,
    session: SessionId,
    message: Message,
    armed: Armed,
) -> Result<Response, Failure> {
    send_message(
        shared,
        session,
        message,
        Delivery::Prompt(SendHow::Auto, None, None),
        Some(armed),
    )
    .await
}

/// Validates and delivers `message` with its follow-up `how`, starting or
/// resuming the Harness as needed. Automatic prompts supply their ticket.
/// Holds the start lock through enqueueing so Restart and automatic sends
/// cannot overtake actor selection. Takes the daemon's state, the Session,
/// the message, how it is delivered and the reset ticket of an automatic one,
/// and answers what became of it.
///
/// # Errors
///
/// A closed, unknown or held Session, a message or mode that refuses it, a
/// Harness that won't start, or a failed delivery.
async fn send_message(
    shared: &Arc<Shared>,
    session: SessionId,
    message: Message,
    how: Delivery,
    armed: Option<Armed>,
) -> Result<Response, Failure> {
    checked(&message)?;
    let one = shared.sessions.reopening(session).await;
    let (workspace, record) = super::recorded(shared, session)?;
    if record.closed {
        return Err(Failure::SessionClosed { session });
    }
    if let Some(armed) = armed {
        actor::continue_at::ticket_owner(shared, session, armed, record.modes.afk)?;
    }
    send_checks(shared, workspace, session, record.harness, &message)?;
    #[cfg(test)]
    workspaces::pause::pause_for_test(shared, workspaces::pause::PauseAt::AfterSendChecks).await;
    crate::links::settle(shared, session).await;
    if let Some(armed) = armed {
        let (_, current) = super::recorded(shared, session)?;
        actor::continue_at::ticket_owner(shared, session, armed, current.modes.afk)?;
    }
    let commands = ensure_running(shared, session).await?;
    let disposition = deliver(
        shared,
        (workspace, session),
        &commands,
        message,
        how,
        armed,
        one,
    )
    .await?;
    Ok(Response::Sent { disposition })
}

/// Applies the Workspace Move and Plan Mode checks to `session`'s `message`.
/// While a turn runs, a plan that waits doesn't refuse it: `exit_plan_mode`
/// saves a plan as its turn goes on, before the review shows, and the actor
/// queues the message behind the review instead.
pub(super) fn send_checks(
    shared: &Shared,
    workspace: WorkspaceId,
    session: SessionId,
    harness: HarnessId,
    message: &Message,
) -> Result<(), Failure> {
    shared.state.refuse_if_held(workspace)?;
    let turn_runs = shared.live.hub.session(session).is_some_and(|feed| {
        matches!(
            feed.summary().state,
            SessionState::Running | SessionState::AwaitingApproval | SessionState::AwaitingAnswer
        )
    });
    if !turn_runs && !actor::activity::bypasses_send_check(harness, message) {
        super::modes::check_send(shared, session)?;
    }
    Ok(())
}

/// Checks that an agent-authored prompt cannot trigger a user-only goal action.
pub(crate) fn check_agent_message(message: &Message) -> Result<(), Failure> {
    if actor::activity::goal_args(message).is_some() {
        return Err(Failure::Unsupported);
    }
    Ok(())
}

/// The command only the user may send to a running Session: it lets that
/// Session close tracker issues.
pub(crate) const USERS_EXPLORE: &str = "factory:maintain explore";

/// Delivers `message` from an agent to `session` in `shared` with `how` and `claim`,
/// returning the send response. Refuses factory explore, which grants tracker closing.
/// A Concierge Task's message to a root it steers carries `claim`, which the root's
/// Session actor commits when the message reaches the Harness, so a caller
/// that goes away after the enqueue changes nothing and one that goes away
/// before it records nothing.
pub(crate) async fn send_agent(
    shared: &Arc<Shared>,
    session: SessionId,
    message: Message,
    how: SendHow,
    claim: Option<Claim>,
) -> Result<Response, Failure> {
    send_agent_prompt(shared, session, message, how, claim, None).await
}

/// Sends an agent `message` with `how`, `claim` and stable `prompt_id` to `session`.
/// Returns its disposition.
///
/// # Errors
/// Returns the validation, start or delivery failure.
pub(crate) async fn send_agent_prompt(
    shared: &Arc<Shared>,
    session: SessionId,
    message: Message,
    how: SendHow,
    claim: Option<Claim>,
    prompt_id: Option<PromptId>,
) -> Result<Response, Failure> {
    check_agent_message(&message)?;
    if message
        .text
        .split_whitespace()
        .take(2)
        .eq(["/factory:maintain", "explore"])
    {
        return Err(Failure::CommandUnavailable {
            command: USERS_EXPLORE.to_owned(),
        });
    }
    send_message(
        shared,
        session,
        message,
        Delivery::Prompt(how, prompt_id, claim),
        None,
    )
    .await
}

/// Refuses a message whose tokens don't fit its text, before anything
/// starts: the prompt is composed by cutting the text at them.
pub(super) fn checked(message: &Message) -> Result<(), Failure> {
    message.check().map_err(|_| Failure::InvalidRequest {
        field: "message".to_owned(),
    })
}

/// Names the Session, and the Workspace, from the user's message if they
/// still need a name, then enqueues the message on `commands` with its
/// follow-up settings and optional `armed` ticket. Releases `start_lock`
/// before waiting for the actor's disposition. If the actor drops its inbox
/// and gives no reply, resolves the route again once under a fresh start lock.
async fn deliver(
    shared: &Arc<Shared>,
    (workspace, session): (WorkspaceId, SessionId),
    commands: &mpsc::Sender<Command>,
    message: Message,
    delivery: Delivery,
    armed: Option<Armed>,
    start_lock: OwnedMutexGuard<()>,
) -> Result<Disposition, Failure> {
    naming::first_message(shared, workspace, session, &message.own_words());
    let gone = Failure::SessionNotRunning { session };
    let send = |message, done| match delivery.clone() {
        Delivery::Prompt(how, prompt_id, claim) => Command::Send {
            message,
            how,
            prompt_id,
            armed,
            claim,
            done,
        },
        Delivery::Queued(prompt_id) => Command::SendQueued { prompt_id, done },
    };
    if let Some(result) =
        deliver_once(commands, |done| send(message.clone(), done), start_lock).await
    {
        return result;
    }
    if !commands.is_closed() {
        return Err(gone);
    }

    let start_lock = shared.sessions.reopening(session).await;
    let (_, record) = super::recorded(shared, session)?;
    if let Some(armed) = armed {
        actor::continue_at::ticket_owner(shared, session, armed, record.modes.afk)?;
    }
    send_checks(shared, workspace, session, record.harness, &message)?;
    let current = ensure_running(shared, session).await?;
    if current.same_channel(commands) {
        return Err(gone);
    }
    deliver_once(&current, |done| send(message, done), start_lock)
        .await
        .unwrap_or(Err(gone))
}

/// Enqueues the command built by `build` on `commands` while holding `start_lock`.
/// Returns the actor's reply, or `None` if the channel or reply was dropped.
async fn deliver_once(
    commands: &mpsc::Sender<Command>,
    build: impl FnOnce(actor::Reply<Disposition>) -> Command,
    start_lock: OwnedMutexGuard<()>,
) -> Option<Result<Disposition, Failure>> {
    let (done, answer) = oneshot::channel();
    commands.send(build(done)).await.ok()?;
    drop(start_lock);
    answer.await.ok()
}

/// Where `session`'s commands go, starting its Harness again if it doesn't
/// run. One start at a time, so two messages never start two Harnesses, and
/// none while a promotion lets the old Harness go.
pub(super) async fn running(
    shared: &Arc<Shared>,
    session: SessionId,
) -> Result<mpsc::Sender<Command>, Failure> {
    let _one = shared.sessions.reopening(session).await;
    ensure_running(shared, session).await
}

/// Gets the actor channel while the caller holds `session`'s start lock,
/// resuming the Harness if it has stopped.
async fn ensure_running(
    shared: &Arc<Shared>,
    session: SessionId,
) -> Result<mpsc::Sender<Command>, Failure> {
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
    crate::memory::settled(shared).await;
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
    let since = Instant::now();
    let mut started = match resume(shared, workspace, &backend, &settings, way).await {
        Ok(started) => started,
        Err(failure) => {
            show_problem(shared, &feed, before, &failure);
            return Err(failure);
        }
    };
    if way == Opening::Fresh
        && let Err(failure) = named(shared, workspace, session, started.as_ref())
    {
        feed.set_state(&shared.live.hub, before);
        return Err(failure);
    }
    crate::control::launch::ready(started.as_mut(), harness).await;
    feed.set_state(&shared.live.hub, super::at_rest_now(shared, session));
    let spawn = Spawn {
        id: session,
        workspace,
        harness,
        worktree: settings.working_directory.clone(),
        position: shared.sessions.position(session),
        resumable: record.resumable,
        can_branch: backend.can_branch(),
        pi_wired: crate::control::launch::pi_wired(&settings),
        native_memory: settings.native_memory,
        since,
    };
    Ok(actor::spawn(shared, &spawn, started, feed))
}

/// Starts `backend` in `workspace` with `settings` the way `way` says, and
/// returns the running session. A resume that fails is `resume_failed`:
/// `not_found` when the Harness has no such conversation, `refused` otherwise.
/// It never falls back to a new conversation. After a new start that failed,
/// the failure is that start's, unless Claude Code refused to resume another
/// account's session: its reason is then the failure.
async fn resume(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
    backend: &HarnessBackend,
    settings: &SpawnSettings,
    way: Opening,
) -> Result<Box<dyn Session>, Failure> {
    let harness = backend.harness();
    match way {
        Opening::Resume(id) => backend
            .start(settings, SessionStart::Resume(id.to_base()))
            .await
            .map_err(|error| resume_failed(shared, workspace, backend, &error)),
        Opening::NewElseResume(id) => match backend.start(settings, SessionStart::New(id.to_base())).await {
            Ok(started) => Ok(started),
            Err(new) => backend
                .start(settings, SessionStart::Resume(id.to_base()))
                .await
                .map_err(|resumed| {
                    if ensemblr_claude::resume_refused(&resumed) {
                        return resume_failed(shared, workspace, backend, &resumed);
                    }
                    tracing::warn!(harness = harness.word(), %resumed, "a Harness couldn't resume after a failed start");
                    start_failed(shared, workspace, harness, &new)
                }),
        },
        Opening::Fresh => backend
            .start(settings, SessionStart::new_session())
            .await
            .map_err(|error| start_failed(shared, workspace, harness, &error)),
    }
}

/// Publishes a failed start or resume on `feed` and restores its prior
/// state when the start attempt had temporarily changed it.
fn show_problem(shared: &Shared, feed: &SessionFeed, state: SessionState, failure: &Failure) {
    let problem = match failure {
        Failure::HarnessStartFailed { cause, detail, .. } => SessionProblem {
            kind: ProblemKind::StartFailed { cause: *cause },
            detail: detail.clone(),
        },
        Failure::ResumeFailed { reason, detail, .. } => SessionProblem {
            kind: ProblemKind::ResumeFailed { reason: *reason },
            detail: detail.clone(),
        },
        _ => return,
    };
    feed.update_summary(&shared.live.hub, |summary| {
        summary.state = state;
        summary.problem = Some(problem);
    });
}

/// Maps a start `error` from `harness`, refreshes readiness where it can
/// have changed, and returns the failure with redacted Workspace detail.
pub(super) fn start_failed(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
    harness: HarnessId,
    error: &StartError,
) -> Failure {
    let cause = start_cause(error);
    tracing::warn!(harness = harness.word(), %error, ?cause, "a Harness didn't start");
    reprobe_start(shared, harness, cause);
    Failure::HarnessStartFailed {
        harness,
        cause,
        detail: start_detail(shared, workspace, error),
    }
}

/// The recovery code for a Harness's start `error`.
fn start_cause(error: &StartError) -> StartCause {
    match error {
        StartError::NotLoggedIn => StartCause::NotSignedIn,
        StartError::WorkingDirectory { .. } | StartError::SessionDirectory { .. } => {
            StartCause::Directory
        }
        StartError::Spawn { .. } => StartCause::Program,
        StartError::Exited { code, .. } => StartCause::Unready { exit: *code },
        StartError::Handshake(_) => StartCause::Unready { exit: None },
        StartError::BranchUnsupported => StartCause::Unknown,
    }
}

/// What `error` said before the process was ready, redacted in `workspace`.
fn start_detail(
    shared: &Shared,
    workspace: WorkspaceId,
    error: &StartError,
) -> Option<FailureDetail> {
    let text = match error {
        StartError::Exited { stderr, .. } => {
            return actor::errors::failure_detail(
                shared,
                workspace,
                DetailSource::Stderr,
                stderr,
                None,
            );
        }
        StartError::Handshake(ensemblr_harness::SessionError::Refused(text)) => text.clone(),
        StartError::Handshake(source) => source.to_string(),
        StartError::WorkingDirectory { source, .. }
        | StartError::SessionDirectory { source, .. }
        | StartError::Spawn { source, .. } => format!("{error}: {source}"),
        StartError::NotLoggedIn | StartError::BranchUnsupported => return None,
    };
    actor::errors::failure_detail(shared, workspace, DetailSource::Harness, &text, None)
}

/// Rechecks a Harness after a start failure caused by its sign-in or program.
fn reprobe_start(shared: &Arc<Shared>, harness: HarnessId, cause: StartCause) {
    if matches!(cause, StartCause::NotSignedIn | StartCause::Program) {
        super::harnesses::reprobe(shared, harness);
    }
}

/// Maps a resume `error` from `backend` without attempting a new conversation.
fn resume_failed(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
    backend: &HarnessBackend,
    error: &StartError,
) -> Failure {
    let harness = backend.harness();
    let reason = if backend.not_found(error) {
        ResumeProblem::NotFound
    } else {
        ResumeProblem::Refused
    };
    tracing::warn!(harness = harness.word(), %error, ?reason, "a Harness didn't resume");
    reprobe_start(shared, harness, start_cause(error));
    Failure::ResumeFailed {
        harness,
        reason,
        detail: start_detail(shared, workspace, error),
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
mod tests;
