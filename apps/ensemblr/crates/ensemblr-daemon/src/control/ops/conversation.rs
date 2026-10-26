//! The conversation ops (Builder C): spawning and steering sub-agents on
//! persisted lineage, waits on the Session actors' state (nothing polls,
//! ADR 0108), reports, naming, the record of a conversation, reviews, the
//! questionnaire through phase 6's question slot, plans through phase
//! 11's `plans::submit`, the brief and the tool inventory.

use std::sync::Arc;

use ensemblr_control::args::conversation::Args;
use ensemblr_control::{Origin, Reply};
use ensemblr_core::SessionId;

use crate::shared::Shared;

/// The waits, the interjections, the questionnaires.
#[derive(Debug, Default)]
pub(crate) struct Conversations {}

/// Runs a conversation op. Step 0: none is built.
pub(crate) async fn run(shared: &Arc<Shared>, origin: &Origin, args: Args) -> Reply {
    let _ = shared;
    std::future::ready(()).await;
    super::unavailable(origin, ensemblr_control::OpArgs::Conversation(args).op())
}

/// Completes when the user writes to `session` while a blocking op of its
/// waits, or at once when a message was armed before the wait (phase 12's
/// §3.10): every blocking op, A's included, ends early on it with
/// `interrupted: "user-message"`. Step 0: never.
pub(crate) async fn interjected(shared: &Shared, session: SessionId) {
    let _ = (shared, session);
    std::future::pending::<()>().await;
}
