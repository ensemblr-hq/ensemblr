//! A Session's follow-up queue (spec 8): what the user sent while a turn
//! ran under Queue, and Steers the Harness couldn't take. It lives in
//! `queued_messages`, one row per message in order, so it outlives a
//! restart; the actor starts one row per turn that ends. A stop, a failed
//! send, a crash and a restart hold (park) the whole queue until
//! `ResumeQueue`; `EditQueue` replaces it whole.

use std::sync::Arc;

use ensemblr_core::SessionId;
use ensemblr_protocol::{Failure, QueuedMessage, Response};
use rusqlite::{Connection, OptionalExtension, params};

use super::actor::Command;
use crate::hub::sessions::SessionFeed;
use crate::shared::Shared;
use crate::workspaces;

/// `session`'s queue, in order.
fn read(sql: &Connection, session: SessionId) -> rusqlite::Result<Vec<QueuedMessage>> {
    let mut select = sql.prepare_cached(
        "SELECT text, parked FROM queued_messages WHERE session = ?1 ORDER BY position",
    )?;
    select
        .query_map([session.to_string()], |row| {
            Ok(QueuedMessage {
                text: row.get(0)?,
                parked: row.get::<_, i64>(1)? != 0,
            })
        })?
        .collect()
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

/// Puts `text` at the end of `session`'s queue, held if the queue is.
pub(super) fn push(shared: &Shared, session: SessionId, text: &str) -> Result<(), Failure> {
    shared
        .state
        .store()
        .local(|sql| {
            sql.execute(
                "INSERT INTO queued_messages (session, position, text, parked)
                 SELECT ?1, COALESCE(MAX(position), 0) + 1, ?2, COALESCE(MAX(parked), 0)
                 FROM queued_messages WHERE session = ?1",
                params![session.to_string(), text],
            )?;
            Ok(())
        })
        .map_err(|error| workspaces::internal(&error))
}

/// Takes the first message of `session`'s queue, unless the queue is held.
pub(super) fn take_next(shared: &Shared, session: SessionId) -> Result<Option<String>, Failure> {
    let mut taken = None;
    shared
        .state
        .store()
        .local(|sql| {
            let first: Option<(i64, String)> = sql
                .query_row(
                    "SELECT position, text FROM queued_messages
                     WHERE session = ?1 AND parked = 0 ORDER BY position LIMIT 1",
                    [session.to_string()],
                    |row| Ok((row.get(0)?, row.get(1)?)),
                )
                .optional()?;
            if let Some((position, text)) = first {
                sql.execute(
                    "DELETE FROM queued_messages WHERE session = ?1 AND position = ?2",
                    params![session.to_string(), position],
                )?;
                taken = Some(text);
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

/// `EditQueue`: `queue` replaces the Session's, held as it was.
pub(super) fn edit(
    shared: &Arc<Shared>,
    session: SessionId,
    queue: &[String],
) -> Result<Response, Failure> {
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
                "INSERT INTO queued_messages (session, position, text, parked)
                 VALUES (?1, ?2, ?3, ?4)",
            )?;
            for (position, text) in (1_i64..).zip(queue) {
                insert.execute(params![id, position, text, parked])?;
            }
            Ok(())
        })
        .map_err(|error| workspaces::internal(&error))?;
    publish(shared, &feed);
    Ok(Response::Done)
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
