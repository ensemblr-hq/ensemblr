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
//! - [`answer`]: Approve (the Harness running first, then Plan Mode off and
//!   a turn whose preamble names the plan, with the user's draft as its
//!   text), Refine (the composer unlocks), Hand off (a new Session in the
//!   Workspace with the plan attached, the review held until it opens).
//!   Only between turns, while the review shows.
//! - [`read`]: the plan and its Markdown.
//!
//! A submission, a mode change's dismissal and an answer each read the
//! plan's state and record what changes it under [`Plans::serial`], so none
//! acts on a state another has just changed.

pub(crate) mod approval;
mod file;

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard};

use ensemblr_core::attachment::{Attachment, AttachmentKind};
use ensemblr_core::events::WorkspaceEvent;
use ensemblr_core::message::{Message, PromptId};
use ensemblr_core::modes::{ModeChange, ModeEvent, SessionModes, apply_mode_change};
use ensemblr_core::plan::{PLAN_MAX, PlanDecision, PlanRecord, PlanState, title_of};
use ensemblr_core::timeline::EntryKind;
use ensemblr_core::{SessionId, SessionRecord, WorkspaceId};
use ensemblr_protocol::{
    AgentFailure, AgentResponse, Failure, NewSession, PlanAnswer, Response, SessionState,
};

use self::approval::Approval;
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
    /// Held, with no `.await` inside, around each read of a plan's state
    /// and the events that change it.
    serial: Mutex<()>,
}

#[derive(Debug, Default)]
struct Inner {
    /// Each submission's plan, by its Session and the tool call that made
    /// it.
    submitted: HashMap<(SessionId, String), PlanRecord>,
    /// The plan Approve's turn implements, by Session ([`Approval`]), kept
    /// in the store too.
    approved: HashMap<SessionId, Approval>,
    /// Approve's prompt on its way to its Session's actor, by Session: it
    /// holds its approval as a queued one would ([`approved_for`]).
    sending: HashMap<SessionId, PromptId>,
    /// The Sessions whose plan is being handed off, each with whether its
    /// modes changed meanwhile: a hand-off that then fails dismisses the
    /// plan, as the change would have.
    handing_off: HashMap<SessionId, bool>,
}

impl Plans {
    /// `session`'s plan was decided or dismissed: a repeated tool call of
    /// its submissions can't come any more, so they are forgotten.
    pub(crate) fn settled(&self, session: SessionId) {
        lock(&self.inner)
            .submitted
            .retain(|(submitter, _), _| *submitter != session);
    }

    /// `session`'s plan is being handed off: a mode change leaves it to the
    /// hand-off's own decision.
    pub(crate) fn handing_off(&self, session: SessionId) -> bool {
        lock(&self.inner).handing_off.contains_key(&session)
    }

    /// `session`'s modes changed while its plan is being handed off: if the
    /// hand-off fails, the plan is dismissed.
    pub(crate) fn changed_while_handing_off(&self, session: SessionId) {
        if let Some(changed) = lock(&self.inner).handing_off.get_mut(&session) {
            *changed = true;
        }
    }

    /// The lock every read-then-record of a plan's state holds. Never held
    /// across an `.await`.
    pub(crate) fn serial(&self) -> MutexGuard<'_, ()> {
        lock(&self.serial)
    }
}

/// The plan the turn of `session`'s prompt `prompt` implements, its path
/// relative to the root worktree: the turn Approve starts says so in its
/// preamble. An approval bound to another prompt goes with this turn too
/// once that prompt no longer waits in the Session's queue: it ran while
/// Plan Mode was on again, the user took it out of the queue, or the daemon
/// stopped before sending it. It stays until a turn that carried it reached
/// the Harness ([`delivered`]), so a send that fails keeps it for the next.
pub(crate) fn approved_for(
    shared: &Shared,
    session: SessionId,
    prompt: Option<PromptId>,
) -> Option<String> {
    let (kept, sending) = {
        let inner = lock(&shared.agent.plans.inner);
        let kept = inner.approved.get(&session).cloned()?;
        (kept, inner.sending.get(&session).copied())
    };
    let ours = kept.prompt.is_none_or(|bound| {
        prompt == Some(bound)
            || (sending != Some(bound) && !approval::queued(shared, session, bound))
    });
    ours.then_some(kept.path)
}

