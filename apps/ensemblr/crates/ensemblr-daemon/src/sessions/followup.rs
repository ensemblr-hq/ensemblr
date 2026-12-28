//! A Session's follow-up queue (spec 8): what the user sent while a turn
//! ran under Queue, and Steers the Harness couldn't take. It lives in
//! `queued_messages`, one row per message in order, so it outlives a
//! restart; the actor starts one row per turn that ends. A stop, a failed
//! send, a crash and a restart hold (park) the whole queue until
//! `ResumeQueue`; `EditQueue` replaces it with what is still queued, and
//! `SendQueued` sends one message of it now. A row keeps its message's
//! text in `text` and the whole message, attachments included, as JSON in
//! `message` (phase 8), with the prompt id its client picked (r12), or the
//! daemon did for a message sent without one, beside the message's
//! fields; a phase 6 row has only its text.

use std::sync::Arc;

use ensemblr_core::SessionId;
use ensemblr_core::message::{Message, PromptId};
use ensemblr_protocol::{Failure, QueuedMessage, Response};
use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};

use super::actor::Command;
use crate::hub::sessions::SessionFeed;
use crate::shared::Shared;
use crate::store::{Store, StoreError};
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

/// A prompt id the daemon picks for a message queued without one, so a
/// client can name every queued message (`EditQueue`'s `base`,
/// `SendQueued`).
fn named(prompt_id: Option<PromptId>) -> PromptId {
    prompt_id.unwrap_or_else(|| PromptId::from_uuid(uuid::Uuid::now_v7()))
}

/// Puts `message`, sent as `prompt_id`, at the end of `session`'s queue,
/// held if the queue is.
pub(super) fn push(
    shared: &Shared,
    session: SessionId,
    message: &Message,
    prompt_id: Option<PromptId>,
) -> Result<(), Failure> {
    let json = json_of(message, Some(named(prompt_id)))?;
    shared
        .state
        .store()
        .local(|sql| insert(sql, session, &message.text, &json))
        .map_err(|error| workspaces::internal(&error))
}

/// Moves the prepared Steer at `seq` into `session`'s queue with its text and ID.
pub(super) fn queue_refused_steer(
    shared: &Shared,
    session: SessionId,
    seq: u64,
    message: &Message,
    prompt_id: Option<PromptId>,
) -> Result<(), Failure> {
    let json = json_of(message, Some(named(prompt_id)))?;
    shared
        .state
        .store()
        .forget_unsent_prompt(session, seq, |sql| {
            insert(sql, session, &message.text, &json)
        })
        .map_err(|error| workspaces::internal(&error))
}

/// Appends an encoded message to the end of `session`'s queue in this transaction.
fn insert(sql: &Connection, session: SessionId, text: &str, json: &str) -> Result<(), StoreError> {
    sql.execute(
        "INSERT INTO queued_messages (session, position, text, message, parked)
         SELECT ?1, COALESCE(MAX(position), 0) + 1, ?2, ?3, COALESCE(MAX(parked), 0)
         FROM queued_messages WHERE session = ?1",
        params![session.to_string(), text, json],
    )?;
    Ok(())
}

/// Gives the legacy rows of `session` stable ids before they can be sent.
pub(super) fn name_legacy(shared: &Shared, session: SessionId) -> Result<(), Failure> {
    let mut store = shared.state.store();
    let rows = store
        .read(|sql| {
            let mut select = sql.prepare_cached(
                "SELECT position, text, message FROM queued_messages WHERE session = ?1",
            )?;
            let rows = select.query_map([session.to_string()], |row| {
                let (message, id) = message_of(row.get(1)?, row.get(2)?);
                Ok((row.get::<_, i64>(0)?, message, id))
            })?;
            Ok(rows.collect::<Result<Vec<_>, _>>()?)
        })
        .map_err(|error| workspaces::internal(&error))?;
    let unnamed = rows
        .into_iter()
        .filter(|(_, _, id)| id.is_none())
        .map(|(position, message, _)| {
            json_of(&message, Some(named(None))).map(|json| (position, json))
        })
        .collect::<Result<Vec<_>, _>>()?;
    if unnamed.is_empty() {
        return Ok(());
    }
    store
        .local(|sql| {
            for (position, json) in unnamed {
                sql.execute(
                    "UPDATE queued_messages SET message = ?3 WHERE session = ?1 AND position = ?2",
                    params![session.to_string(), position, json],
                )?;
            }
            Ok(())
        })
        .map_err(|error| workspaces::internal(&error))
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

/// Parks the queues and removes prompts already recorded before the last stop.
pub(crate) fn recover_queues(store: &mut Store) -> Result<(), StoreError> {
    store.local(|sql| {
        sql.execute(
            "DELETE FROM queued_messages AS queued WHERE EXISTS (
             SELECT 1 FROM timeline WHERE session = queued.session AND kind = 'user_prompt'
             AND CASE WHEN json_valid(body) THEN json_extract(body, '$.kind.prompt_id') END
                 = CASE WHEN json_valid(queued.message) THEN json_extract(queued.message, '$.prompt_id') END)",
            [],
        )?;
        sql.execute("UPDATE queued_messages SET parked = 1", [])?;
        Ok(())
    })
}

