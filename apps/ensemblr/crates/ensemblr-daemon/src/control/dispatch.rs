//! The daemon's answer to the server (phase 12's §3.6–3.8, ADR 0270): for
//! each call it [`look`]s once, asks `ensemblr_control::policy::decide`,
//! reserves the guardrails' spend, asks the user what `decide` said to ask
//! and then, from a new look, whether what the call names is still the
//! caller's, runs `super::ops::run`, and settles or refunds the spend.
//!
//! AFK approves a control write at the confirmation only. A settings change
//! raises no card and runs only on Concierge's one-use approval, AFK or not.
//! A non-blocking call's confirmations end with its deadline (ADR 0175), and
//! so do a Concierge Task's blocking calls' (ADR 0304).
//! A call dropped while it waits on the user withdraws its confirmation and
//! refunds its spend; one dropped while its handler runs keeps the spend,
//! since its effect may have landed.

mod confirm;
pub(crate) mod look;
pub(crate) mod scope;
pub(crate) mod spend;

use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::{Arc, Mutex, Weak};

use ensemblr_control::args::{conversation, workspace};
use ensemblr_control::policy;
use ensemblr_control::{Audience, Code, Dispatch, Envelope, OpArgs, Origin, Pending, Reply};
use ensemblr_core::{HarnessId, SessionId, WorkspaceId};
use ensemblr_policy::reason;

use super::feed::Feed;
use super::ledger::Ledger;
use crate::shared::Shared;
use look::look;

/// The ledger's lock, the confirmations waiting, the frontier models
/// approved, the control subscribers.
#[derive(Debug, Default)]
pub(crate) struct Policy {
    /// The guardrails' ledger and the slots reserved.
    pub(crate) ledger: Ledger,
    /// Root-hook authorizations, bounded per Session and consumed by dispatch.
    root_calls: Mutex<HashMap<SessionId, VecDeque<(ensemblr_control::Op, serde_json::Value)>>>,
    /// The confirmations waiting and the apps following them.
    pub(crate) feed: Feed,
    /// The frontier models the user approved, per Workspace, for this run.
    pub(crate) frontier: Mutex<HashSet<(WorkspaceId, String)>>,
    /// What the Workspace ops keep: Linear's port, the Checks pulls.
    pub(crate) workspace: super::ops::workspace::State,
}

/// Maximum root calls of one tool waiting for dispatch in one Session.
const ROOT_CALLS_MAX: usize = 8;

impl Policy {
    /// Records a passed root hook's `input` for `tool` in `session`; other
    /// tools, sub-agents and invalid inputs leave no authorization. Past
    /// [`ROOT_CALLS_MAX`], the oldest call of the same tool goes.
    pub(crate) fn note_root_call(
        &self,
        session: SessionId,
        tool: &str,
        input: serde_json::Value,
        sub_agent: bool,
    ) {
        if sub_agent {
            return;
        }
        let op = match tool {
            "mcp__ensemblr__ensemblr_save_memory" => ensemblr_control::Op::SaveMemory,
            "mcp__ensemblr__ensemblr_delete_memory" => ensemblr_control::Op::DeleteMemory,
            "mcp__ensemblr__ensemblr_exit_plan_mode" => ensemblr_control::Op::ExitPlanMode,
            _ => return,
        };
        let Ok(args) = ensemblr_control::args::parse(op, input.clone()) else {
            return;
        };
        if unmatched(&args).is_none() {
            return;
        }
        let mut calls = crate::state::lock(&self.root_calls);
        let pending = calls.entry(session).or_default();
        let same_tool = |(noted, _): &(ensemblr_control::Op, serde_json::Value)| *noted == op;
        if pending.iter().filter(|call| same_tool(call)).count() == ROOT_CALLS_MAX
            && let Some(oldest) = pending.iter().position(same_tool)
        {
            pending.remove(oldest);
        }
        pending.push_back((op, input));
    }

    /// Drops every unused authorization for `session` at turn end or hook failure.
    pub(crate) fn clear_root_calls(&self, session: SessionId) {
        crate::state::lock(&self.root_calls).remove(&session);
    }

    /// Consumes one authorization equal to `args` in `session`, returning
    /// false when none exists. `input` is the original JSON, ignoring object key order.
    fn take_root_call(&self, session: SessionId, args: &OpArgs, input: &serde_json::Value) -> bool {
        let mut calls = crate::state::lock(&self.root_calls);
        let Some(pending) = calls.get_mut(&session) else {
            return false;
        };
        let found = pending
            .iter()
            .position(|(op, noted)| *op == args.op() && noted == input);
        if let Some(index) = found {
            pending.remove(index);
        }
        if pending.is_empty() {
            calls.remove(&session);
        }
        found.is_some()
    }
}