/// Approve's prompt for `session` on its way to the actor
/// ([`Inner::sending`]); dropping it, once sent or abandoned, ends that.
struct Sending<'a> {
    /// Where the prompt is kept.
    shared: &'a Shared,
    /// Its Session.
    session: SessionId,
}

impl Drop for Sending<'_> {
    /// The prompt reached the actor, which started or queued it, or never
    /// will: it no longer holds its approval by being on its way.
    fn drop(&mut self) {
        lock(&self.shared.agent.plans.inner)
            .sending
            .remove(&self.session);
    }
}

/// A turn of `session` that carried its approved plan's block reached its
/// Harness: the approval is spent, in memory and in the store, under one
/// lock, so an [`unbind`] can't write it back.
pub(crate) fn delivered(shared: &Shared, session: SessionId) {
    let mut inner = lock(&shared.agent.plans.inner);
    if inner.approved.remove(&session).is_some() {
        approval::store(shared, session, None);
    }
}

/// Approve's own turn for `session`, of `prompt`, didn't start: the plan
/// goes with the next prompt instead, since the review is already
/// answered. An approval no longer bound to `prompt` is left as it is.
fn unbind(shared: &Shared, session: SessionId, prompt: PromptId) {
    let mut inner = lock(&shared.agent.plans.inner);
    let Some(kept) = inner
        .approved
        .get_mut(&session)
        .filter(|kept| kept.prompt == Some(prompt))
    else {
        return;
    };
    kept.prompt = None;
    let unbound = kept.clone();
    approval::store(shared, session, Some(&unbound));
}

/// `sessions` moved: their approvals in memory become `approvals`, as
/// [`approval::replace`] made them in the store. A Move's arrival brings
/// its package's; its departure leaves none.
pub(crate) fn moved(shared: &Shared, sessions: &[SessionId], approvals: &[(SessionId, Approval)]) {
    let mut inner = lock(&shared.agent.plans.inner);
    inner
        .approved
        .retain(|session, _| !sessions.contains(session));
    inner.approved.extend(
        approvals
            .iter()
            .filter(|(session, _)| sessions.contains(session))
            .cloned(),
    );
}

/// `AnswerPlan` → `Agent(PlanAnswered)`.
pub(crate) async fn answer(
    shared: &Arc<Shared>,
    (session, revision): (SessionId, Option<u32>),
    answer: PlanAnswer,
) -> Result<Response, Failure> {
    let opened = match answer {
        PlanAnswer::Approve { message } => {
            let message = message.unwrap_or_default();
            let (workspace, _, plan) = waiting(shared, session, revision)?;
            readable(shared, workspace, &plan)?;
            let _admitted = modes::ready(shared, session, &message).await?;
            let prompt = PromptId::from_uuid(uuid::Uuid::now_v7());
            approve(shared, (session, revision), prompt)?;
            let _sending = Sending { shared, session };
            let decision = PlanDecision::Approved;
            modes::note(shared, session, vec![EntryKind::PlanDecided { decision }]).await;
            if let Err(failure) = modes::send(shared, session, message, prompt).await {
                tracing::warn!(%session, ?failure, "an approved plan's turn didn't start");
                unbind(shared, session, prompt);
                return Err(failure);
            }
            None
        }
        PlanAnswer::Refine => {
            let decision = PlanDecision::Refining;
            {
                let _serial = shared.agent.plans.serial();
                let (workspace, record, _) = waiting(shared, session, revision)?;
                decide(
                    shared,
                    (workspace, session),
                    (record.modes, record.modes),
                    decision,
                    None,
                )?;
            }
            modes::note(shared, session, vec![EntryKind::PlanDecided { decision }]).await;
            modes::drain(shared, session).await;
            None
        }
        PlanAnswer::HandOff { model } => {
            let opened = hand_off(shared, (session, revision), model).await;
            modes::drain(shared, session).await;
            Some(opened?)
        }
    };
    Ok(Response::Agent(AgentResponse::PlanAnswered { opened }))
}

