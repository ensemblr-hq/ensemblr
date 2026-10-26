//! Plan Mode and AFK per Session (phase 11, Builder B; GLOSSARY): the
//! toggles, recorded as `ModeEvent`s on the Workspace's Subject so another
//! Machine has them (Q6); turning one on turns the other off; turning Plan
//! Mode off while a plan waits dismisses the review. The gate reads each
//! Session's [`Modes`] snapshot, kept current on every event, never the
//! records' lock (ADR 0108's hot path).
//!
//! It also gathers each turn's preamble facts ([`preamble`]) and refuses a
//! message while a plan waits ([`check_send`]). [`note`] records what a
//! request decided (a mode change, a plan's decision) in the Session's
//! timeline, through its actor when one runs.

mod note;

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use ensemblr_core::events::WorkspaceEvent;
use ensemblr_core::followup::SendHow;
use ensemblr_core::message::Message;
use ensemblr_core::modes::{ModeChange, ModeEvent, SessionModes, apply_mode_change};
use ensemblr_core::permission::PermissionMode;
use ensemblr_core::plan::{PlanDecision, PlanState};
use ensemblr_core::queue::QueueSettings;
use ensemblr_core::timeline::{EntryKind, SessionNotice};
use ensemblr_core::{HarnessId, SessionId};
use ensemblr_policy::brief::{BriefFacts, Mechanism};
use ensemblr_policy::{Role, Spelling};
use ensemblr_protocol::{AgentFailure, AgentResponse, Failure, NewSession, Response};

pub(crate) use self::note::note;
use crate::shared::Shared;
use crate::state::lock;
use crate::workspaces;

/// The gate's snapshot of every running Session's moment.
#[derive(Debug, Default)]
pub(crate) struct Modes {
    /// Each running Session's facts, replaced whole on a change, so the
    /// gate holds one without a lock.
    sessions: Mutex<HashMap<SessionId, Arc<Facts>>>,
}

/// What the gate and the inhibitor read about one running Session.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Facts {
    /// Its modes.
    pub(crate) modes: SessionModes,
    /// Its plan waits for the user's review.
    pub(crate) plan_pending: bool,
    /// Its Workspace's Permission mode, as its last turn started: the
    /// prompt path reads it live.
    pub(crate) mode: PermissionMode,
    /// Its Harness.
    pub(crate) harness: HarnessId,
    /// The tools the user vouched for as read-only, for its Harness.
    pub(crate) trusted: Vec<String>,
    /// The compute queue's settings.
    pub(crate) queue: QueueSettings,
    /// Its linked directories.
    pub(crate) linked: Vec<PathBuf>,
    /// A turn runs.
    pub(crate) running: bool,
}

impl Modes {
    /// `session`'s facts, if it runs.
    pub(crate) fn facts(&self, session: SessionId) -> Option<Arc<Facts>> {
        lock(&self.sessions).get(&session).cloned()
    }

    /// `session` runs, with `facts`.
    pub(crate) fn put(&self, session: SessionId, facts: Facts) {
        lock(&self.sessions).insert(session, Arc::new(facts));
    }

    /// Changes `session`'s facts as `change` says, if it runs.
    pub(crate) fn change(&self, session: SessionId, change: impl FnOnce(&mut Facts)) {
        let mut sessions = lock(&self.sessions);
        if let Some(facts) = sessions.get_mut(&session) {
            change(Arc::make_mut(facts));
        }
    }

    /// `session` doesn't run any more.
    pub(crate) fn forget(&self, session: SessionId) {
        lock(&self.sessions).remove(&session);
    }

    /// Whether the sleep inhibitor should be held: a turn runs and
    /// `caffeinate` is on, or an AFK Session runs a turn (Q16).
    pub(crate) fn inhibits(&self, caffeinate: bool) -> bool {
        lock(&self.sessions)
            .values()
            .any(|facts| facts.running && (caffeinate || facts.modes.afk))
    }
}

