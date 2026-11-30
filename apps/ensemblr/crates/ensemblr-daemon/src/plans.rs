//! A planning Session's plan (phase 11, Builder B; Ensemblr 0.2 ADR 0044
//! §6–7): submission, the file, and the user's review.
//!
//! - [`submit`]: refused for a descendant or a Session that isn't planning;
//!   lengths checked (`ensemblr_core::plan::{TITLE_MAX, PLAN_MAX}`); the
//!   file written under `.context/plans/` on the first submission and
//!   rewritten atomically on each revision, so a failed write keeps the
//!   last; then `ModeEvent::PlanSubmitted`, a timeline `Plan` entry built
//!   from the argument, and the Session `AwaitingPlanReview`. Once per
//!   tool call. The control tool `exit_plan_mode` submits directly. The gate
//!   can also submit a native call that still arrives.
//! - [`answer`]: Approve (Plan Mode off, then a turn whose preamble names
//!   the plan, with the user's draft as its text), Refine (the composer
//!   unlocks), Hand off (a new Session in the Workspace with the plan
//!   attached, the review held until it opens).
//! - [`read`]: the plan and its Markdown.

mod file;

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use ensemblr_core::attachment::{Attachment, AttachmentKind};
use ensemblr_core::events::WorkspaceEvent;
use ensemblr_core::message::Message;
use ensemblr_core::modes::{ModeChange, ModeEvent, SessionModes, apply_mode_change};
use ensemblr_core::plan::{PLAN_MAX, PlanDecision, PlanRecord, PlanState, title_of};
use ensemblr_core::timeline::EntryKind;
use ensemblr_core::{SessionId, SessionRecord, WorkspaceId};
use ensemblr_protocol::{AgentFailure, AgentResponse, Failure, NewSession, PlanAnswer, Response};

use crate::sessions::modes;
use crate::shared::Shared;
use crate::state::lock;
use crate::workspaces;

/// What a hand-off's new Session is told, beside the plan's file.
const IMPLEMENT: &str = "Implement the attached plan";

/// The submissions under way, by tool call, so a repeated call saves once.
#[derive(Debug, Default)]
pub(crate) struct Plans {
    inner: Mutex<Inner>,
}

#[derive(Debug, Default)]
struct Inner {
    /// Each submission's plan, by its Session and the tool call that made
    /// it.
    submitted: HashMap<(SessionId, String), PlanRecord>,
    /// The plan each Session's next turn implements, by its path: once.
    approved: HashMap<SessionId, String>,
    /// The Sessions whose plan is being handed off.
    handing_off: HashSet<SessionId>,
}

impl Plans {
    /// The plan `session`'s next turn implements, once: the turn Approve
    /// starts says so in its preamble.
    pub(crate) fn take_approved(&self, session: SessionId) -> Option<String> {
        lock(&self.inner).approved.remove(&session)
    }
}

/// `AnswerPlan` → `Agent(PlanAnswered)`.
pub(crate) async fn answer(
    shared: &Arc<Shared>,
    session: SessionId,
    answer: PlanAnswer,
) -> Result<Response, Failure> {
    let (workspace, record) = waiting(shared, session)?;
    let opened = match answer {
        PlanAnswer::Approve { message } => {
            approve(shared, workspace, session, &record).await?;
            if let Err(failure) = modes::send(shared, session, message.unwrap_or_default()).await {
                tracing::warn!(%session, ?failure, "an approved plan's turn didn't start");
                return Err(failure);
            }
            None
        }
        PlanAnswer::Refine => {
            decide(
                shared,
                workspace,
                session,
                record.modes,
                PlanDecision::Refining,
            )
            .await?;
            modes::drain(shared, session).await;
            None
        }
        PlanAnswer::HandOff { model } => {
            let opened = hand_off(shared, workspace, session, &record, model).await?;
            modes::drain(shared, session).await;
            Some(opened)
        }
    };
    Ok(Response::Agent(AgentResponse::PlanAnswered { opened }))
}