/// `session`'s Workspace, record and plan, while the plan waits (as
/// `revision`, when the client names the one it showed) and isn't being
/// handed off, no turn runs and no Move holds the Workspace: the
/// review shows only between turns, so an answer never races the turn that
/// submitted it (`exit_plan_mode` saves a plan while its turn goes on), and
/// a Move's package already has the plan.
///
/// # Errors
///
/// `turn_running` while a turn runs, `session_closed` for a closed
/// Session, a Move's `moving`, `no_pending_plan` otherwise.
fn waiting(
    shared: &Shared,
    session: SessionId,
    revision: Option<u32>,
) -> Result<(WorkspaceId, SessionRecord, PlanRecord), Failure> {
    let busy = shared.live.hub.session(session).is_some_and(|feed| {
        matches!(
            feed.summary().state,
            SessionState::Running | SessionState::AwaitingApproval | SessionState::AwaitingAnswer
        )
    });
    if busy {
        return Err(Failure::TurnRunning);
    }
    let (workspace, record) = recorded(shared, session)?;
    if record.closed {
        return Err(Failure::SessionClosed { session });
    }
    shared.state.refuse_if_held(workspace)?;
    let plan = record
        .plan
        .clone()
        .filter(|plan| plan.state == PlanState::Pending)
        .filter(|plan| revision.is_none_or(|seen| seen == plan.revision))
        .filter(|_| !shared.agent.plans.handing_off(session))
        .ok_or(Failure::Agent(AgentFailure::NoPendingPlan { session }))?;
    Ok((workspace, record, plan))
}

/// Approve, while the plan still waits: Plan Mode goes off, and the turn of
/// `prompt` implements the plan.
fn approve(
    shared: &Shared,
    (session, revision): (SessionId, Option<u32>),
    prompt: PromptId,
) -> Result<(), Failure> {
    let _serial = shared.agent.plans.serial();
    let (workspace, record, plan) = waiting(shared, session, revision)?;
    let modes = apply_mode_change(record.modes, ModeChange::Plan(false));
    let approval = Approval {
        prompt: Some(prompt),
        path: plan.path.clone(),
    };
    decide(
        shared,
        (workspace, session),
        (record.modes, modes),
        PlanDecision::Approved,
        Some(&approval),
    )?;
    let mut inner = lock(&shared.agent.plans.inner);
    inner.approved.insert(session, approval);
    inner.sending.insert(session, prompt);
    Ok(())
}

/// Records `decision` on the plan of `session` in `workspace`, its modes
/// going from the first of `modes` to the second, and Approve's `approval`
/// when there is one, all in one transaction, so a crash can't keep one
/// without the others. The caller holds [`Plans::serial`] and notes the
/// decision in the timeline.
fn decide(
    shared: &Shared,
    (workspace, session): (WorkspaceId, SessionId),
    (before, after): (SessionModes, SessionModes),
    decision: PlanDecision,
    approval: Option<&Approval>,
) -> Result<(), Failure> {
    let events: Vec<WorkspaceEvent> = (after != before)
        .then_some(ModeEvent::ModesChanged {
            session,
            modes: after,
        })
        .into_iter()
        .chain([ModeEvent::PlanDecided { session, decision }])
        .map(WorkspaceEvent::Mode)
        .collect();
    workspaces::record_events(shared, workspace, &events, |sql| match approval {
        Some(approval) => approval::keep(sql, session, Some(approval)),
        None => Ok(()),
    })?;
    modes::changed(shared, session, after, true);
    Ok(())
}

