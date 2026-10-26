//! The handlers (phase 12's §2.2–2.3), routed by the group each call's
//! arguments parsed into (the lead's): every part handles its own group's
//! ops in its own file. A handler runs after the policy, the scope, the
//! guardrails and the confirmation passed, and answers the op's result as
//! JSON, fitted to `ensemblr_control::fit::MAX_AGENT_PAYLOAD_CHARS`.

pub(crate) mod conversation;
pub(crate) mod terminal;
pub(crate) mod workspace;

use std::sync::Arc;

use ensemblr_control::{OpArgs, Origin, Reply};

use crate::shared::Shared;

/// Runs `args`' op for `origin`.
pub(crate) async fn run(shared: &Arc<Shared>, origin: &Origin, args: OpArgs) -> Reply {
    match args {
        OpArgs::Conversation(args) => conversation::run(shared, origin, args).await,
        OpArgs::Workspace(args) => workspace::run(shared, origin, args).await,
        OpArgs::Terminal(args) => terminal::run(shared, origin, args).await,
    }
}

/// Step 0's answer for every op of a group whose part isn't built yet.
pub(crate) async fn unbuilt(shared: &Arc<Shared>, origin: &Origin, args: OpArgs) -> Reply {
    let _ = shared;
    std::future::ready(()).await;
    unavailable(origin, args.op())
}

/// The answer of an op whose service isn't built in this version: the
/// plan's `not-found` with "not available in this build".
pub(crate) fn unavailable(origin: &Origin, op: ensemblr_control::Op) -> Reply {
    let _ = origin;
    Err(ensemblr_control::Envelope::new(
        ensemblr_control::Code::NotFound,
        format!("`{}` isn't available in this build.", op.name()),
    ))
}
