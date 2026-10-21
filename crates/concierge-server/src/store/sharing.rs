//! Membership derived from the Task log, and its read-only access checks.

use concierge_core::{AccountId, EmailAddress, MachineId, TaskId};
use concierge_event::{BlobHash, Event, FileContent, FilesEvent, decode_event};
use concierge_sync::wire::AccountInfo;
use rusqlite::{Connection, OptionalExtension as _, params};

use super::{Store, StoreError, parse_id};

/// The live Accounts of a shared Task, including its owner.
pub(super) fn task_accounts(
    connection: &Connection,
    task: TaskId,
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
    task: TaskId,
) -> Result<AccountId, StoreError> {
    let found: Option<String> = connection.query_row(
        "SELECT owner FROM shared_tasks WHERE task = ?1 AND
         (owner = ?2 OR EXISTS (SELECT 1 FROM collaborators WHERE task = ?1 AND account = ?2 AND removed IS NULL))",
        [task.to_string(), account.to_string()], |row| row.get(0),
    ).optional()?;
    found.map_or(Ok(account), |id| parse_id(&id))
}

/// The Machines other than `except` of the Accounts that share `task` now.
fn machines_sharing(
    connection: &Connection,
    task: TaskId,
    except: MachineId,
) -> Result<Vec<MachineId>, StoreError> {
    let mut statement = connection.prepare(
        "SELECT id FROM machines WHERE id <> ?2 AND account IN (
            SELECT owner FROM shared_tasks WHERE task = ?1
            UNION SELECT account FROM collaborators WHERE task = ?1 AND removed IS NULL)",
    )?;
    statement
        .query_map(params![task.to_string(), except.to_string()], |row| {
            row.get::<_, String>(0)
        })?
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
        let connection = self.lock();
        let found: Option<String> = connection
            .query_row(
                "SELECT id FROM accounts WHERE email = ?1",
                [email.as_str()],
                |row| row.get(0),
            )
            .optional()?;
        found
            .map(|id| {
                Ok(AccountInfo {
                    id: parse_id(&id)?,
                    email: email.clone(),
                })
            })
            .transpose()
    }

    pub(crate) fn task_machines(
        &self,
        task: TaskId,
        except: MachineId,
    ) -> Result<Vec<MachineId>, StoreError> {
        machines_sharing(&self.lock(), task, except)
    }

    /// The Machines other than `except` of the Accounts that share `task`,
    /// if `account` is one of them: a turn of anyone else's is no news to
    /// them, nor theirs to anyone else.
    pub(crate) fn turn_machines(
        &self,
        task: TaskId,
        account: AccountId,
        except: MachineId,
    ) -> Result<Option<Vec<MachineId>>, StoreError> {
        let connection = self.lock();
        if !task_accounts(&connection, task)?.contains(&account) {
            return Ok(None);
        }
        machines_sharing(&connection, task, except).map(Some)
    }

    pub(crate) fn other_task_machines(
        &self,
        task: TaskId,
        account: AccountId,
    ) -> Result<Option<Vec<MachineId>>, StoreError> {
        let connection = self.lock();
        if !task_accounts(&connection, task)?.contains(&account) {
            return Ok(None);
        }
        let mut statement = connection.prepare(
            "SELECT id FROM machines WHERE account <> ?2 AND account IN (
                SELECT owner FROM shared_tasks WHERE task = ?1
                UNION SELECT account FROM collaborators WHERE task = ?1 AND removed IS NULL)",
        )?;
        let machines: Vec<MachineId> = statement
            .query_map(params![task.to_string(), account.to_string()], |row| {
                row.get::<_, String>(0)
            })?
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
        task: TaskId,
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
        let mut statement = connection.prepare(
            "SELECT e.account, e.payload FROM events e JOIN blobs b
             ON b.account = e.account AND b.hash = ?2
             WHERE e.task = ?1 AND instr(e.payload, ?2) > 0
               AND (?3 IS NULL OR e.position <= ?3)
               AND (e.account = (SELECT owner FROM shared_tasks WHERE task = ?1)
                    OR EXISTS (SELECT 1 FROM collaborators c WHERE c.task = ?1
                       AND c.account = e.account AND (c.removed IS NULL OR e.position <= c.removed)))
             ORDER BY e.position",
        )?;
        let rows = statement
            .query_map(params![task.to_string(), text, until], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
            })?
            .collect::<Result<Vec<_>, _>>()?;
        for (account, payload) in rows {
            let sender: AccountId = parse_id(&account)?;
            let matches = match decode_event(&payload) {
                Ok(Some(Event::Files(FilesEvent::SessionStored { task: named, blob, .. }))) => named == task && blob.hash == *hash,
                Ok(Some(Event::Files(FilesEvent::ScratchStored { task: named, files }))) => named == task && files.iter().any(|file| matches!(&file.content, FileContent::Stored(blob) if blob.hash == *hash)),
                _ => false,
            };
            if matches {
                return Ok(Some(sender));
            }
        }
        Ok(None)
    }
}