/// Hand off: a new Session in the same Workspace, on `model` or this one's,
/// with both modes off, is sent the plan's file to implement. The review
/// holds until it opens, a mode change meanwhile leaving the plan to it. One
/// that doesn't open leaves the plan waiting, unless the modes changed
/// meanwhile: then it is dismissed, as that change would have. An
/// implementer that opened is answered even when its decision couldn't be
/// recorded (a store failure, logged): the plan then still waits, and the
/// user sees the new Session before deciding again.
async fn hand_off(
    shared: &Arc<Shared>,
    (session, revision): (SessionId, Option<u32>),
    model: Option<String>,
) -> Result<ensemblr_protocol::SessionSummary, Failure> {
    let (workspace, record, plan) = {
        let _serial = shared.agent.plans.serial();
        let held = waiting(shared, session, revision)?;
        lock(&shared.agent.plans.inner)
            .handing_off
            .insert(session, false);
        held
    };
    let opened = open_implementer(shared, workspace, &record, &plan, model).await;
    let decided = {
        let _serial = shared.agent.plans.serial();
        let changed = lock(&shared.agent.plans.inner)
            .handing_off
            .remove(&session)
            .unwrap_or(false);
        let decision = match &opened {
            Ok(summary) => Some(PlanDecision::HandedOff { to: summary.id }),
            Err(_) => changed.then_some(PlanDecision::Dismissed),
        };
        decision.and_then(|decision| {
            let recorded = recorded(shared, session).and_then(|(_, now)| {
                decide(
                    shared,
                    (workspace, session),
                    (now.modes, now.modes),
                    decision,
                    None,
                )
            });
            if let Err(failure) = &recorded {
                tracing::warn!(%session, ?failure, "a hand-off's decision wasn't recorded");
            }
            recorded.ok().map(|()| decision)
        })
    };
    if let Some(decision) = decided {
        modes::note(shared, session, vec![EntryKind::PlanDecided { decision }]).await;
    }
    opened
}

/// The root worktree of `workspace`, once `plan`'s file reads as
/// `ReadPlan` reads it: a plan whose file is gone, isn't one, or holds a
/// revision the record doesn't stand for (written just before the daemon
/// stopped) can't be approved or handed off, and its review stays; Refine
/// has the agent submit it again.
///
/// # Errors
///
/// `internal` when the file can't be read, or what finding the worktree
/// fails with.
fn readable(
    shared: &Shared,
    workspace: WorkspaceId,
    plan: &PlanRecord,
) -> Result<PathBuf, Failure> {
    let worktree = workspaces::live_worktree(shared, workspace)?;
    file::read(&worktree, &plan.path, plan.revision).map_err(|error| {
        tracing::warn!(%error, path = %plan.path, "a plan to answer has no readable file");
        Failure::Internal
    })?;
    Ok(worktree)
}

/// `path`, a plan's file relative to `workspace`'s root worktree, as the
/// Session of `record` reaches it: as it is from the root, by its full path
/// from a Child worktree, which doesn't share the root's `.context/`.
pub(crate) fn reach(
    shared: &Shared,
    workspace: WorkspaceId,
    record: &SessionRecord,
    path: &str,
) -> String {
    if record.worktree.is_none() {
        return path.to_owned();
    }
    workspaces::live_worktree(shared, workspace).map_or_else(
        |_| path.to_owned(),
        |root| root.join(path).to_string_lossy().into_owned(),
    )
}

/// `path`, relative to `session`'s root worktree, as `session` reaches it
/// ([`reach`]): the approved plan's, for the preamble.
pub(crate) fn reached_path(shared: &Shared, session: SessionId, path: &str) -> String {
    recorded(shared, session).map_or_else(
        |_| path.to_owned(),
        |(workspace, record)| reach(shared, workspace, &record, path),
    )
}

/// `session`'s plan with its path as the Session reaches it
/// ([`reach`]), for the brief's blocks that name it.
pub(crate) fn reached(shared: &Shared, session: SessionId) -> Option<PlanRecord> {
    let (workspace, record) = recorded(shared, session).ok()?;
    let plan = record.plan.clone()?;
    Some(PlanRecord {
        path: reach(shared, workspace, &record, &plan.path),
        ..plan
    })
}

