//! The seam between the server and the daemon: the server (Builder A)
//! authenticates, resolves the origin, parses the arguments and keeps the
//! deadline; the daemon implements [`Dispatch`] (Builder B's
//! `control::dispatch`), which decides, scopes, spends the guardrails,
//! confirms and runs the handler. The lead's, frozen.
//!
//! Cancelling is dropping: when the caller hangs up, or sends
//! `notifications/cancelled`, the server drops the call's future, so a
//! handler withdraws what it holds (a questionnaire, a confirmation, a
//! wait) when it is dropped. A non-blocking op that outlasts the deadline
//! is detached, not dropped: its effect may still land.

use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use crate::args::OpArgs;
use crate::audience::Audience;
use crate::envelope::Reply;
use crate::origin::Origin;

/// A call's answer, still to come.
pub type Pending = Pin<Box<dyn Future<Output = Reply> + Send>>;

/// What the daemon answers the server with.
pub trait Dispatch: Send + Sync + 'static {
    /// `origin`'s audience, with the feature flags as they are now: what
    /// `tools/list` cuts by.
    fn audience(&self, origin: &Origin) -> Audience;

    /// Runs one call whose arguments parsed and checked.
    fn call(&self, origin: Arc<Origin>, args: OpArgs) -> Pending;

    /// Runs parsed `args` from `origin`, retaining the original JSON `_input`
    /// for dispatchers that require an exact hook authorization match.
    /// Returns the pending reply.
    fn call_with_input(
        &self,
        origin: Arc<Origin>,
        args: OpArgs,
        _input: serde_json::Value,
    ) -> Pending {
        self.call(origin, args)
    }
}