/// Drops the Concierge claims of `session`'s `removed` rows (ADR 0256).
fn drop_claims(shared: &Shared, session: SessionId, removed: impl IntoIterator<Item = PromptId>) {
    for prompt_id in removed {
        shared.control.bridge.started.release(session, prompt_id);
    }
}

/// Drops `session`'s queue and its rows' claims; how many messages went
/// with it.
pub(super) fn clear(shared: &Shared, session: SessionId) -> Result<u32, Failure> {
    let mut dropped = 0;
    let mut removed = Vec::new();
    shared
        .state
        .store()
        .local(|sql| {
            removed = read(sql, session)?;
            dropped = sql.execute(
                "DELETE FROM queued_messages WHERE session = ?1",
                [session.to_string()],
            )?;
            Ok(())
        })
        .map_err(|error| workspaces::internal(&error))?;
    drop_claims(
        shared,
        session,
        removed.into_iter().filter_map(|row| row.prompt_id),
    );
    Ok(u32::try_from(dropped).unwrap_or(u32::MAX))
}

/// `EditQueue`: `queue` replaces the queue of `session`, held as it was, but only
/// with what is still queued. A message the client names by `prompt_ids` and the
/// timeline already records is refused. One it names and the queue has is an
/// edit, which keeps the id. A message with no id is new, or the first one equal
/// to it in order keeps its own, so a reordered queue still pairs with the
/// prompts its client shows. `base` holds the ids of the queue the client edited:
/// a message queued since under another id stays, after the client's. It reads
/// and replaces in one transaction, so a turn that ends meanwhile can't take a
/// message the edit then puts back. Publishes the new queue to the Session's
/// feed, found through `shared`, and returns [`Response::Done`].
///
/// # Errors
///
/// A message that doesn't pass the check, `prompt_ids` of another length than
/// `queue` or naming a recorded message, [`Failure::TurnRunning`] while a turn
/// has claimed the queue, a Session with no open feed, or a store failure.
pub(super) fn edit(
    shared: &Arc<Shared>,
    session: SessionId,
    (queue, prompt_ids): (&[Message], &[Option<PromptId>]),
    base: &[PromptId],
) -> Result<Response, Failure> {
    for message in queue {
        super::open::checked(message)?;
    }
    if !prompt_ids.is_empty() && prompt_ids.len() != queue.len() {
        return Err(Failure::InvalidRequest {
            field: "prompt_ids".to_owned(),
        });
    }
    let feed = super::open_feed(shared, session)?;
    let claimed = feed
        .queue_claimed
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if *claimed {
        return Err(Failure::TurnRunning);
    }
    let mut removed = Vec::new();
    let replaced = shared
        .state
        .store()
        .local(|sql| {
            let id = session.to_string();
            let before = read(sql, session)?;
            for prompt_id in before.iter().filter_map(|row| row.prompt_id) {
                if recorded_row(sql, &id, prompt_id)? {
                    return Ok(false);
                }
            }
            removed = before.iter().filter_map(|row| row.prompt_id).collect();
            let kept = edited(before, (queue, prompt_ids), base);
            removed.retain(|id| !kept.iter().any(|(_, kept)| *kept == Some(*id)));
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
            for (position, (message, prompt_id)) in (1_i64..).zip(&kept) {
                let json = serde_json::to_string(&Stored {
                    message: message.clone(),
                    prompt_id: Some(named(*prompt_id)),
                })
                .map_err(|error| StoreError::Encode(error.to_string()))?;
                insert.execute(params![id, position, message.text, json, parked])?;
            }
            Ok(true)
        })
        .map_err(|error| workspaces::internal(&error))?;
    if !replaced {
        return Err(Failure::InvalidRequest {
            field: "prompt_ids".into(),
        });
    }
    drop_claims(shared, session, removed);
    drop(claimed);
    publish(shared, &feed);
    Ok(Response::Done)
}

