//! Plan Mode and AFK (phase 11; GLOSSARY): two per-chat modes the daemon
//! keeps as Session records, so another Machine carrying the Workspace on
//! has them (ADR 0113). They can't both be on: turning one on turns the
//! other off, and a request that states both resolves to Plan Mode
//! (Ensemblr 0.2 ADR 0060). A sub-agent gets a snapshot of its parent's
//! with its open ([`crate::events::WorkspaceEvent::SessionOpened`]'s
//! `modes`), so an inherited mode is atomic with the open; after that each
//! Session owns its own.
//!
//! [`ModeEvent`] is what the shared log records about modes and plans;
//! [`fold`] folds it into the Session's record.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::id::SessionId;
use crate::plan::{PlanDecision, PlanRecord, PlanState};
use crate::session::SessionRecord;

/// A Session's modes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct SessionModes {
    /// Plan Mode: the agent only reads and plans.
    #[serde(default)]
    pub plan: bool,
    /// AFK: the user is away.
    #[serde(default)]
    pub afk: bool,
}

impl SessionModes {
    /// Both off.
    pub const OFF: Self = Self {
        plan: false,
        afk: false,
    };

    /// As it may stand: both on is Plan Mode alone.
    #[must_use]
    pub const fn normalized(self) -> Self {
        Self {
            plan: self.plan,
            afk: self.afk && !self.plan,
        }
    }
}

/// One change the user asks of a Session's modes. Written `{"plan":
/// true}`, `{"afk": false}` or `"off"`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ModeChange {
    /// Turn Plan Mode on or off.
    Plan(bool),
    /// Turn AFK on or off.
    Afk(bool),
    /// Turn both off.
    Off,
}

/// `now` after `change`: turning one mode on turns the other off.
#[must_use]
pub const fn apply_mode_change(now: SessionModes, change: ModeChange) -> SessionModes {
    match change {
        ModeChange::Plan(true) => SessionModes {
            plan: true,
            afk: false,
        },
        ModeChange::Afk(true) => SessionModes {
            plan: false,
            afk: true,
        },
        ModeChange::Plan(false) => SessionModes {
            plan: false,
            afk: now.afk,
        },
        ModeChange::Afk(false) => SessionModes {
            plan: now.plan,
            afk: false,
        },
        ModeChange::Off => SessionModes::OFF,
    }
}

/// The modes a request that states some of them leaves: what it doesn't
/// state stays as `now` has it, and both on is Plan Mode.
#[must_use]
pub fn resolve_stated(
    stated_plan: Option<bool>,
    stated_afk: Option<bool>,
    now: SessionModes,
) -> SessionModes {
    SessionModes {
        plan: stated_plan.unwrap_or(now.plan),
        afk: stated_afk.unwrap_or(now.afk),
    }
    .normalized()
}

/// What the shared log records about a Session's modes and its plan, under
/// [`crate::events::WorkspaceEvent::Mode`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "mode", rename_all = "snake_case")]
pub enum ModeEvent {
    /// The Session's modes changed.
    ModesChanged {
        /// The Session.
        session: SessionId,
        /// Its modes now.
        modes: SessionModes,
    },
    /// A planning Session submitted its plan, or a revision of it: the file
    /// under [`crate::plan::PLAN_DIR`] holds it, and it waits for the
    /// user's review.
    PlanSubmitted {
        /// The Session.
        session: SessionId,
        /// The file, relative to the worktree.
        path: String,
        /// Its title.
        title: String,
        /// Its revision, from 1.
        revision: u32,
    },
    /// The user decided on the plan that waits.
    PlanDecided {
        /// The Session.
        session: SessionId,
        /// What they decided.
        decision: PlanDecision,
    },
}

impl ModeEvent {
    /// The Session it is about.
    #[must_use]
    pub const fn session(&self) -> SessionId {
        match self {
            Self::ModesChanged { session, .. }
            | Self::PlanSubmitted { session, .. }
            | Self::PlanDecided { session, .. } => *session,
        }
    }
}