/// `session`'s Workspace and record, while its plan waits and isn't being
/// handed off.
fn waiting(shared: &Shared, session: SessionId) -> Result<(WorkspaceId, SessionRecord), Failure> {
    let (workspace, record) = recorded(shared, session)?;
    let pending = record
        .plan
        .as_ref()
        .is_some_and(|plan| plan.state == PlanState::Pending);
    if !pending
        || lock(&shared.agent.plans.inner)
            .handing_off
            .contains(&session)
    {
        return Err(Failure::Agent(AgentFailure::NoPendingPlan { session }));
    }
    Ok((workspace, record))
}

/// Approve: Plan Mode goes off, and the next turn implements the plan.
async fn approve(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
    session: SessionId,
    record: &SessionRecord,
) -> Result<(), Failure> {
    let modes = apply_mode_change(record.modes, ModeChange::Plan(false));
    if modes != record.modes {
        let event = WorkspaceEvent::Mode(ModeEvent::ModesChanged { session, modes });
        workspaces::record(shared, workspace, &event, |_| Ok(()))?;
    }
    if let Some(plan) = &record.plan {
        lock(&shared.agent.plans.inner)
            .approved
            .insert(session, plan.path.clone());
    }
    decide(shared, workspace, session, modes, PlanDecision::Approved).await
}

/// Records `decision` on `session`'s plan, with its modes now `modes`, and
/// notes it in the timeline.
async fn decide(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
    session: SessionId,
    modes: SessionModes,
    decision: PlanDecision,
) -> Result<(), Failure> {
    let event = WorkspaceEvent::Mode(ModeEvent::PlanDecided { session, decision });
    workspaces::record(shared, workspace, &event, |_| Ok(()))?;
    // Its submissions are decided: a repeated call can't come any more.
    lock(&shared.agent.plans.inner)
        .submitted
        .retain(|(submitter, _), _| *submitter != session);
    modes::changed(shared, session, modes, true);
    modes::note(shared, session, vec![EntryKind::PlanDecided { decision }]).await;
    Ok(())
}

/// Hand off: a new Session in the same Workspace, on `model` or this one's,
/// with both modes off, is sent the plan's file to implement. The review
/// holds until it opens; one that doesn't open leaves the plan waiting.
async fn hand_off(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
    session: SessionId,
    record: &SessionRecord,
    model: Option<String>,
) -> Result<ensemblr_protocol::SessionSummary, Failure> {
    let Some(plan) = &record.plan else {
        return Err(Failure::Agent(AgentFailure::NoPendingPlan { session }));
    };
    lock(&shared.agent.plans.inner).handing_off.insert(session);
    let opened = open_implementer(shared, workspace, record, plan, model).await;
    lock(&shared.agent.plans.inner).handing_off.remove(&session);
    let summary = opened?;
    let decision = PlanDecision::HandedOff { to: summary.id };
    decide(shared, workspace, session, record.modes, decision).await?;
    Ok(summary)
}

/// Opens the Session that implements `plan`.
async fn open_implementer(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
    record: &SessionRecord,
    plan: &PlanRecord,
    model: Option<String>,
) -> Result<ensemblr_protocol::SessionSummary, Failure> {
    let worktree = workspaces::live_worktree(shared, workspace)?;
    let bytes = std::fs::metadata(worktree.join(&plan.path)).map_or(0, |file| file.len());
    let path = PathBuf::from(&plan.path);
    let name = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    let message = Message {
        tray: vec![Attachment {
            kind: AttachmentKind::File,
            name,
            path,
            bytes,
            preview: None,
        }],
        ..Message::text(IMPLEMENT)
    };
    let new = NewSession {
        prompt_id: None,
        id: None,
        workspace,
        model: model.or_else(|| record.model.clone()),
        thinking: None,
        prompt: Some(message),
        modes: Some(SessionModes::OFF),
        linked: Vec::new(),
        worktree: None,
    };
    match modes::open(shared, new).await? {
        Response::SessionStarted { summary } => Ok(summary),
        _ => Err(Failure::Internal),
    }
}