/// What the queue becomes: `queue` against the part of `before`, what is
/// queued now, that the client saw (the ids in `base`, and any row without
/// one), then the rest of `before`, queued since, in its order. Returns the
/// messages with their prompt ids.
fn edited(
    before: Vec<QueuedMessage>,
    (queue, prompt_ids): (&[Message], &[Option<PromptId>]),
    base: &[PromptId],
) -> Vec<(Message, Option<PromptId>)> {
    let (seen, since): (Vec<_>, Vec<_>) = before
        .into_iter()
        .partition(|queued| queued.prompt_id.is_none_or(|id| base.contains(&id)));
    reconciled(&seen, queue, prompt_ids)
        .into_iter()
        .chain(
            since
                .into_iter()
                .map(|queued| (queued.message, queued.prompt_id)),
        )
        .collect()
}

/// What `queue` becomes against `before`, what is queued now: each message
/// with its prompt id, and none whose named id isn't in `before` any more.
fn reconciled(
    before: &[QueuedMessage],
    queue: &[Message],
    prompt_ids: &[Option<PromptId>],
) -> Vec<(Message, Option<PromptId>)> {
    let mut left: Vec<Option<&QueuedMessage>> = before.iter().map(Some).collect();
    let mut take = |matches: &dyn Fn(&QueuedMessage) -> bool| {
        left.iter_mut()
            .find(|slot| slot.is_some_and(matches))
            .and_then(Option::take)
    };
    let named = |index: usize| prompt_ids.get(index).copied().flatten();
    // The ids the client names first, so an unnamed message equal to one
    // can't take its row.
    let mut kept: Vec<Option<(Message, Option<PromptId>)>> = queue
        .iter()
        .enumerate()
        .map(|(index, message)| {
            let id = named(index)?;
            take(&|queued| queued.prompt_id == Some(id)).map(|_| (message.clone(), Some(id)))
        })
        .collect();
    for (index, (message, slot)) in queue.iter().zip(&mut kept).enumerate() {
        if named(index).is_none() {
            let id = take(&|queued| queued.message == *message).and_then(|queued| queued.prompt_id);
            *slot = Some((message.clone(), id));
        }
    }
    kept.into_iter().flatten().collect()
}

/// Takes `prompt_id` back from `session` in `shared`, publishing its removal.
///
/// # Errors
/// Refuses a claimed queue, an unknown Session, or a store failure.
pub(super) fn take_for_edit(
    shared: &Arc<Shared>,
    session: SessionId,
    prompt_id: PromptId,
) -> Result<Response, Failure> {
    let feed = super::open_feed(shared, session)?;
    let claimed = feed
        .queue_claimed
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if *claimed {
        return Err(Failure::TurnRunning);
    }
    let message = if recorded(shared, session, prompt_id)? {
        None
    } else {
        queued_message(shared, session, prompt_id, true)?
    };
    if message.is_some() {
        drop_claims(shared, session, vec![prompt_id]);
    }
    drop(claimed);
    publish(shared, &feed);
    Ok(Response::TakenQueued { message })
}

/// Sends the message queued as `prompt_id` as a Steer or a new turn.
/// The actor consumes the row only after admission or recorded delivery.
pub(super) async fn send_now(
    shared: &Arc<Shared>,
    session: SessionId,
    prompt_id: PromptId,
) -> Result<Response, Failure> {
    let _feed = super::open_feed(shared, session)?;
    let Some(message) = queued_message(shared, session, prompt_id, false)? else {
        return Ok(Response::Done);
    };
    super::open::send_queued(shared, session, message, prompt_id).await
}

/// Blocks edits to this Session's queue until its sender releases the claim.
pub(super) struct QueueClaim(Arc<SessionFeed>);

impl Drop for QueueClaim {
    /// Releases the claimed prompt so the next edit can proceed.
    fn drop(&mut self) {
        *self
            .0
            .queue_claimed
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = false;
    }
}

