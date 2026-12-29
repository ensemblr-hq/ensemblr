//! Machine-local reply targets; pending delivery claims are never persisted.

use ensemblr_core::SessionId;
use rusqlite::Transaction;

use super::{Root, Started};
use crate::shared::Shared;
use crate::state::lock;
use crate::store::{self, StoreError};

/// The prefix of a root Session's reply target in local settings.
const KEY: &str = "concierge_reply/";

impl Started {
    /// Restores targets from `shared` before actors start, pruning missing Sessions.
    pub(crate) fn load(&self, shared: &Shared) {
        let _ = self.state.set(std::sync::Arc::downgrade(&shared.state));
        let rows = shared.state.store().read(|sql| {
            let mut query = sql.prepare(
                "SELECT key, value FROM local_settings WHERE substr(key, 1, length(?1)) = ?1",
            )?;
            Ok(query
                .query_map([KEY], |row| {
                    Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
                })?
                .collect::<Result<Vec<_>, _>>()?)
        });
        let rows = match rows {
            Ok(rows) => rows,
            Err(error) => {
                tracing::warn!(%error, "couldn't read Concierge reply targets");
                return;
            }
        };
        let mut roots = lock(&self.roots);
        for (key, value) in rows {
            let Some(session) = key.strip_prefix(KEY).and_then(|id| id.parse().ok()) else {
                continue;
            };
            if crate::sessions::recorded(shared, session).is_err() {
                self.save(session, None);
            } else {
                match serde_json::from_str(&value) {
                    Ok(root) => {
                        roots.insert(session, root);
                    }
                    Err(error) => {
                        tracing::warn!(%session, %error, "a Concierge reply target doesn't read");
                    }
                }
            }
        }
    }

    /// Saves `root` for `session`, or clears it; memory still serves after a write failure.
    pub(super) fn save(&self, session: SessionId, root: Option<&Root>) {
        let Some(state) = self.state.get().and_then(std::sync::Weak::upgrade) else {
            return;
        };
        let saved = root
            .map(serde_json::to_string)
            .transpose()
            .map_err(|error| StoreError::Encode(error.to_string()))
            .and_then(|value| {
                state.store().local(|sql| {
                    store::put_local_setting(sql, &format!("{KEY}{session}"), value.as_deref())
                })
            });
        if let Err(error) = saved {
            tracing::warn!(%session, %error, "couldn't keep a Concierge reply target");
        }
    }

    /// Clears `sessions`' saved targets in the caller's deletion transaction `sql`.
    ///
    /// # Errors
    ///
    /// Returns a store error when any deletion fails.
    pub(crate) fn clear_saved(
        sql: &Transaction<'_>,
        sessions: &[SessionId],
    ) -> Result<(), StoreError> {
        for session in sessions {
            store::put_local_setting(sql, &format!("{KEY}{session}"), None)?;
        }
        Ok(())
    }

    /// Forgets `sessions` after their Workspace deletion committed.
    pub(crate) fn forget(&self, sessions: &[SessionId]) {
        lock(&self.roots).retain(|session, _| !sessions.contains(session));
        lock(&self.waiting).retain(|(session, _), _| !sessions.contains(session));
    }
}
