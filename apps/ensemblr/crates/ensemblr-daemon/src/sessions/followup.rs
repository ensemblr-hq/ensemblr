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
use ensemblr_core::followup::{Disposition, SendHow};
use ensemblr_core::message::{Message, PromptId};
use ensemblr_protocol::{Failure, QueuedMessage, Response};
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};

use super::actor::Command;
use crate::hub::sessions::SessionFeed;
use crate::shared::Shared;
use crate::store::StoreError;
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

/// `EditQueue`: `queue` replaces the Session's, held as it was, but only
/// with what is still queued. A message the client names by `prompt_ids`
/// and the queue no longer has already started, so it is dropped, not
/// queued again; one it names and the queue has is an edit, which keeps the
/// id. A message with no id is new, or the first one equal to it in order
/// keeps its own, so a reordered queue still pairs with the prompts its
/// client shows. With `base`, the ids of the queue the client edited, a
/// message queued since under another id stays, after the client's. It
/// reads and replaces in one transaction, so a turn that ends meanwhile
/// can't take a message the edit then puts back.
pub(super) fn edit(
    shared: &Arc<Shared>,
    session: SessionId,
    (queue, prompt_ids): (&[Message], &[Option<PromptId>]),
    base: Option<&[PromptId]>,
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
    shared
        .state
        .store()
        .local(|sql| {
            let id = session.to_string();
            let before = read(sql, session)?;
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
            let kept = edited(before, (queue, prompt_ids), base);
            for (position, (message, prompt_id)) in (1_i64..).zip(&kept) {
                let json = serde_json::to_string(&Stored {
                    message: message.clone(),
                    prompt_id: Some(named(*prompt_id)),
                })
                .map_err(|error| StoreError::Encode(error.to_string()))?;
                insert.execute(params![id, position, message.text, json, parked])?;
            }
            Ok(())
        })
        .map_err(|error| workspaces::internal(&error))?;
    publish(shared, &feed);
    Ok(Response::Done)
}