/// `ReadPlan` → `Agent(Plan)`.
pub(crate) fn read(shared: &Arc<Shared>, session: SessionId) -> Result<Response, Failure> {
    let (workspace, record) = recorded(shared, session)?;
    let plan = record
        .plan
        .ok_or(Failure::Agent(AgentFailure::NoPendingPlan { session }))?;
    let worktree = workspaces::live_worktree(shared, workspace)?;
    let markdown = file::read(&worktree, &plan.path).map_err(|error| {
        tracing::warn!(%session, %error, path = %plan.path, "couldn't read a plan's file");
        Failure::Internal
    })?;
    Ok(Response::Agent(AgentResponse::Plan { plan, markdown }))
}

/// Saves `plan`, submitted by `session`'s tool call `call`, and puts it in
/// front of the user. The plan as recorded.
///
/// # Errors
///
/// `agent` `not_planning`, `plan_too_long`, `plan_write_failed`.
#[expect(
    clippy::unused_async,
    reason = "the frozen seam phase 12's exit_plan_mode awaits; the file write is synchronous"
)]
pub(crate) async fn submit(
    shared: &Arc<Shared>,
    session: SessionId,
    call: &str,
    title: Option<&str>,
    plan: &str,
) -> Result<PlanRecord, Failure> {
    let key = (session, call.to_owned());
    if let Some(record) = lock(&shared.agent.plans.inner).submitted.get(&key) {
        return Ok(record.clone());
    }
    let (workspace, record) = recorded(shared, session)?;
    if !record.modes.plan {
        return Err(Failure::Agent(AgentFailure::NotPlanning { session }));
    }
    if plan.chars().count() > PLAN_MAX {
        let limit = u32::try_from(PLAN_MAX).unwrap_or(u32::MAX);
        return Err(Failure::Agent(AgentFailure::PlanTooLong { limit }));
    }
    let title = title_of(title, plan);
    let worktree = workspaces::live_worktree(shared, workspace)?;
    let saved = file::Saved {
        title: &title,
        session,
        workspace,
        previous: record.plan.as_ref(),
        markdown: plan,
    };
    let (path, revision) = file::write(&worktree, &saved).map_err(|error| {
        tracing::warn!(%session, %error, "couldn't save a plan");
        Failure::Agent(AgentFailure::PlanWriteFailed)
    })?;
    let event = WorkspaceEvent::Mode(ModeEvent::PlanSubmitted {
        session,
        path: path.clone(),
        title: title.clone(),
        revision,
    });
    workspaces::record(shared, workspace, &event, |_| Ok(()))?;
    let submitted = PlanRecord {
        path,
        title,
        revision,
        state: PlanState::Pending,
    };
    shared
        .agent
        .modes
        .change(session, |facts| facts.plan_pending = true);
    if let Some(feed) = shared.live.hub.session(session) {
        feed.update_detail(|detail| detail.plan = Some(submitted.clone()));
    }
    lock(&shared.agent.plans.inner)
        .submitted
        .insert(key, submitted.clone());
    Ok(submitted)
}

/// Runs once the daemon's state is open: a Session whose plan waited when
/// the daemon stopped still shows it waits.
pub(crate) fn started(shared: &Shared) {
    let waiting: Vec<SessionId> = shared
        .state
        .records()
        .workspaces
        .values()
        .flat_map(|entry| entry.workspace.sessions.iter())
        .filter(|(_, record)| {
            record
                .plan
                .as_ref()
                .is_some_and(|plan| plan.state == PlanState::Pending)
        })
        .map(|(id, _)| *id)
        .collect();
    let hub = &shared.live.hub;
    for session in waiting {
        if let Some(feed) = hub.session(session) {
            feed.set_state(hub, ensemblr_protocol::SessionState::AwaitingPlanReview);
        }
    }
}

/// `session`'s Workspace and record.
fn recorded(shared: &Shared, session: SessionId) -> Result<(WorkspaceId, SessionRecord), Failure> {
    shared
        .state
        .records()
        .workspaces
        .values()
        .find_map(|entry| {
            let record = entry.workspace.sessions.get(&session)?;
            Some((entry.workspace.id, record.clone()))
        })
        .ok_or(Failure::UnknownSession { session })
}