/// `session`'s facts as its record, its Workspace and config.json have
/// them now. `None` for a Session that isn't recorded.
pub(crate) fn read_facts(shared: &Shared, session: SessionId) -> Option<Facts> {
    let (modes, plan_pending, harness, mode) = {
        let records = shared.state.records();
        records.workspaces.values().find_map(|entry| {
            let record = entry.workspace.sessions.get(&session)?;
            let pending = record
                .plan
                .as_ref()
                .is_some_and(|plan| plan.state == PlanState::Pending);
            let mode = super::mode_of(shared, &records, entry);
            Some((record.modes, pending, record.harness, mode))
        })?
    };
    let policy = shared.state.user_config().policy;
    let trusted = match harness {
        HarnessId::Pi => policy.pi_read_only_tools,
        HarnessId::ClaudeCode | HarnessId::Fake => policy.claude_read_only_tools,
        // Codex has no trust list (Q14).
        HarnessId::Codex => Vec::new(),
    };
    Some(Facts {
        modes,
        plan_pending,
        mode,
        harness,
        trusted,
        queue: policy.compute_queue,
        linked: crate::links::dirs(shared, session),
        running: false,
    })
}

/// `SetSessionModes` → `Agent(Modes)`: records the change, updates the
/// summary's `modes` and the gate's snapshot, and notes it in the
/// timeline; dismisses a waiting plan when Plan Mode goes off.
pub(crate) async fn set(
    shared: &Arc<Shared>,
    session: SessionId,
    change: ModeChange,
) -> Result<Response, Failure> {
    let (workspace, record) = super::recorded(shared, session)?;
    if record.closed {
        return Err(Failure::SessionClosed { session });
    }
    let modes = apply_mode_change(record.modes, change);
    if modes == record.modes {
        return Ok(Response::Agent(AgentResponse::Modes { modes }));
    }
    let event = WorkspaceEvent::Mode(ModeEvent::ModesChanged { session, modes });
    workspaces::record(shared, workspace, &event, |_| Ok(()))?;
    let mut entries = vec![EntryKind::Notice {
        notice: SessionNotice::ModesChanged { modes },
    }];
    let waiting = record
        .plan
        .as_ref()
        .is_some_and(|plan| plan.state == PlanState::Pending);
    if waiting && !modes.plan {
        let decision = PlanDecision::Dismissed;
        let event = WorkspaceEvent::Mode(ModeEvent::PlanDecided { session, decision });
        workspaces::record(shared, workspace, &event, |_| Ok(()))?;
        entries.push(EntryKind::PlanDecided { decision });
    }
    changed(shared, session, modes, waiting && !modes.plan);
    note(shared, session, entries).await;
    Ok(Response::Agent(AgentResponse::Modes { modes }))
}

/// `session`'s modes are `modes` now, and with `settled` its plan no longer
/// waits: the summary, the detail's plan, the gate's snapshot and the
/// inhibitor hear of it.
pub(crate) fn changed(shared: &Shared, session: SessionId, modes: SessionModes, settled: bool) {
    let hub = &shared.live.hub;
    if let Some(feed) = hub.session(session) {
        feed.update_summary(hub, |summary| summary.modes = modes);
        let plan = super::recorded(shared, session)
            .ok()
            .and_then(|(_, record)| record.plan);
        feed.update_detail(|detail| detail.plan = plan);
    }
    shared.agent.modes.change(session, |facts| {
        facts.modes = modes;
        facts.plan_pending &= !settled;
    });
    crate::power::update(shared);
}

/// Before a message is delivered: `plan_review_pending` while the
/// Session's plan waits for the user.
///
/// # Errors
///
/// `agent` `plan_review_pending`.
pub(crate) fn check_send(shared: &Shared, session: SessionId) -> Result<(), Failure> {
    let waiting = shared
        .state
        .records()
        .workspaces
        .values()
        .find_map(|entry| entry.workspace.sessions.get(&session))
        .and_then(|record| record.plan.as_ref())
        .is_some_and(|plan| plan.state == PlanState::Pending);
    if waiting {
        return Err(Failure::Agent(AgentFailure::PlanReviewPending { session }));
    }
    Ok(())
}