/// Opens the Session that implements `plan`, attached by its file, in the
/// planning Session's own worktree, a Child worktree included, where the
/// file is reached by its full path ([`reach`]). "Same model" (`model`
/// `None`) keeps the planning Session's model, or, when it recorded none,
/// opens on its Harness's own default, as the planner did, never the app's
/// default on another Harness. A file that is gone, or isn't a plan file
/// `ReadPlan` would read, opens nothing, and the review stays.
///
/// # Errors
///
/// `internal` when the plan's file can't be read, or what opening fails
/// with.
async fn open_implementer(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
    record: &SessionRecord,
    plan: &PlanRecord,
    model: Option<String>,
) -> Result<ensemblr_protocol::SessionSummary, Failure> {
    let worktree = readable(shared, workspace, plan)?;
    let bytes = std::fs::metadata(worktree.join(&plan.path)).map_or(0, |file| file.len());
    let path = PathBuf::from(reach(shared, workspace, record, &plan.path));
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
        worktree: record.worktree,
    };
    match modes::open(shared, new, record.harness).await? {
        Response::SessionStarted { summary } => Ok(summary),
        _ => Err(Failure::Internal),
    }
}

/// `ReadPlan` → `Agent(Plan)`: the record and its file read under
/// [`Plans::serial`], so a revision saved meanwhile can't pair one
/// revision's title with another's Markdown.
pub(crate) fn read(shared: &Arc<Shared>, session: SessionId) -> Result<Response, Failure> {
    let _serial = shared.agent.plans.serial();
    let (workspace, record) = recorded(shared, session)?;
    let plan = record
        .plan
        .ok_or(Failure::Agent(AgentFailure::NoPendingPlan { session }))?;
    let worktree = workspaces::live_worktree(shared, workspace)?;
    let markdown = file::read(&worktree, &plan.path, plan.revision).map_err(|error| {
        tracing::warn!(%session, %error, path = %plan.path, "couldn't read a plan's file");
        Failure::Internal
    })?;
    Ok(Response::Agent(AgentResponse::Plan { plan, markdown }))
}

/// Saves `plan`, submitted by `session`'s tool call `call`, and puts it in
/// front of the user. The plan as recorded.
///
/// Holds [`Plans::serial`] throughout, so a mode change can't turn Plan
/// Mode off between the check and the record, and two first submissions in
/// one Workspace never pick the same free file name. A new plan drops an
/// approval of an earlier one its turn never carried, in the same
/// transaction: it can't be implemented any more. A revision rewrites
/// the file of the plan still open (Pending or Refining); a plan after a
/// decision gets a file of its own, so an approved or handed-off plan's
/// file, which an implementer reads by path, never changes under it.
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
    let _serial = shared.agent.plans.serial();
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
        previous: record
            .plan
            .as_ref()
            .filter(|plan| matches!(plan.state, PlanState::Pending | PlanState::Refining)),
        revision: record
            .plan
            .as_ref()
            .map_or(1, |plan| plan.revision.saturating_add(1)),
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
    workspaces::record(shared, workspace, &event, |sql| {
        approval::keep(sql, session, None)
    })?;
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
    let mut inner = lock(&shared.agent.plans.inner);
    inner.submitted.insert(key, submitted.clone());
    inner.approved.remove(&session);
    Ok(submitted)
}

/// Runs once the daemon's state is open: every approval kept in the store
/// (its plan approved, its implementing turn not yet at the Harness) goes
/// back in memory, so that turn still carries the approved plan's block.
/// One whose Session no Workspace holds any more is cleared.
pub(crate) fn started(shared: &Shared) {
    let (kept, gone): (Vec<_>, Vec<_>) = approval::load(shared)
        .into_iter()
        .partition(|(session, _)| recorded(shared, *session).is_ok());
    for (session, _) in gone {
        approval::store(shared, session, None);
    }
    lock(&shared.agent.plans.inner).approved.extend(kept);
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
