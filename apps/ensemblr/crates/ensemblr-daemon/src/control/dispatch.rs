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

use std::collections::HashSet;
use std::sync::{Arc, Mutex, Weak};

use ensemblr_control::args::workspace;
use ensemblr_control::policy;
use ensemblr_control::{Audience, Code, Dispatch, Envelope, OpArgs, Origin, Pending, Reply};
use ensemblr_core::WorkspaceId;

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

/// Runs `args` for `origin` against `shared`, from policy through reservation
/// to the reply. Returns the handler's result or the refusal of the policy,
/// the arguments, the guardrails or the confirmation.
async fn dispatch(shared: &Arc<Shared>, origin: &Origin, args: OpArgs) -> Reply {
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