/// What a Claude Code Session is told when no root call its gate passed
/// matches `args`: a plan, or a memory write for all repositories. `None` for
/// every other call, which needs no match (ADR 0321).
fn unmatched(args: &OpArgs) -> Option<&'static str> {
    let place = match args {
        OpArgs::Conversation(conversation::Args::ExitPlanMode(_)) => {
            return Some(reason::PLAN_UNMATCHED);
        }
        OpArgs::Workspace(workspace::Args::SaveMemory(args)) => args.place,
        OpArgs::Workspace(workspace::Args::DeleteMemory(args)) => args.place,
        _ => return None,
    };
    (place == workspace::MemoryScope::All).then_some(reason::MEMORY_UNMATCHED)
}

/// What the server answers through.
pub(crate) fn dispatcher(shared: &Arc<Shared>) -> Arc<dyn Dispatch> {
    Arc::new(Dispatcher {
        shared: Arc::downgrade(shared),
    })
}

struct Dispatcher {
    shared: Weak<Shared>,
}

impl Dispatch for Dispatcher {
    fn audience(&self, origin: &Origin) -> Audience {
        self.shared.upgrade().map_or_else(
            || policy::audience(origin),
            |shared| audience(&shared, origin),
        )
    }

    /// Runs `args` from `origin` without a hook input, so a Claude Code call
    /// that needs a match is refused.
    fn call(&self, origin: Arc<Origin>, args: OpArgs) -> Pending {
        self.call_with_input(origin, args, serde_json::Value::Null)
    }

    /// Runs `args` from `origin`, matching its original JSON `input` to the root hook.
    fn call_with_input(
        &self,
        origin: Arc<Origin>,
        args: OpArgs,
        input: serde_json::Value,
    ) -> Pending {
        let shared = self.shared.upgrade();
        Box::pin(async move {
            let Some(shared) = shared else {
                return Err(Envelope::new(
                    Code::Internal,
                    "Ensemblr is stopping. Retry once it is back.",
                ));
            };
            Box::pin(dispatch(&shared, &origin, args, input)).await
        })
    }
}

/// `origin`'s audience, knowing which trees a Concierge Task started.
fn audience(shared: &Shared, origin: &Origin) -> Audience {
    Audience {
        concierge_tree: super::bridge::task_of(shared, origin).is_some(),
        ..policy::audience(origin)
    }
}

/// Runs `args` for `origin` against `shared`, from policy through reservation
/// to the reply. Returns the handler's result or the refusal of the policy,
/// the arguments, the guardrails or the confirmation. `input` is the original JSON.
async fn dispatch(
    shared: &Arc<Shared>,
    origin: &Origin,
    args: OpArgs,
    input: serde_json::Value,
) -> Reply {
    if let ensemblr_control::OriginKind::Session {
        session,
        harness: HarnessId::ClaudeCode,
    } = origin.kind
        && let Some(reason) = unmatched(&args)
        && !shared.control.policy.take_root_call(session, &args, &input)
    {
        return Err(Envelope::new(Code::DeniedScope, reason));
    }
    let op = args.op();
    let seen = look(shared, origin, &args)?;
    let asks = policy::decide(origin, &args, &seen)?;
    if let OpArgs::Workspace(workspace::Args::UpdateAppSettings(input)) = &args {
        super::ops::workspace::validate_update_app_settings(input)?;
    }
    let mut spent = spend::reserve(shared, origin, op)?;
    if !asks.is_empty() {
        let asked = async {
            for kind in asks {
                confirm::confirm(shared, origin, &seen, *kind, &args).await?;
            }
            Ok::<(), Envelope>(())
        };
        confirm::within(shared, origin, op, asked).await?;
        policy::reach(origin, &args, &look(shared, origin, &args)?)?;
    }
    spent.started();
    let reply = Box::pin(spent.run(super::ops::run(shared, origin, args))).await;
    spent.finish(reply.is_ok());
    reply
}

#[cfg(test)]
mod automation_tests;
#[cfg(test)]
pub(crate) use automation_tests::run_of;
#[cfg(test)]
mod task_tests;
#[cfg(test)]
mod tests;
