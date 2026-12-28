//! Takes of queued messages back for editing (ADR 0294): who has a message
//! the queue let go, from the queue, the recorded prompts and the takes the
//! daemon remembers, so no client has to work it out from a view. The takes
//! are in memory alone: after a restart, one nobody else can account for is
//! `Taken::Unknown`, and its client still holds its own copy.

use std::collections::{HashMap, VecDeque};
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

/// The most taken messages a Session remembers: many more than the answers
/// that can be lost at once, and few enough that they weigh little.
const REMEMBERED: usize = 32;

/// A Session's takes: who got each message, for as long as the daemon runs,
/// and the latest messages themselves, oldest first.
#[derive(Debug, Default)]
pub(crate) struct Takes {
    /// The take that got each message.
    winners: HashMap<PromptId, TakeId>,
    /// The messages of the latest [`REMEMBERED`] takes.
    messages: VecDeque<(PromptId, Message)>,
}

impl Takes {
    /// The message `take` got when it asked for `prompt_id`, if it did and it
    /// is still remembered.
    fn got(&self, prompt_id: PromptId, take: TakeId) -> Option<Message> {
        if self.winners.get(&prompt_id) != Some(&take) {
            return None;
        }
        self.messages
            .iter()
            .find(|(prompt, _)| *prompt == prompt_id)
            .map(|(_, message)| message.clone())
    }

    /// Whether any take got `prompt_id`.
    pub(super) fn any(&self, prompt_id: PromptId) -> bool {
        self.winners.contains_key(&prompt_id)
    }

    /// Whether a take other than `take` got `prompt_id`.
    fn another(&self, prompt_id: PromptId, take: TakeId) -> bool {
        self.winners
            .get(&prompt_id)
            .is_some_and(|winner| *winner != take)
    }

    /// Remembers that `take` got `message`, queued as `prompt_id`, and
    /// forgets the oldest message past [`REMEMBERED`], but not who got it.
    fn remember(&mut self, prompt_id: PromptId, take: TakeId, message: Message) {
        if self.messages.len() == REMEMBERED {
            self.messages.pop_front();
        }
        self.winners.insert(prompt_id, take);
        self.messages.push_back((prompt_id, message));
    }
}

/// What the store says of a message asked for.
enum Found {
    /// It was in the queue, and has just left it.
    Row(Message),
    /// It is in the queue, and stays there.
    Kept,
    /// The timeline has it.
    Recorded,
    /// Neither has it.
    Nothing,
}

/// `TakeQueued`: takes `prompt_id` out of `session`'s queue in `shared` for
/// `take`, and answers who has it. A closed Session answers the same, except
/// that nothing leaves its queue any more.
///
/// # Errors
///
/// [`Failure::TurnRunning`] while the message is being delivered from the
/// queue, [`Failure::SessionClosed`] while a closed Session's queue has it, an
/// unknown Session, or a store failure. A refused take left the queue as it
/// was.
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
    let found = shared
        .state
        .store()
        .local(|sql| find(sql, session, prompt_id, (*claimed, open.is_ok())))
        .map_err(|error| workspaces::internal(&error))?;
    let taken = match found {
        Found::Kept => return Err(open.err().unwrap_or(Failure::TurnRunning)),
        Found::Row(message) => {
            earlier.remember(prompt_id, take, message.clone());
            followup::drop_claims(shared, session, [prompt_id]);
            Taken::You { message }
        }
        Found::Recorded => Taken::Session,
        Found::Nothing if earlier.another(prompt_id, take) => Taken::Another,
        Found::Nothing => Taken::Unknown,
    };
    drop(earlier);
    drop(claimed);
    followup::publish(shared, &feed);
    Ok(Response::TakenQueued { taken })
}

/// Looks for `prompt_id` in `session`'s queue and timeline, in the caller's
/// transaction, and takes its row out unless the queue is `claimed` by a
/// sender, the Session isn't `open`, or the timeline has it already.
fn find(
    sql: &Connection,
    session: SessionId,
    prompt_id: PromptId,
    (claimed, open): (bool, bool),
) -> Result<Found, StoreError> {
    if claimed && followup::row(sql, session, prompt_id, false)?.is_some() {
        return Ok(Found::Kept);
    }
    if followup::recorded_row(sql, &session.to_string(), prompt_id)? {
        return Ok(Found::Recorded);
    }
    Ok(match followup::row(sql, session, prompt_id, open)? {
        Some(message) if open => Found::Row(message),
        Some(_) => Found::Kept,
        None => Found::Nothing,
    })
}