/// Claims the current text of `prompt_id` in `feed` until its sender drops the claim.
pub(super) fn claim(
    shared: &Shared,
    feed: &Arc<SessionFeed>,
    prompt_id: PromptId,
) -> Result<Option<(Message, QueueClaim)>, Failure> {
    let mut claimed = feed
        .queue_claimed
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if *claimed {
        return Err(Failure::TurnRunning);
    }
    let Some(message) = queued_message(shared, feed.id(), prompt_id, false)? else {
        return Ok(None);
    };
    *claimed = true;
    Ok(Some((message, QueueClaim(Arc::clone(feed)))))
}

/// Reads the queued message named by `prompt_id`, optionally consuming that row.
pub(super) fn queued_message(
    shared: &Shared,
    session: SessionId,
    prompt_id: PromptId,
    consume: bool,
) -> Result<Option<Message>, Failure> {
    let mut message = None;
    shared.state.store().local(|sql| {
        let session = session.to_string();
        let mut select = sql.prepare_cached(
            "SELECT position, text, message FROM queued_messages WHERE session = ?1 ORDER BY position",
        )?;
        let rows = select.query_map([&session], |row| {
            Ok((row.get::<_, i64>(0)?, row.get(1)?, row.get(2)?))
        })?;
        for row in rows {
            let (position, text, json) = row?;
            let (queued, id) = message_of(text, json);
            if id == Some(prompt_id) {
                if consume {
                    sql.execute(
                        "DELETE FROM queued_messages WHERE session = ?1 AND position = ?2",
                        params![session, position],
                    )?;
                }
                message = Some(queued);
                break;
            }
        }
        Ok(())
    }).map_err(|error| workspaces::internal(&error))?;
    Ok(message)
}

/// Reads whether the prompt named by `prompt_id` is already durable in `session`.
pub(super) fn recorded(
    shared: &Shared,
    session: SessionId,
    prompt_id: PromptId,
) -> Result<bool, Failure> {
    shared
        .state
        .store()
        .read(|sql| Ok(recorded_row(sql, &session.to_string(), prompt_id)?))
        .map_err(|error| workspaces::internal(&error))
}

/// Checks for the durable `prompt_id` in `session` using the caller's transaction.
fn recorded_row(sql: &Connection, session: &str, prompt_id: PromptId) -> rusqlite::Result<bool> {
    sql.prepare_cached(
        "SELECT EXISTS(SELECT 1 FROM timeline WHERE session = ?1 AND kind = 'user_prompt'
         AND CASE WHEN json_valid(body) THEN json_extract(body, '$.kind.prompt_id') END = ?2)",
    )?
    .query_row(params![session, prompt_id.to_string()], |row| row.get(0))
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

    use super::{edited, reconciled};

    fn queued(text: &str, n: u128) -> QueuedMessage {
        QueuedMessage {
            message: Message::text(text),
            prompt_id: Some(id(n)),
            parked: false,
        }
    }

    fn id(n: u128) -> PromptId {
        PromptId::from_uuid(uuid::Uuid::from_u128(n))
    }

    #[test]
    fn an_edited_queue_keeps_each_messages_prompt_id() {
        let before = [queued("a", 1), queued("same", 2), queued("same", 3)];
        // Reordered, one gone, one new: equal messages keep theirs in order.
        let after = [
            Message::text("same"),
            Message::text("new"),
            Message::text("a"),
            Message::text("same"),
        ];
        let kept = reconciled(&before, &after, &[]);
        let ids: Vec<_> = kept.iter().map(|(_, id)| *id).collect();
        assert_eq!(ids, [Some(id(2)), None, Some(id(1)), Some(id(3))]);
    }

    #[test]
    fn a_stale_edit_does_not_bring_back_a_message_that_already_started() {
        // Queued [A, B]; A started, so only B is left. The client's list
        // was made before that: B edited, then A.
        let before = [queued("B", 2)];
        let stale = [Message::text("B'"), Message::text("A")];

        let kept = reconciled(&before, &stale, &[Some(id(2)), Some(id(1))]);

        assert_eq!(kept, [(Message::text("B'"), Some(id(2)))]);
    }

    #[test]
    fn an_edit_keeps_a_message_queued_after_the_client_saw_the_queue() {
        let before = vec![queued("A", 1), queued("B", 2)];

        let kept = edited(
            before,
            (&[Message::text("A'")][..], &[Some(id(1))][..]),
            &[id(1)],
        );

        assert_eq!(
            kept,
            [
                (Message::text("A'"), Some(id(1))),
                (Message::text("B"), Some(id(2)))
            ]
        );
    }
}
