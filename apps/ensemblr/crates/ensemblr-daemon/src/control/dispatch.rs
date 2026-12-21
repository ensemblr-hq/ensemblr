//! The daemon's answer to the server (Builder B; phase 12's §3.6–3.8):
//! for each call, the [`Moment`](ensemblr_control::Moment) from phase 11's
//! modes snapshot, `ensemblr_control::policy::decide`, the scope (writes
//! only in the caller's own Workspace, ids resolved to theirs, a manager
//! only over its own leaves, no wait on an ancestor), the guardrails'
//! reservation on the ledger, the confirmation, then `super::ops::run`,
//! and the reservation settled or refunded.
//!
//! The order inside [`dispatch`]: for an automation run, the five-op
//! allowlist and then its Project scope, before anything about the target is
//! read (ADR 0251); the decision (static axes, Plan Mode,
//! AFK, the Permission mode, the overlays), the write scope, the
//! Concierge's linked Projects ([`linked`]), the
//! reservation, each confirmation (AFK approves a control write and a
//! settings change at this boundary only; a peer and a frontier model it
//! has refused already), then the handler. A non-blocking call's
//! confirmations end with its deadline (ADR 0175). A call dropped while it
//! waits on the user withdraws its confirmation and refunds its spend; one
//! dropped while its handler runs keeps the spend, since its effect may
//! have landed. The conversation ops' own scope rules (a manager's leaves,
//! a wait's deadlock) are their handlers'.

mod confirm;
pub(crate) mod linked;
mod moment;
pub(crate) mod scope;
pub(crate) mod spend;

use std::collections::HashSet;
use std::sync::{Arc, Mutex, Weak};

use ensemblr_control::policy::{self, decide_spelled};
use ensemblr_control::{
    Audience, Code, Dispatch, Envelope, OpArgs, Origin, Pending, Reply, Verdict,
};
use ensemblr_core::WorkspaceId;

use super::feed::Feed;
use super::ledger::Ledger;
use crate::shared::Shared;

/// The ledger's lock, the confirmations waiting, the frontier models
/// approved, the control subscribers.
#[derive(Debug, Default)]
pub(crate) struct Policy {
    /// The guardrails' ledger and the slots reserved.
    pub(crate) ledger: Ledger,
    /// The confirmations waiting and the apps following them.
    pub(crate) feed: Feed,
    /// The frontier models the user approved, per Workspace, for this run.
    pub(crate) frontier: Mutex<HashSet<(WorkspaceId, String)>>,
    /// What the Workspace ops keep: Linear's port, the Checks pulls.
    pub(crate) workspace: super::ops::workspace::State,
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

    fn call(&self, origin: Arc<Origin>, args: OpArgs) -> Pending {
        let shared = self.shared.upgrade();
        Box::pin(async move {
            let Some(shared) = shared else {
                return Err(Envelope::new(
                    Code::Internal,
                    "Ensemblr is stopping. Retry once it is back.",
                ));
            };
            Box::pin(dispatch(&shared, &origin, args)).await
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

/// Runs `args` for `origin` against `shared`, from policy through reservation to the reply.
/// Returns the handler's result or the policy, scope, confirmation or guardrail refusal.
async fn dispatch(shared: &Arc<Shared>, origin: &Origin, args: OpArgs) -> Reply {
    let op = args.op();
    if origin.automation().is_some() {
        policy::automation_gate(origin, op)?;
        linked::check(shared, origin, &args)?;
    }
    if let OpArgs::Workspace(ensemblr_control::args::workspace::Args::UpdateAppSettings(input)) =
        &args
    {
        super::ops::workspace::validate_update_app_settings(input)?;
    }
    let workspace = scope::workspace_of(shared, origin, &args);
    let audience = audience(shared, origin);
    let Some(moment) = moment::moment(shared, origin, workspace) else {
        return Err(Envelope::new(
            Code::Internal,
            ensemblr_policy::reason::UNREACHABLE,
        ));
    };
    let facts = moment::facts(shared, origin, workspace, &args);
    let asks = match decide_spelled(&audience, Some(&moment), op, &facts, origin.spelling) {
        Verdict::Refuse(refusal) => return Err(refusal),
        Verdict::Allow => Vec::new(),
        Verdict::Confirm(kind) => confirm::asks(kind, facts),
    };
    scope::check(origin, &args)?;
    linked::check(shared, origin, &args)?;
    let mut spent = spend::reserve(shared, origin, op)?;
    let asked = async {
        for kind in asks {
            confirm::confirm(shared, origin, workspace, &moment, kind, &args).await?;
        }
        Ok::<(), Envelope>(())
    };
    confirm::within(shared, op, asked).await?;
    spent.started();
    let reply = Box::pin(spent.run(super::ops::run(shared, origin, args))).await;
    spent.finish(reply.is_ok());
    reply
}

#[cfg(test)]
mod automation_tests;
#[cfg(test)]
mod tests;
