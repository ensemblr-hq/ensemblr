//! The lease's local rows: the messages sent while another Machine held a
//! Workspace (`parked_messages`, in order; departure 6), sent once this
//! Machine holds it, and whether this Machine holds each Workspace's lease
//! and under which number (`workspace_sync`'s `lease_held` and
//! `lease_number`), so a restart claims it again.

use std::sync::Arc;

use ensemblr_core::followup::SendHow;
use ensemblr_core::message::Message;
use ensemblr_core::{SessionId, WorkspaceId};
use ensemblr_protocol::Request;
use rusqlite::{Connection, params};

use crate::shared::Shared;
use crate::store::StoreError;

/// A message that waits for its Workspace's lease.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Parked {
    /// Its place in the Workspace's line.
    pub(crate) position: i64,
    /// Its Session.
    pub(crate) session: SessionId,
    /// It.
    pub(crate) message: Message,
}

/// Parks `message` for `session` at the end of `workspace`'s line.
pub(crate) fn park(
    shared: &Shared,
    workspace: WorkspaceId,
    session: SessionId,
    message: &Message,
) -> Result<(), StoreError> {
    let text =
        serde_json::to_string(message).map_err(|error| StoreError::Encode(error.to_string()))?;
    let at = chrono::Utc::now().timestamp_millis();
    shared.state.store().local(|sql| {
        sql.execute(
            "INSERT INTO parked_messages (workspace, position, session, message, parked_at)
             SELECT ?1, coalesce(max(position), 0) + 1, ?2, ?3, ?4
             FROM parked_messages WHERE workspace = ?1",
            params![workspace.to_string(), session.to_string(), text, at],
        )?;
        Ok(())
    })
}

/// How many messages wait for each Workspace's lease.
pub(crate) fn counts(shared: &Shared) -> Vec<(WorkspaceId, u32)> {
    let read = shared.state.store().read(|connection| {
        let mut statement = connection
            .prepare_cached("SELECT workspace, count(*) FROM parked_messages GROUP BY workspace")?;
        let rows = statement.query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, u32>(1)?))
        })?;
        let mut counts = Vec::new();
        for row in rows {
            let (workspace, count) = row?;
            if let Ok(workspace) = workspace.parse() {
                counts.push((workspace, count));
            }
        }
        Ok(counts)
    });
    read.unwrap_or_else(|error| {
        tracing::error!(%error, "couldn't count the parked messages");
        Vec::new()
    })
}

/// `workspace`'s parked messages, in order.
fn line(connection: &Connection, workspace: WorkspaceId) -> Result<Vec<Parked>, StoreError> {
    let mut statement = connection.prepare_cached(
        "SELECT position, session, message FROM parked_messages
         WHERE workspace = ?1 ORDER BY position",
    )?;
    let rows = statement.query_map([workspace.to_string()], |row| {
        Ok((
            row.get::<_, i64>(0)?,
            row.get::<_, String>(1)?,
            row.get::<_, String>(2)?,
        ))
    })?;
    let mut parked = Vec::new();
    for row in rows {
        let (position, session, message) = row?;
        let (Ok(session), Ok(message)) = (session.parse(), serde_json::from_str(&message)) else {
            tracing::warn!(%workspace, position, "skipping an unreadable parked message");
            continue;
        };
        parked.push(Parked {
            position,
            session,
            message,
        });
    }
    Ok(parked)
}

/// Removes the parked message at `position` in `workspace`'s line.
fn unpark(shared: &Shared, workspace: WorkspaceId, position: i64) -> Result<(), StoreError> {
    shared.state.store().local(|sql| {
        sql.execute(
            "DELETE FROM parked_messages WHERE workspace = ?1 AND position = ?2",
            params![workspace.to_string(), position],
        )?;
        Ok(())
    })
}

/// Drops every message parked for `workspace`: how many.
pub(crate) fn drop_all(shared: &Shared, workspace: WorkspaceId) -> usize {
    let mut dropped = 0;
    let removed = shared.state.store().local(|sql| {
        dropped = sql.execute(
            "DELETE FROM parked_messages WHERE workspace = ?1",
            [workspace.to_string()],
        )?;
        Ok(())
    });
    if let Err(error) = removed {
        tracing::error!(%error, %workspace, "couldn't drop the parked messages");
    }
    dropped
}

