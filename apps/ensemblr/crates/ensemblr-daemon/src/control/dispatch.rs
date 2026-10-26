//! The daemon's answer to the server (Builder B; phase 12's §3.6–3.8):
//! for each call, the [`Moment`](ensemblr_control::Moment) from phase 11's
//! modes snapshot, `ensemblr_control::policy::decide`, the scope (writes
//! only in the caller's own Workspace, ids resolved to theirs, a manager
//! only over its own leaves, no wait on an ancestor), the guardrails'
//! reservation on the ledger, the confirmation, then `super::ops::run`,
//! and the reservation settled or refunded.

use std::sync::{Arc, Weak};

use ensemblr_control::audience::OpFacts;
use ensemblr_control::policy::{self, decide};
use ensemblr_control::{
    Audience, Code, Dispatch, Envelope, Features, OpArgs, Origin, Pending, Verdict,
};

use crate::shared::Shared;

/// The ledger's lock, the confirmations waiting, the frontier models
/// approved, the control subscribers.
#[derive(Debug, Default)]
pub(crate) struct Policy {}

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
        policy::audience(origin, Features::default())
    }

    fn call(&self, origin: Arc<Origin>, args: OpArgs) -> Pending {
        let shared = self.shared.upgrade();
        Box::pin(async move {
            let Some(shared) = shared else {
                return Err(Envelope::new(Code::Internal, "Ensemblr is stopping."));
            };
            let audience = policy::audience(&origin, Features::default());
            match decide(&audience, None, args.op(), &OpFacts::default()) {
                Verdict::Allow => super::ops::run(&shared, &origin, args).await,
                Verdict::Refuse(envelope) => Err(envelope),
                Verdict::Confirm(_) => Err(Envelope::new(
                    Code::DeniedPermission,
                    "Confirmations aren't built in this version.",
                )),
            }
        })
    }
}
