//! The guardrails' pure core (phase 12's §3.7; Builder B): what a call
//! spends ([`Spend`]), the counts its tree holds against it ([`Counts`]),
//! and whether one more fits `app.agentControl`'s numbers ([`check`]). The
//! daemon keeps the counts: the ledger (`control::ledger`, a local table)
//! for lifetime and per-minute ones, its terminal and queue services for
//! what is open now, plus its reservations still in flight. Time is the
//! daemon's to pass in, so the tests fake it.
//!
//! The limits, as Ensemblr 0.2 set them (ADR 0111): a spawn needs room
//! below the caller (depth), a lifetime count per tree (closing a child
//! gives nothing back) and a rolling minute; a terminal start an open slot
//! and a rolling minute, never a lifetime count; an enqueue an unfinished
//! slot and a rolling minute; a message to the Concierge a count per
//! Session and a rolling minute.

use ensemblr_core::config::control::ControlConfig;
use ensemblr_policy::Spelling;

use crate::envelope::{Code, Envelope};
use crate::op::Op;

/// How long a per-minute count looks back, in milliseconds.
pub const WINDOW_MS: i64 = 60_000;

/// A budget a call spends.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Spend {
    /// A spawn (the `S` ops): a conversation, a chat tab, a view, a review,
    /// a Terminal agent, a Workspace.
    Spawn,
    /// A terminal start (`T`).
    Terminal,
    /// A compute-queue enqueue (`Q`).
    Queue,
    /// A message to the Concierge, counted per Session.
    ConciergeMessage,
}

impl Spend {
    /// The budget `op` spends, if any.
    #[must_use]
    pub fn of(op: Op) -> Option<Self> {
        let gate = op.def().gate;
        if gate.spawn {
            Some(Self::Spawn)
        } else if gate.terminal {
            Some(Self::Terminal)
        } else if gate.queue {
            Some(Self::Queue)
        } else if matches!(op, Op::MessageConcierge) {
            Some(Self::ConciergeMessage)
        } else {
            None
        }
    }

    /// Its ledger rows' `kind`.
    #[must_use]
    pub const fn kind(self) -> &'static str {
        match self {
            Self::Spawn => "spawn",
            Self::Terminal => "terminal",
            Self::Queue => "enqueue",
            Self::ConciergeMessage => "concierge_message",
        }
    }

    /// Whether its rows count for good (a lifetime budget) rather than for
    /// a minute, after which the ledger prunes them.
    #[must_use]
    pub const fn lifetime(self) -> bool {
        matches!(self, Self::Spawn | Self::ConciergeMessage)
    }

    /// Whether it holds a slot while it lasts (an open terminal, an
    /// unfinished job), counted by the services rather than the ledger.
    #[must_use]
    pub const fn holds(self) -> bool {
        matches!(self, Self::Terminal | Self::Queue)
    }
}

/// What a tree (or, for [`Spend::ConciergeMessage`], a Session) has spent
/// of one budget.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Counts {
    /// Every row the ledger keeps for good.
    pub lifetime: u32,
    /// The rows of the last [`WINDOW_MS`].
    pub last_minute: u32,
    /// What it holds now: the open terminals or unfinished jobs the
    /// services see, plus the reservations not settled yet.
    pub held: u32,
}

/// Whether spending `spend` once more fits `limits`, for a caller at
/// `depth` whose `counts` these are; the refusal names tools in `spelling`.
///
/// # Errors
///
/// `denied-quota` for the depth, a lifetime budget or the slots held;
/// `denied-rate` for a minute's.
pub fn check(
    spend: Spend,
    counts: &Counts,
    depth: u8,
    limits: &ControlConfig,
    spelling: Spelling,
) -> Result<(), Envelope> {
    match spend {
        Spend::Spawn => {
            if depth >= limits.max_depth {
                return Err(quota(format!(
                    "Delegation goes {} levels deep at most, and this conversation sits at the \
                     bottom, so it can't open anything below it. Do the work yourself and report \
                     to the agent that started you.",
                    limits.max_depth
                )));
            }
            if counts.lifetime >= limits.spawns_per_tree {
                return Err(quota(format!(
                    "This delegation tree has spent its {} spawns, and closing a conversation \
                     doesn't give one back. Reuse the conversations you have with {}, or finish \
                     the work yourself.",
                    limits.spawns_per_tree,
                    tool(spelling, "send_follow_up"),
                )));
            }
            minute(counts, limits.spawns_per_minute, "spawns")
        }
        Spend::Terminal => {
            if counts.held >= limits.terminals_open {
                return Err(quota(format!(
                    "This delegation tree holds {} terminals open, the most it may. Close one \
                     with {} and `close: true` first.",
                    limits.terminals_open,
                    tool(spelling, "stop_terminal"),
                )));
            }
            minute(counts, limits.terminal_starts_per_minute, "terminal starts")
        }
        Spend::Queue => {
            if counts.held >= limits.queued_jobs {
                return Err(quota(format!(
                    "This delegation tree has {} jobs in the compute queue unfinished, the most \
                     it may. Wait for one with {}, or cancel one with {}.",
                    limits.queued_jobs,
                    tool(spelling, "wait_for_job"),
                    tool(spelling, "cancel_job"),
                )));
            }
            minute(counts, limits.enqueues_per_minute, "enqueues")
        }
        Spend::ConciergeMessage => {
            if counts.lifetime >= limits.concierge_messages_per_session {
                return Err(quota(format!(
                    "This conversation has sent the Concierge its {} messages. Put what is left \
                     in your final report instead.",
                    limits.concierge_messages_per_session
                )));
            }
            minute(
                counts,
                limits.concierge_messages_per_minute,
                "messages to the Concierge",
            )
        }
    }
}

/// The per-minute half of a budget.
fn minute(counts: &Counts, limit: u32, what: &str) -> Result<(), Envelope> {
    if counts.last_minute >= limit {
        return Err(Envelope::new(
            Code::DeniedRate,
            format!(
                "That is {limit} {what} in the last minute, the most this tree may make. Wait a \
                 minute and try again, or do the work without it."
            ),
        ));
    }
    Ok(())
}

fn quota(error: String) -> Envelope {
    Envelope::new(Code::DeniedQuota, error)
}

fn tool(spelling: Spelling, name: &str) -> String {
    format!("`{}`", spelling.tool(name))
}