/// `sessions` after `event`. An event about a Session that wasn't opened,
/// or a decision with no plan, changes nothing.
#[must_use]
pub fn fold(
    mut sessions: BTreeMap<SessionId, SessionRecord>,
    event: &ModeEvent,
) -> BTreeMap<SessionId, SessionRecord> {
    let Some(record) = sessions.get_mut(&event.session()) else {
        return sessions;
    };
    match event {
        ModeEvent::ModesChanged { modes, .. } => record.modes = modes.normalized(),
        ModeEvent::PlanSubmitted {
            path,
            title,
            revision,
            ..
        } => {
            record.plan = Some(PlanRecord {
                path: path.clone(),
                title: title.clone(),
                revision: *revision,
                state: PlanState::Pending,
            });
        }
        ModeEvent::PlanDecided { decision, .. } => {
            if let Some(plan) = &mut record.plan {
                plan.state = PlanState::of(*decision);
            }
        }
    }
    sessions
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::{ModeChange, ModeEvent, SessionModes, apply_mode_change, fold, resolve_stated};
    use crate::plan::{PlanDecision, PlanState};
    use crate::{HarnessId, SessionId, SessionRecord};

    const PLAN: SessionModes = SessionModes {
        plan: true,
        afk: false,
    };
    const AFK: SessionModes = SessionModes {
        plan: false,
        afk: true,
    };

    #[test]
    fn turning_one_mode_on_turns_the_other_off() {
        assert_eq!(apply_mode_change(AFK, ModeChange::Plan(true)), PLAN);
        assert_eq!(apply_mode_change(PLAN, ModeChange::Afk(true)), AFK);
        assert_eq!(
            apply_mode_change(PLAN, ModeChange::Afk(false)),
            PLAN,
            "turning one off leaves the other"
        );
        assert_eq!(apply_mode_change(AFK, ModeChange::Off), SessionModes::OFF);
    }

    #[test]
    fn a_request_that_states_both_is_plan_mode() {
        assert_eq!(resolve_stated(Some(true), Some(true), AFK), PLAN);
        assert_eq!(resolve_stated(None, Some(true), SessionModes::OFF), AFK);
        assert_eq!(resolve_stated(None, Some(true), PLAN), PLAN);
        assert_eq!(
            SessionModes {
                plan: true,
                afk: true
            }
            .normalized(),
            PLAN
        );
    }

    #[test]
    fn a_change_is_written_as_the_mode_it_sets() {
        let written = |change: ModeChange| serde_json::to_value(change).unwrap();

        assert_eq!(
            written(ModeChange::Plan(true)),
            serde_json::json!({"plan": true})
        );
        assert_eq!(written(ModeChange::Off), serde_json::json!("off"));
        assert_eq!(
            serde_json::from_value::<SessionModes>(serde_json::json!({})).unwrap(),
            SessionModes::OFF
        );
    }

    #[test]
    fn modes_and_plans_fold_into_the_sessions_record() {
        let session: SessionId = "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d70".parse().unwrap();
        let sessions = BTreeMap::from([(session, SessionRecord::opened(HarnessId::Fake, None))]);
        let events = [
            ModeEvent::ModesChanged {
                session,
                modes: PLAN,
            },
            ModeEvent::PlanSubmitted {
                session,
                path: ".context/plans/20261025-1400-parser.md".to_owned(),
                title: "Parser".to_owned(),
                revision: 2,
            },
            ModeEvent::PlanDecided {
                session,
                decision: PlanDecision::Refining,
            },
        ];

        let folded = events.iter().fold(sessions, fold);

        let record = &folded[&session];
        assert_eq!(record.modes, PLAN);
        let plan = record.plan.as_ref().unwrap();
        assert_eq!((plan.revision, plan.state), (2, PlanState::Refining));
    }
}
