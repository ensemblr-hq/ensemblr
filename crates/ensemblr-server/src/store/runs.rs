//! Run requests waiting for the Run machine they ask (ADR 0078, 0092).

use ensemblr_base::{AccountId, MachineId};
use ensemblr_sync::wire::{App, MachineRef, RunRequestId, RunRequestInfo};
use rusqlite::{TransactionBehavior, params};
use uuid::Uuid;

use super::turns::machine_name;
use super::{Store, StoreError, parse_id};

impl Store {
    /// The ids of the Machines running `app` signed in to `account`, other
    /// than `except`.
    pub(crate) fn other_machines(
        &self,
        account: AccountId,
        except: MachineId,
        app: App,
    ) -> Result<Vec<MachineId>, StoreError> {
        let connection = self.lock();
        let mut statement = connection
            .prepare("SELECT id FROM machines WHERE account = ?1 AND id <> ?2 AND app = ?3")?;
        let ids = statement
            .query_map(
                [
                    account.to_string(),
                    except.to_string(),
                    app.as_str().to_owned(),
                ],
                |row| row.get::<_, String>(0),
            )?
            .collect::<Result<Vec<_>, _>>()?;
        ids.iter().map(|id| parse_id(id)).collect()
    }

    /// Keeps a request from `requested_by` for `home` to run `automation`,
    /// if `home` is signed in to `account`: the check and the insert are one
    /// transaction, so a Machine signed out in between leaves no request
    /// behind. `None` says it isn't.
    pub(crate) fn add_run_request(
        &self,
        id: RunRequestId,
        account: AccountId,
        automation: Uuid,
        (home, requested_by): (MachineId, MachineId),
        now: i64,
    ) -> Result<Option<RunRequestInfo>, StoreError> {
        let mut connection = self.lock();
        let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let at_home: bool = transaction.query_row(
            "SELECT EXISTS (SELECT 1 FROM machines WHERE id = ?1 AND account = ?2)",
            [home.to_string(), account.to_string()],
            |row| row.get(0),
        )?;
        if !at_home {
            return Ok(None);
        }
        let name = machine_name(&transaction, requested_by)?;
        transaction.execute(
            "INSERT INTO run_requests
                 (id, account, automation, home, requested_by, requested_by_name, requested_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                id.to_string(),
                account.to_string(),
                automation.to_string(),
                home.to_string(),
                requested_by.to_string(),
                name,
                now
            ],
        )?;
        transaction.commit()?;
        Ok(Some(RunRequestInfo {
            id,
            automation,
            requested_by: MachineRef {
                id: requested_by,
                name,
            },
            requested_at: now,
        }))
    }

    /// The requests waiting for `home`, the oldest first.
    pub(crate) fn run_requests_for(
        &self,
        home: MachineId,
    ) -> Result<Vec<RunRequestInfo>, StoreError> {
        let connection = self.lock();
        let mut statement = connection.prepare(
            "SELECT id, automation, requested_by, requested_by_name, requested_at
             FROM run_requests WHERE home = ?1 ORDER BY requested_at, rowid",
        )?;
        let rows = statement
            .query_map([home.to_string()], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, i64>(4)?,
                ))
            })?
            .collect::<Result<Vec<_>, _>>()?;
        rows.into_iter()
            .map(|(id, automation, by, name, requested_at)| {
                Ok(RunRequestInfo {
                    id: RunRequestId::from_uuid(parse_id(&id)?),
                    automation: parse_id(&automation)?,
                    requested_by: MachineRef {
                        id: parse_id(&by)?,
                        name,
                    },
                    requested_at,
                })
            })
            .collect()
    }

    /// Forgets the request `id` waiting for `home`. Says whether there
    /// was one.
    pub(crate) fn ack_run_request(
        &self,
        home: MachineId,
        id: RunRequestId,
    ) -> Result<bool, StoreError> {
        Ok(self.lock().execute(
            "DELETE FROM run_requests WHERE id = ?1 AND home = ?2",
            [id.to_string(), home.to_string()],
        )? > 0)
    }
}
