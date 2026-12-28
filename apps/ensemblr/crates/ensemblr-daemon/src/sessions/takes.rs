//! Takes of queued messages back for editing (ADR 0294): who has a message
//! the queue let go, from the queue, the recorded prompts and the takes the
//! daemon remembers, so no client has to work it out from a view. The takes
//! are in memory alone: after a restart, one nobody else can account for is
//! `Taken::Unknown`, and its client still holds its own copy.

use std::collections::VecDeque;
use std::sync::Arc;

use ensemblr_core::SessionId;
use ensemblr_core::message::{Message, PromptId, TakeId};
use ensemblr_protocol::{Failure, Response, Taken};
use rusqlite::Connection;

use super::followup;
use crate::shared::Shared;
use crate::state::lock;
use crate::store::StoreError;
use crate::workspaces;

/// The most takes a Session remembers: many more than the answers that can
/// be lost at once, and few enough that their messages weigh little.
const REMEMBERED: usize = 32;

/// A Session's latest takes, oldest first.
#[derive(Debug, Default)]
pub(crate) struct Takes(VecDeque<(PromptId, TakeId, Message)>);

impl Takes {
    /// The message `take` got when it asked for `prompt_id`, if it did.
    fn got(&self, prompt_id: PromptId, take: TakeId) -> Option<Message> {
        self.0
            .iter()
            .find(|(prompt, by, _)| (*prompt, *by) == (prompt_id, take))
            .map(|(_, _, message)| message.clone())
    }

    /// Whether any take got `prompt_id`.
    fn any(&self, prompt_id: PromptId) -> bool {
        self.0.iter().any(|(prompt, _, _)| *prompt == prompt_id)
    }

    /// Remembers that `take` got `message`, queued as `prompt_id`, and
    /// forgets the oldest take past [`REMEMBERED`].
    fn remember(&mut self, prompt_id: PromptId, take: TakeId, message: Message) {
        if self.0.len() == REMEMBERED {
            self.0.pop_front();
        }
        self.0.push_back((prompt_id, take, message));
    }
}

/// What the store says of a message asked for.
enum Found {
    /// It was in the queue, and has just left it.
    Row(Message),
    /// It is in the queue, which a sender has claimed.
    Claimed,
    /// The timeline has it.
    Recorded,
    /// Neither has it.
    Nothing,
}

/// `TakeQueued`: takes `prompt_id` out of `session`'s queue in `shared` for
/// `take`, and answers who has it. A take that got it before gets it again,
/// even once the Session is closed.
///
/// # Errors
///
/// [`Failure::TurnRunning`] while the message is being delivered from the
/// queue, an unknown or closed Session, or a store failure. A refused take
/// left the queue as it was.
pub(super) fn take(
    shared: &Arc<Shared>,
    session: SessionId,
    prompt_id: PromptId,
    take: TakeId,
) -> Result<Response, Failure> {
    let open = super::open_feed(shared, session);
    let feed = shared
        .live
        .hub
        .session(session)
        .ok_or(Failure::UnknownSession { session })?;
    let claimed = lock(&feed.queue_claimed);
    let mut earlier = lock(&feed.takes);
    if let Some(message) = earlier.got(prompt_id, take) {
        let taken = Taken::You { message };
        return Ok(Response::TakenQueued { taken });
    }
    open?;
    let found = shared
        .state
        .store()
        .local(|sql| find(sql, session, prompt_id, *claimed))
        .map_err(|error| workspaces::internal(&error))?;
    let taken = match found {
        Found::Claimed => return Err(Failure::TurnRunning),
        Found::Row(message) => {
            earlier.remember(prompt_id, take, message.clone());
            followup::drop_claims(shared, session, [prompt_id]);
            Taken::You { message }
        }
        Found::Recorded => Taken::Session,
        Found::Nothing if earlier.any(prompt_id) => Taken::Another,
        Found::Nothing => Taken::Unknown,
    };
    drop(earlier);
    drop(claimed);
    followup::publish(shared, &feed);
    Ok(Response::TakenQueued { taken })
}

/// Looks for `prompt_id` in `session`'s queue and timeline, in the caller's
/// transaction, and takes its row out unless the queue is `claimed` or the
/// timeline has it already.
fn find(
    sql: &Connection,
    session: SessionId,
    prompt_id: PromptId,
    claimed: bool,
) -> Result<Found, StoreError> {
    if claimed && followup::row(sql, session, prompt_id, false)?.is_some() {
        return Ok(Found::Claimed);
    }
    if followup::recorded_row(sql, &session.to_string(), prompt_id)? {
        return Ok(Found::Recorded);
    }
    Ok(followup::row(sql, session, prompt_id, true)?.map_or(Found::Nothing, Found::Row))
}
