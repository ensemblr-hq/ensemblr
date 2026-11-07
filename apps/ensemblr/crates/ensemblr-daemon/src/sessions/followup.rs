//! A Session's follow-up queue (spec 8): what the user sent while a turn
//! ran under Queue, and Steers the Harness couldn't take. It lives in
//! `queued_messages`, one row per message in order, so it outlives a
//! restart; the actor starts one row per turn that ends. A stop, a failed
//! send, a crash and a restart hold (park) the whole queue until
//! `ResumeQueue`; `EditQueue` replaces it whole. A row keeps its message's
//! text in `text` and the whole message, attachments included, as JSON in
//! `message` (phase 8), with the prompt id its client picked (r12) beside
//! the message's fields; a phase 6 row has only its text.

use std::sync::Arc;

use ensemblr_core::SessionId;
use ensemblr_core::message::{Message, PromptId};
use ensemblr_protocol::{Failure, QueuedMessage, Response};
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};

use super::actor::Command;
use crate::hub::sessions::SessionFeed;
use crate::shared::Shared;
use crate::workspaces;

/// `session`'s queue, in order.
fn read(sql: &Connection, session: SessionId) -> rusqlite::Result<Vec<QueuedMessage>> {
    let mut select = sql.prepare_cached(
        "SELECT text, message, parked FROM queued_messages WHERE session = ?1 ORDER BY position",
    )?;
    select
        .query_map([session.to_string()], |row| {
            let (message, prompt_id) = message_of(row.get(0)?, row.get(1)?);
            Ok(QueuedMessage {
                message,
                prompt_id,
                parked: row.get::<_, i64>(2)? != 0,
            })
        })?
        .collect()
}

/// A row's `message` column: the message's own fields, and the prompt id
/// its client picked, which a row from before r12 lacks.
#[derive(Serialize, Deserialize)]
struct Stored {
    #[serde(flatten)]
    message: Message,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    prompt_id: Option<PromptId>,
}

/// A row's message and prompt id: its JSON, or for a phase 6 row, or one
/// that doesn't read, its text alone.
fn message_of(text: String, json: Option<String>) -> (Message, Option<PromptId>) {
    json.and_then(|json| serde_json::from_str::<Stored>(&json).ok())
        .map_or_else(
            || (Message::text(text), None),
            |stored| (stored.message, stored.prompt_id),
        )
}

/// `message`, sent as `prompt_id`, as its row's `message` column holds it.
fn json_of(message: &Message, prompt_id: Option<PromptId>) -> Result<String, Failure> {
    let stored = Stored {
        message: message.clone(),
        prompt_id,
    };
    serde_json::to_string(&stored).map_err(|error| workspaces::internal(&error))
}

/// The queue to `feed`'s summary (`queued`) and detail.
pub(super) fn publish(shared: &Shared, feed: &SessionFeed) {
    let queue = shared
        .state
        .store()
        .read(|sql| Ok(read(sql, feed.id())?))
        .unwrap_or_else(|error| {
            tracing::warn!(session = %feed.id(), %error, "couldn't read a Session's queue");
            Vec::new()
        });
    let queued = u32::try_from(queue.len()).unwrap_or(u32::MAX);
    feed.update_summary(&shared.live.hub, |summary| summary.queued = queued);
    feed.update_detail(|detail| detail.queue = queue);
}

/// Puts `message`, sent as `prompt_id`, at the end of `session`'s queue,
/// held if the queue is.
pub(super) fn push(
    shared: &Shared,
    session: SessionId,
    message: &Message,
    prompt_id: Option<PromptId>,
) -> Result<(), Failure> {
    let json = json_of(message, prompt_id)?;
    shared
        .state
        .store()
        .local(|sql| {
            sql.execute(
                "INSERT INTO queued_messages (session, position, text, message, parked)
                 SELECT ?1, COALESCE(MAX(position), 0) + 1, ?2, ?3, COALESCE(MAX(parked), 0)
                 FROM queued_messages WHERE session = ?1",
                params![session.to_string(), message.text, json],
            )?;
            Ok(())
        })
        .map_err(|error| workspaces::internal(&error))
}

/// Takes the first message of `session`'s queue and its prompt id,
/// unless the queue is held.
pub(super) fn take_next(
    shared: &Shared,
    session: SessionId,
) -> Result<Option<(Message, Option<PromptId>)>, Failure> {
    let mut taken = None;
    shared
        .state
        .store()
        .local(|sql| {
            let first: Option<(i64, String, Option<String>)> = sql
                .query_row(
                    "SELECT position, text, message FROM queued_messages
                     WHERE session = ?1 AND parked = 0 ORDER BY position LIMIT 1",
                    [session.to_string()],
                    |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
                )
                .optional()?;
            if let Some((position, text, json)) = first {
                sql.execute(
                    "DELETE FROM queued_messages WHERE session = ?1 AND position = ?2",
                    params![session.to_string(), position],
                )?;
                taken = Some(message_of(text, json));
            }
            Ok(())
        })
        .map_err(|error| workspaces::internal(&error))?;
    Ok(taken)
}

