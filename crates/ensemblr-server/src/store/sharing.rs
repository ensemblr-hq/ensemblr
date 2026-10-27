//! Membership derived from the Task log, and its read-only access checks.

use ensemblr_base::{AccountId, EmailAddress, MachineId};
use ensemblr_event::BlobHash;
use ensemblr_sync::wire::{AccountInfo, App};
use rusqlite::{Connection, OptionalExtension as _, params};
use uuid::Uuid;

use super::{Store, StoreError, parse_email, parse_id};

/// The live Accounts of a shared Task, including its owner.
pub(super) fn task_accounts(
    connection: &Connection,
    task: Uuid,
) -> Result<Vec<AccountId>, StoreError> {
    let mut statement = connection.prepare(
        "SELECT owner FROM shared_tasks WHERE task = ?1
         UNION ALL SELECT account FROM collaborators WHERE task = ?1 AND removed IS NULL",
    )?;
    statement
        .query_map([task.to_string()], |row| row.get::<_, String>(0))?
        .collect::<Result<Vec<_>, _>>()?
        .iter()
        .map(|id| parse_id(id))
        .collect()
}

/// The Account whose lease a claim by `account` on `task` uses: the
/// owner's, for a Task `account` shares now, else its own (ADR 0086).
pub(super) fn owner_for(
    connection: &Connection,
    account: AccountId,
    task: Uuid,
) -> Result<AccountId, StoreError> {
    let found: Option<String> = connection.query_row(
        "SELECT owner FROM shared_tasks WHERE task = ?1 AND
         (owner = ?2 OR EXISTS (SELECT 1 FROM collaborators WHERE task = ?1 AND account = ?2 AND removed IS NULL))",
        [task.to_string(), account.to_string()], |row| row.get(0),
    ).optional()?;
    found.map_or(Ok(account), |id| parse_id(&id))
}

/// The Machines running `app` other than `except` of the Accounts that
/// share `task` now.
fn machines_sharing(
    connection: &Connection,
    task: Uuid,
    except: MachineId,
    app: App,
) -> Result<Vec<MachineId>, StoreError> {
    let mut statement = connection.prepare(
        "SELECT id FROM machines WHERE id <> ?2 AND app = ?3 AND account IN (
            SELECT owner FROM shared_tasks WHERE task = ?1
            UNION SELECT account FROM collaborators WHERE task = ?1 AND removed IS NULL)",
    )?;
    statement
        .query_map(
            params![task.to_string(), except.to_string(), app.as_str()],
            |row| row.get::<_, String>(0),
        )?
        .collect::<Result<Vec<_>, _>>()?
        .iter()
        .map(|id| parse_id(id))
        .collect()
}

impl Store {
    pub(crate) fn find_account(
        &self,
        email: &EmailAddress,
    ) -> Result<Option<AccountInfo>, StoreError> {
        self.account_where("email", email.as_str())
    }

    pub(crate) fn account_by_id(&self, id: AccountId) -> Result<Option<AccountInfo>, StoreError> {
        self.account_where("id", &id.to_string())
    }

    /// The Account whose `column`, `email` or `id`, is `value`.
    fn account_where(&self, column: &str, value: &str) -> Result<Option<AccountInfo>, StoreError> {
        let connection = self.lock();
        let found: Option<(String, String, Option<String>)> = connection
            .query_row(
                &format!("SELECT id, email, public_key FROM accounts WHERE {column} = ?1"),
                [value],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .optional()?;
        found
            .map(|(id, email, public_key)| {
                Ok(AccountInfo {
                    id: parse_id(&id)?,
                    email: parse_email(&email)?,
                    public_key,
                })
            })
            .transpose()
    }

    pub(crate) fn task_machines(
        &self,
        task: Uuid,
        except: MachineId,
        app: App,
    ) -> Result<Vec<MachineId>, StoreError> {
        machines_sharing(&self.lock(), task, except, app)
    }

    /// The Machines running `app` other than `except` of the Accounts that
    /// share `task`, if `account` is one of them: a turn of anyone else's
    /// is no news to them, nor theirs to anyone else.
    pub(crate) fn turn_machines(
        &self,
        task: Uuid,
        account: AccountId,
        except: MachineId,
        app: App,
    ) -> Result<Option<Vec<MachineId>>, StoreError> {
        let connection = self.lock();
        if !task_accounts(&connection, task)?.contains(&account) {
            return Ok(None);
        }
        machines_sharing(&connection, task, except, app).map(Some)
    }

    /// The Machines running `app` of the other Accounts that share `task`,
    /// if `account` is one of them.
    pub(crate) fn other_task_machines(
        &self,
        task: Uuid,
        account: AccountId,
        app: App,
    ) -> Result<Option<Vec<MachineId>>, StoreError> {
        let connection = self.lock();
        if !task_accounts(&connection, task)?.contains(&account) {
            return Ok(None);
        }
        let mut statement = connection.prepare(
            "SELECT id FROM machines WHERE account <> ?2 AND app = ?3 AND account IN (
                SELECT owner FROM shared_tasks WHERE task = ?1
                UNION SELECT account FROM collaborators WHERE task = ?1 AND removed IS NULL)",
        )?;
        let machines: Vec<MachineId> = statement
            .query_map(
                params![task.to_string(), account.to_string(), app.as_str()],
                |row| row.get::<_, String>(0),
            )?
            .collect::<Result<Vec<_>, _>>()?
            .iter()
            .map(|id| parse_id(id))
            .collect::<Result<_, _>>()?;
        Ok(Some(machines))
    }

    /// The Account whose copy of the blob `hash` the asker may read for
    /// `task`: one whose `files` event in the Task, of those that reach the
    /// Task's other Accounts, names the blob. The asker must share the Task
    /// now, or have been removed after that event, which then reached them
    /// (ADR 0086).
    pub(crate) fn shared_blob_owner(
        &self,
        asker: AccountId,
        task: Uuid,
        hash: &BlobHash,
    ) -> Result<Option<AccountId>, StoreError> {
        let connection = self.lock();
        let until = if task_accounts(&connection, task)?.contains(&asker) {
            None
        } else {
            let removed: Option<Option<i64>> = connection
                .query_row(
                    "SELECT removed FROM collaborators WHERE task = ?1 AND account = ?2",
                    [task.to_string(), asker.to_string()],
                    |row| row.get(0),
                )
                .optional()?;
            let Some(Some(removed)) = removed else {
                return Ok(None);
            };
            Some(removed)
        };
        // A removed Collaborator's files from before the removal stay part
        // of the Task: the transcript other Machines resume may hold them.
        let text = hash.to_string();
        let owner: Option<String> = connection
            .query_row(
                "SELECT e.account FROM events e
                 JOIN event_blobs n ON n.position = e.position AND n.hash = ?2
                 JOIN blobs b ON b.account = e.account AND b.hash = ?2
                 WHERE e.task = ?1 AND e.tombstoned = 0
                   AND (?3 IS NULL OR e.position <= ?3)
                   AND (e.account = (SELECT owner FROM shared_tasks WHERE task = ?1)
                        OR EXISTS (SELECT 1 FROM collaborators c WHERE c.task = ?1
                           AND c.account = e.account AND (c.removed IS NULL OR e.position <= c.removed)))
                 ORDER BY e.position LIMIT 1",
                params![task.to_string(), text, until],
                |row| row.get(0),
            )
            .optional()?;
        owner.map(|account| parse_id(&account)).transpose()
    }
}