/// What the queue becomes: `queue` against the part of `before`, what is
/// queued now, that the client saw (`base`; all of it without one), then
/// the rest of `before`, queued since, in its order.
fn edited(
    before: Vec<QueuedMessage>,
    (queue, prompt_ids): (&[Message], &[Option<PromptId>]),
    base: Option<&[PromptId]>,
) -> Vec<(Message, Option<PromptId>)> {
    let (seen, since): (Vec<_>, Vec<_>) = before.into_iter().partition(|queued| {
        base.is_none_or(|base| queued.prompt_id.is_none_or(|id| base.contains(&id)))
    });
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

/// `SendQueued`: takes the message queued as `prompt_id` out of the queue
/// and sends it as a Steer, which starts a turn when none runs → `Sent`;
/// `Done` when it isn't queued any more. A send that fails before its
/// prompt is recorded puts it back, held as it was, so the message is
/// never lost; one recorded stays sent, as a queued message the actor
/// starts does. A Steer the Harness can't take goes back to its place, not
/// to the end. It runs as a task of its own, so a connection that closes
/// meanwhile can't cancel it between the take and the put-back.
pub(super) async fn send_now(
    shared: &Arc<Shared>,
    session: SessionId,
    prompt_id: PromptId,
) -> Result<Response, Failure> {
    let shared = Arc::clone(shared);
    tokio::spawn(async move { sending_now(&shared, session, prompt_id).await })
        .await
        .map_err(|error| workspaces::internal(&error))?
}

async fn sending_now(
    shared: &Arc<Shared>,
    session: SessionId,
    prompt_id: PromptId,
) -> Result<Response, Failure> {
    let feed = super::open_feed(shared, session)?;
    let Some((place, message)) = take(shared, session, prompt_id)? else {
        return Ok(Response::Done);
    };
    publish(shared, &feed);
    let how = (SendHow::Steer, Some(prompt_id));
    let sent = super::open::send(shared, session, message.clone(), how).await;
    match &sent {
        Ok(Response::Sent {
            disposition: Disposition::Queue,
        }) => {
            // The actor queued it at the end, held as the queue is.
            if let Some(((_, parked), message)) = take(shared, session, prompt_id)? {
                put_back(shared, session, (place.0, parked), &message, prompt_id)?;
                publish(shared, &feed);
            }
        }
        // The feed as it is now: a Harness started again may have a new one.
        Err(_)
            if !shared
                .live
                .hub
                .session(session)
                .is_some_and(|now| now.has_prompt(prompt_id)) =>
        {
            put_back(shared, session, place, &message, prompt_id)?;
            publish(shared, &feed);
        }
        _ => {}
    }
    sent
}

/// Where a queued message stood: its position, and whether it was held.
type Place = (i64, bool);

/// Takes the message queued as `prompt_id` out of `session`'s queue, and
/// where it stood.
fn take(
    shared: &Shared,
    session: SessionId,
    prompt_id: PromptId,
) -> Result<Option<(Place, Message)>, Failure> {
    let mut taken = None;
    shared
        .state
        .store()
        .local(|sql| {
            let mut select = sql.prepare_cached(
                "SELECT position, parked, text, message FROM queued_messages
                 WHERE session = ?1 ORDER BY position",
            )?;
            let rows = select
                .query_map([session.to_string()], |row| {
                    let place = (row.get(0)?, row.get::<_, i64>(1)? != 0);
                    Ok((place, row.get(2)?, row.get(3)?))
                })?
                .collect::<rusqlite::Result<Vec<(Place, String, Option<String>)>>>()?;
            let found = rows.into_iter().find_map(|(place, text, json)| {
                let (message, id) = message_of(text, json);
                (id == Some(prompt_id)).then_some((place, message))
            });
            if let Some(((position, _), _)) = &found {
                sql.execute(
                    "DELETE FROM queued_messages WHERE session = ?1 AND position = ?2",
                    params![session.to_string(), position],
                )?;
            }
            taken = found;
            Ok(())
        })
        .map_err(|error| workspaces::internal(&error))?;
    Ok(taken)
}

/// Puts a message [`take`] took back where it stood (`place`), held if it
/// was or the queue is now, or at the end when another took that place
/// meanwhile.
fn put_back(
    shared: &Shared,
    session: SessionId,
    place: Place,
    message: &Message,
    prompt_id: PromptId,
) -> Result<(), Failure> {
    let json = json_of(message, Some(prompt_id))?;
    let mut placed = 0;
    shared
        .state
        .store()
        .local(|sql| {
            placed = reinsert(sql, session, place, &message.text, &json)?;
            Ok(())
        })
        .map_err(|error| workspaces::internal(&error))?;
    if placed == 0 {
        push(shared, session, message, Some(prompt_id))?;
    }
    Ok(())
}

/// [`put_back`]'s row: at `position` unless that is taken, held if
/// `parked` or the rest of the queue is; how many rows went in.
fn reinsert(
    sql: &Connection,
    session: SessionId,
    (position, parked): Place,
    text: &str,
    json: &str,
) -> rusqlite::Result<usize> {
    sql.execute(
        "INSERT OR IGNORE INTO queued_messages (session, position, text, message, parked)
         SELECT ?1, ?2, ?3, ?4, MAX(?5, COALESCE(MAX(parked), 0))
         FROM queued_messages WHERE session = ?1",
        params![session.to_string(), position, text, json, i64::from(parked)],
    )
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

    use super::{edited, read, reconciled, reinsert};
    use crate::store::Store;

    #[test]
    fn a_message_put_back_stays_held_even_in_a_queue_it_emptied() {
        let directory = tempfile::tempdir().unwrap();
        let mut store = Store::open(&directory.path().join("store.sqlite3")).unwrap();
        let session = "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d70".parse().unwrap();

        let queue = store
            .local(|sql| {
                // Send now took the only message, held; its send failed.
                assert_eq!(reinsert(sql, session, (1, true), "b", "{}")?, 1);
                // One that wasn't held goes back into a held queue held.
                assert_eq!(reinsert(sql, session, (2, false), "c", "{}")?, 1);
                // A place taken meanwhile isn't overwritten.
                assert_eq!(reinsert(sql, session, (2, false), "d", "{}")?, 0);
                Ok(read(sql, session)?)
            })
            .unwrap();

        let held: Vec<_> = queue
            .iter()
            .map(|q| (q.message.text.as_str(), q.parked))
            .collect();
        assert_eq!(held, [("b", true), ("c", true)]);
    }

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
        // The client saw [A] and edits it; B was queued meanwhile.
        let before = vec![queued("A", 1), queued("B", 2)];

        let kept = edited(
            before,
            (&[Message::text("A'")][..], &[Some(id(1))][..]),
            Some(&[id(1)][..]),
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