/// Holds or lets go `session`'s queue, or with `None` every Session's.
pub(super) fn set_parked(
    shared: &Shared,
    session: Option<SessionId>,
    parked: bool,
) -> Result<(), Failure> {
    shared
        .state
        .store()
        .local(|sql| {
            let parked = i64::from(parked);
            match session {
                Some(session) => sql.execute(
                    "UPDATE queued_messages SET parked = ?2 WHERE session = ?1",
                    params![session.to_string(), parked],
                )?,
                None => sql.execute("UPDATE queued_messages SET parked = ?1", [parked])?,
            };
            Ok(())
        })
        .map_err(|error| workspaces::internal(&error))
}

/// Drops `session`'s queue; how many messages went with it.
pub(super) fn clear(shared: &Shared, session: SessionId) -> Result<u32, Failure> {
    let mut dropped = 0;
    shared
        .state
        .store()
        .local(|sql| {
            dropped = sql.execute(
                "DELETE FROM queued_messages WHERE session = ?1",
                [session.to_string()],
            )?;
            Ok(())
        })
        .map_err(|error| workspaces::internal(&error))?;
    Ok(u32::try_from(dropped).unwrap_or(u32::MAX))
}

/// `EditQueue`: `queue` replaces the Session's, held as it was. A message
/// that was queued already keeps its prompt id, the first one equal to it
/// in order, so a reordered or shortened queue still pairs with the
/// prompts its client shows.
pub(super) fn edit(
    shared: &Arc<Shared>,
    session: SessionId,
    queue: &[Message],
) -> Result<Response, Failure> {
    for message in queue {
        super::open::checked(message)?;
    }
    let before = shared
        .state
        .store()
        .read(|sql| Ok(read(sql, session)?))
        .map_err(|error| workspaces::internal(&error))?;
    let ids = kept_ids(&before, queue);
    let rows = queue
        .iter()
        .zip(ids)
        .map(|(message, prompt_id)| Ok((message.text.as_str(), json_of(message, prompt_id)?)))
        .collect::<Result<Vec<_>, Failure>>()?;
    let feed = super::open_feed(shared, session)?;
    shared
        .state
        .store()
        .local(|sql| {
            let id = session.to_string();
            let parked: i64 = sql.query_row(
                "SELECT COALESCE(MAX(parked), 0) FROM queued_messages WHERE session = ?1",
                [&id],
                |row| row.get(0),
            )?;
            sql.execute("DELETE FROM queued_messages WHERE session = ?1", [&id])?;
            let mut insert = sql.prepare_cached(
                "INSERT INTO queued_messages (session, position, text, message, parked)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
            )?;
            for (position, (text, json)) in (1_i64..).zip(&rows) {
                insert.execute(params![id, position, text, json, parked])?;
            }
            Ok(())
        })
        .map_err(|error| workspaces::internal(&error))?;
    publish(shared, &feed);
    Ok(Response::Done)
}

/// Each of `queue`'s prompt ids: the first message of `before` equal to it
/// and not taken yet keeps its own; a new one has none.
fn kept_ids(before: &[QueuedMessage], queue: &[Message]) -> Vec<Option<PromptId>> {
    let mut left: Vec<Option<&QueuedMessage>> = before.iter().map(Some).collect();
    queue
        .iter()
        .map(|message| {
            let slot = left
                .iter_mut()
                .find(|slot| slot.is_some_and(|queued| queued.message == *message))?;
            slot.take().and_then(|queued| queued.prompt_id)
        })
        .collect()
}

/// `ResumeQueue`: lets the queue go, and starts its first message if no
/// turn runs, starting the Session's Harness again if it must.
pub(super) async fn resume(shared: &Arc<Shared>, session: SessionId) -> Result<Response, Failure> {
    let feed = super::open_feed(shared, session)?;
    set_parked(shared, Some(session), false)?;
    publish(shared, &feed);
    if feed.detail().queue.is_empty() {
        return Ok(Response::Done);
    }
    let commands = super::open::running(shared, session).await?;
    let gone = Failure::SessionNotRunning { session };
    commands.send(Command::Drain).await.map_err(|_| gone)?;
    Ok(Response::Done)
}

#[cfg(test)]
mod tests {
    use ensemblr_core::message::{Message, PromptId};
    use ensemblr_protocol::QueuedMessage;

    use super::kept_ids;

    fn queued(text: &str, n: u128) -> QueuedMessage {
        QueuedMessage {
            message: Message::text(text),
            prompt_id: Some(PromptId::from_uuid(uuid::Uuid::from_u128(n))),
            parked: false,
        }
    }

    #[test]
    fn an_edited_queue_keeps_each_messages_prompt_id() {
        let before = [queued("a", 1), queued("same", 2), queued("same", 3)];
        let id = |n| Some(PromptId::from_uuid(uuid::Uuid::from_u128(n)));
        // Reordered, one gone, one new: equal messages keep theirs in order.
        let after = [
            Message::text("same"),
            Message::text("new"),
            Message::text("a"),
            Message::text("same"),
        ];
        assert_eq!(kept_ids(&before, &after), [id(2), None, id(1), id(3)]);
    }
}