/// Sends `workspace`'s parked messages in order, each into its Session's
/// queue behind the one before. One the Session refuses stays parked.
pub(crate) async fn replay(shared: &Arc<Shared>, workspace: WorkspaceId) {
    let parked = match shared
        .state
        .store()
        .read(|connection| line(connection, workspace))
    {
        Ok(parked) => parked,
        Err(error) => {
            tracing::error!(%error, %workspace, "couldn't read the parked messages");
            return;
        }
    };
    for Parked {
        position,
        session,
        message,
    } in parked
    {
        let request = Request::SendMessage {
            prompt_id: None,
            session,
            message,
            how: SendHow::Queue,
        };
        match crate::sessions::handle(shared, request).await {
            Ok(_) => {
                if let Err(error) = unpark(shared, workspace, position) {
                    tracing::error!(%error, %workspace, "couldn't unpark a sent message");
                }
            }
            Err(failure) => {
                tracing::warn!(?failure, %workspace, %session, "a parked message stays parked");
            }
        }
    }
}

/// The Workspaces whose lease this Machine held, with its number.
pub(crate) fn held(shared: &Shared) -> Vec<(WorkspaceId, u64)> {
    let read = shared.state.store().read(|connection| {
        let mut statement = connection.prepare_cached(
            "SELECT workspace, lease_number FROM workspace_sync
             WHERE lease_held = 1 AND lease_number IS NOT NULL",
        )?;
        let rows = statement.query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?))
        })?;
        let mut held = Vec::new();
        for row in rows {
            let (workspace, lease) = row?;
            if let (Ok(workspace), Ok(lease)) = (workspace.parse(), u64::try_from(lease)) {
                held.push((workspace, lease));
            }
        }
        Ok(held)
    });
    read.unwrap_or_else(|error| {
        tracing::error!(%error, "couldn't read the leases held");
        Vec::new()
    })
}

/// Notes whether this Machine holds `workspace`'s lease, under `lease`.
pub(crate) fn set_held(shared: &Shared, workspace: WorkspaceId, lease: Option<u64>) {
    let number = lease.and_then(|lease| i64::try_from(lease).ok());
    let written = shared.state.store().local(|sql| {
        sql.execute(
            "INSERT INTO workspace_sync (workspace, lease_held, lease_number) VALUES (?1, ?2, ?3)
             ON CONFLICT (workspace) DO UPDATE SET lease_held = ?2, lease_number = ?3",
            params![workspace.to_string(), i64::from(number.is_some()), number],
        )?;
        Ok(())
    });
    if let Err(error) = written {
        tracing::error!(%error, %workspace, "couldn't note the lease");
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;
    use std::sync::Arc;

    use ensemblr_core::message::Message;
    use ensemblr_core::paths::Places;
    use ensemblr_core::{SessionId, WorkspaceId};

    use super::{counts, drop_all, held, line, park, set_held};
    use crate::config::Config;
    use crate::shared::Shared;

    fn open(top: &Path) -> Arc<Shared> {
        Shared::open(Config {
            harnesses: false,
            ..Config::new(Places::under(&top.join("dirs")))
        })
        .unwrap()
    }

    fn message(text: &str) -> Message {
        Message {
            text: text.to_owned(),
            tokens: Vec::new(),
            tray: Vec::new(),
        }
    }

    #[tokio::test]
    async fn parked_messages_keep_their_order_per_workspace_until_dropped() {
        let top = tempfile::tempdir().unwrap();
        let shared = open(top.path());
        let workspace = WorkspaceId::from_uuid(uuid::Uuid::from_u128(1));
        let other = WorkspaceId::from_uuid(uuid::Uuid::from_u128(2));
        let session = SessionId::from_uuid(uuid::Uuid::from_u128(3));

        for text in ["first", "second"] {
            park(&shared, workspace, session, &message(text)).unwrap();
        }
        park(&shared, other, session, &message("elsewhere")).unwrap();

        let line = shared
            .state
            .store()
            .read(|connection| line(connection, workspace))
            .unwrap();
        let texts: Vec<_> = line
            .iter()
            .map(|parked| parked.message.text.as_str())
            .collect();
        assert_eq!(texts, ["first", "second"]);
        let mut counted = counts(&shared);
        counted.sort_unstable();
        assert_eq!(counted, [(workspace, 2), (other, 1)]);

        assert_eq!(drop_all(&shared, workspace), 2);
        assert_eq!(counts(&shared), [(other, 1)]);
        shared.close();
    }

    #[tokio::test]
    async fn a_held_lease_is_noted_with_its_number_until_let_go() {
        let top = tempfile::tempdir().unwrap();
        let shared = open(top.path());
        let workspace = WorkspaceId::from_uuid(uuid::Uuid::from_u128(1));

        set_held(&shared, workspace, Some(7));
        assert_eq!(held(&shared), [(workspace, 7)]);
        set_held(&shared, workspace, None);
        assert_eq!(held(&shared), []);
        shared.close();
    }
}