/// The preamble of `session`'s next turn, from its modes, role, plan,
/// linked directories (`crate::links::dirs`) and a restore's note
/// (`crate::checkpoints::take_restored`), through
/// `ensemblr_policy::brief::preamble`. `None` when it has nothing to say,
/// so the turn's text is the prompt alone.
///
/// The turn starts here, so the gate's snapshot is read again (the
/// Permission mode, the trust lists, the links) and the inhibitor hears
/// that a turn runs.
pub(crate) fn preamble(shared: &Shared, session: SessionId) -> Option<String> {
    let facts = read_facts(shared, session).map(|facts| Facts {
        running: true,
        ..facts
    });
    if let Some(facts) = &facts {
        shared.agent.modes.put(session, facts.clone());
    }
    crate::power::update(shared);
    let facts = facts?;
    let plan = super::recorded(shared, session)
        .ok()
        .and_then(|(_, record)| record.plan);
    let approved = shared.agent.plans.take_approved(session);
    let brief = BriefFacts {
        modes: facts.modes,
        // Every Session is a root until phase 12 records lineage.
        role: Role::Root,
        spelling: Spelling::of(facts.harness),
        mechanism: Mechanism::default(),
        plan: plan.as_ref(),
        approved: approved.as_deref(),
        linked: &facts.linked,
        restored: crate::checkpoints::take_restored(shared, session),
    };
    ensemblr_policy::brief::preamble(&brief)
}

/// Sends `session` `message` as the user would (`SendMessage`): Approve's
/// turn.
pub(crate) async fn send(
    shared: &Arc<Shared>,
    session: SessionId,
    message: Message,
) -> Result<Response, Failure> {
    super::open::send(shared, session, message, SendHow::Auto).await
}

/// Opens a Session as `StartSession` does: Hand off's.
pub(crate) async fn open(shared: &Arc<Shared>, new: NewSession) -> Result<Response, Failure> {
    super::open::start(shared, new).await
}

#[cfg(test)]
mod tests {
    use ensemblr_core::modes::SessionModes;
    use ensemblr_core::permission::PermissionMode;
    use ensemblr_core::queue::QueueSettings;
    use ensemblr_core::{HarnessId, SessionId};

    use super::{Facts, Modes};

    fn facts(afk: bool, running: bool) -> Facts {
        Facts {
            modes: SessionModes { plan: false, afk },
            plan_pending: false,
            mode: PermissionMode::WorkspaceTrusted,
            harness: HarnessId::Fake,
            trusted: Vec::new(),
            queue: QueueSettings::default(),
            linked: Vec::new(),
            running,
        }
    }

    fn id(n: u128) -> SessionId {
        SessionId::from_uuid(uuid::Uuid::from_u128(n))
    }

    #[test]
    fn the_inhibitor_follows_running_turns_and_afk() {
        let modes = Modes::default();
        modes.put(id(1), facts(false, true));
        modes.put(id(2), facts(true, false));

        assert!(!modes.inhibits(false), "nothing AFK runs");
        assert!(modes.inhibits(true), "a turn runs and caffeinate is on");
        modes.change(id(2), |facts| facts.running = true);
        assert!(modes.inhibits(false), "an AFK turn runs");
        modes.forget(id(2));
        assert!(!modes.inhibits(false));
        assert!(modes.facts(id(2)).is_none());
    }

    #[test]
    fn a_change_replaces_the_facts_the_gate_holds() {
        let modes = Modes::default();
        modes.put(id(1), facts(false, false));
        let held = modes.facts(id(1)).unwrap();

        modes.change(id(1), |facts| facts.modes.afk = true);

        assert!(
            !held.modes.afk,
            "what the gate holds doesn't change under it"
        );
        assert!(modes.facts(id(1)).unwrap().modes.afk);
    }
}
