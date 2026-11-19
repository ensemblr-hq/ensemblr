//! Whose turn it is in each Task: the leases (ADR 0077).

use ensemblr_base::{AccountId, EmailAddress, MachineId};
use ensemblr_sync::wire::{App, MachineRef, TurnInfo};
use rusqlite::{OptionalExtension as _, Transaction, TransactionBehavior, params};
use uuid::Uuid;

use super::sharing::owner_for;
use super::{Store, StoreError, parse_app, parse_email, parse_id};

/// How long an ended lease of a Task the server holds no events of is
/// kept, in milliseconds, so rows for Task ids nobody claims again don't
/// pile up. One of a Task it holds stays until the next claim replaces it,
/// however late, so that claim can say whom it cut off (ADR 0077).
const ENDED_KEPT: i64 = 24 * 60 * 60 * 1000;

/// A lease on a Task's turn.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Lease {
    pub(crate) task: Uuid,
    pub(crate) machine: MachineId,
    pub(crate) machine_name: String,
    pub(crate) email: Option<EmailAddress>,
    /// Names this grant and no other.
    pub(crate) number: u64,
    pub(crate) since: i64,
    pub(crate) expires: i64,
    /// Whether it ended without its Machine releasing it.
    pub(crate) ended: bool,
    /// The app of the Machine that claimed it, whose Machines alone hear
    /// of it.
    pub(crate) app: App,
}

impl Lease {
    pub(crate) fn info(&self) -> TurnInfo {
        TurnInfo {
            task: self.task,
            machine: self.machine,
            machine_name: self.machine_name.clone(),
            since: self.since,
            email: self.email.clone(),
        }
    }

    fn reference(&self) -> MachineRef {
        MachineRef {
            id: self.machine,
            name: self.machine_name.clone(),
        }
    }

    /// Whether the Machine still holds the turn at `now`.
    fn is_live(&self, transaction: &Transaction<'_>, now: i64) -> Result<bool, StoreError> {
        Ok(!self.ended && self.expires > now && is_signed_in(transaction, self.machine)?)
    }
}

/// What claiming a turn came to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Claimed {
    /// The asking Machine holds the turn.
    Granted {
        /// The lease as it stands.
        lease: Lease,
        /// Whether the turn was free or taken over, as opposed to already
        /// the asking Machine's.
        started: bool,
        /// The Machine whose lease had run out, if the turn was taken
        /// over from another one.
        cut_off: Option<MachineRef>,
        /// Whether the other Machines haven't heard yet that `cut_off` lost
        /// the turn, because no sweep had marked its lease ended.
        announce_cut_off: bool,
    },
    /// Another Machine holds the turn.
    Taken(Lease),
}

/// What renewing a turn came to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Renewed {
    /// The Machine still holds the turn, under this lease.
    Held(Lease),
    /// It doesn't.
    Lost {
        /// Whether the other Machines haven't heard yet that it lost the
        /// turn: its lease had run out, but no sweep had marked it ended.
        announce: bool,
    },
}

/// A lease that ended without its Machine releasing it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Ended {
    pub(crate) account: AccountId,
    pub(crate) task: Uuid,
    pub(crate) machine: MachineId,
    /// The app whose Machines hear of it.
    pub(crate) app: App,
}

impl Store {
    /// Gives `machine` the turn in `task` unless another Machine holds it
    /// with a lease that is live, and holds it until `expires`. Claiming a
    /// turn the Machine holds already renews it.
    pub(crate) fn claim_turn(
        &self,
        (account, task): (AccountId, Uuid),
        (machine, app): (MachineId, App),
        now: i64,
        expires: i64,
    ) -> Result<Claimed, StoreError> {
        let mut connection = self.lock();
        let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let owner = owner_for(&transaction, account, task)?;
        let claimed = match lease(&transaction, owner, task)? {
            Some(held) if held.is_live(&transaction, now)? => {
                if held.machine == machine {
                    // A grant of its own: a lease this Machine holds from
                    // before the claim can no longer renew or release it.
                    let number = next_number(&transaction)?;
                    let renewed = Lease {
                        number,
                        expires,
                        ..held
                    };
                    put(&transaction, owner, account, &renewed)?;
                    Claimed::Granted {
                        lease: renewed,
                        started: false,
                        cut_off: None,
                        announce_cut_off: false,
                    }
                } else {
                    Claimed::Taken(held)
                }
            }
            previous => {
                let granted = new_lease(&transaction, (task, machine, app), account, now, expires)?;
                put(&transaction, owner, account, &granted)?;
                let taken_from = previous.filter(|old| old.machine != machine);
                Claimed::Granted {
                    lease: granted,
                    started: true,
                    announce_cut_off: taken_from.as_ref().is_some_and(|old| !old.ended),
                    cut_off: taken_from.as_ref().map(Lease::reference),
                }
            }
        };
        transaction.commit()?;
        Ok(claimed)
    }

    /// Holds `machine`'s turn in `task` until `expires` if it still holds
    /// it under the lease `number`: the row is its own, from that grant, and
    /// hasn't ended or run out. A lease that has run out is marked ended.
    pub(crate) fn renew_turn(
        &self,
        account: AccountId,
        task: Uuid,
        machine: MachineId,
        number: u64,
        (now, expires): (i64, i64),
    ) -> Result<Renewed, StoreError> {
        let mut connection = self.lock();
        let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let owner = owner_for(&transaction, account, task)?;
        let renewed = match lease(&transaction, owner, task)? {
            Some(held) if held.machine == machine && held.number == number && !held.ended => {
                if held.is_live(&transaction, now)? {
                    let renewed = Lease { expires, ..held };
                    put(&transaction, owner, account, &renewed)?;
                    Renewed::Held(renewed)
                } else {
                    let ended = Lease {
                        ended: true,
                        ..held
                    };
                    put(&transaction, owner, account, &ended)?;
                    Renewed::Lost { announce: true }
                }
            }
            _ => Renewed::Lost { announce: false },
        };
        transaction.commit()?;
        Ok(renewed)
    }

    /// Removes `machine`'s lease on `task` if it is the grant `number`: a
    /// release from a lease replaced since leaves the one that replaced it.
    /// Lease numbers are never reused, so this finds the lease whoever's
    /// Account it is kept under, even a Task's whose Collaborator was
    /// removed mid-turn. Answers that Account if the lease hadn't ended
    /// already, which the other Machines haven't heard the end of yet.
    pub(crate) fn release_turn(
        &self,
        task: Uuid,
        machine: MachineId,
        number: u64,
    ) -> Result<Option<AccountId>, StoreError> {
        let connection = self.lock();
        let released: Option<(String, bool)> = connection
            .query_row(
                "DELETE FROM turns WHERE task = ?1 AND machine = ?2 AND lease = ?3
                 RETURNING account, ended",
                params![
                    task.to_string(),
                    machine.to_string(),
                    i64::try_from(number).unwrap_or(i64::MAX)
                ],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()?;
        released
            .filter(|(_, ended)| !ended)
            .map(|(account, _)| parse_id(&account))
            .transpose()
    }

    /// The leases of `app` that `account` has running at `now`, the
    /// earliest started first.
    pub(crate) fn live_turns(
        &self,
        account: AccountId,
        app: App,
        now: i64,
    ) -> Result<Vec<Lease>, StoreError> {
        let connection = self.lock();
        let mut statement = connection.prepare(
            "SELECT t.task, t.machine, t.machine_name, t.lease, t.since, t.expires, t.ended, a.email,
                    t.app
             FROM turns t LEFT JOIN machines m ON m.id = t.machine
             LEFT JOIN accounts a ON a.id = coalesce(t.holder_account, m.account)
             WHERE (t.account = ?1 OR (EXISTS (SELECT 1 FROM collaborators c
                     WHERE c.task = t.task AND c.account = ?1 AND c.removed IS NULL)
                 AND t.account = (SELECT owner FROM shared_tasks WHERE task = t.task)))
               AND t.ended = 0 AND t.expires > ?2 AND m.id IS NOT NULL AND t.app = ?3
             ORDER BY t.since, t.task",
        )?;
        let rows = statement
            .query_map(params![account.to_string(), now, app.as_str()], read_lease)?
            .collect::<Result<Vec<_>, _>>()?;
        rows.into_iter().map(Lease::try_from).collect()
    }

    /// Removes every lease `machine` holds, which is what signing it out
    /// does, and says which of them the other Machines haven't heard the end
    /// of yet.
    pub(crate) fn end_turns_of(&self, machine: MachineId) -> Result<Vec<Ended>, StoreError> {
        let connection = self.lock();
        let mut statement = connection
            .prepare("DELETE FROM turns WHERE machine = ?1 RETURNING account, task, ended, app")?;
        let rows = statement
            .query_map([machine.to_string()], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, bool>(2)?,
                    row.get::<_, String>(3)?,
                ))
            })?
            .collect::<Result<Vec<_>, _>>()?;
        rows.into_iter()
            .filter(|(_, _, ended, _)| !ended)
            .map(|(account, task, _, app)| {
                Ok(Ended {
                    account: parse_id(&account)?,
                    task: parse_id(&task)?,
                    machine,
                    app: parse_app(&app)?,
                })
            })
            .collect()
    }

    /// Marks ended the leases that ran out by `now` and the ones whose
    /// Machine is no longer signed in, for the server to tell the Account's
    /// other Machines once. They stay until the next claim replaces them;
    /// those of Tasks their Account holds no events of go after
    /// [`ENDED_KEPT`]. A lease is kept under the Account whose events the
    /// Task's are, its starter's for a shared Task, so another Account's
    /// events of the same id keep nothing.
    pub(crate) fn expire_turns(&self, now: i64) -> Result<Vec<Ended>, StoreError> {
        let connection = self.lock();
        connection.execute(
            "DELETE FROM turns WHERE ended = 1 AND expires <= ?1
               AND NOT EXISTS (SELECT 1 FROM events
                               WHERE events.account = turns.account AND events.task = turns.task)",
            [now.saturating_sub(ENDED_KEPT)],
        )?;
        let mut statement = connection.prepare(
            "UPDATE turns SET ended = 1
             WHERE ended = 0
               AND (expires <= ?1 OR machine NOT IN (SELECT id FROM machines))
             RETURNING account, task, machine, app",
        )?;
        let rows = statement
            .query_map([now], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                ))
            })?
            .collect::<Result<Vec<_>, _>>()?;
        rows.into_iter()
            .map(|(account, task, machine, app)| {
                Ok(Ended {
                    account: parse_id(&account)?,
                    task: parse_id(&task)?,
                    machine: parse_id(&machine)?,
                    app: parse_app(&app)?,
                })
            })
            .collect()
    }
}

type LeaseRow = (
    String,
    String,
    String,
    i64,
    i64,
    i64,
    bool,
    Option<String>,
    String,
);

fn read_lease(row: &rusqlite::Row<'_>) -> rusqlite::Result<LeaseRow> {
    Ok((
        row.get(0)?,
        row.get(1)?,
        row.get(2)?,
        row.get(3)?,
        row.get(4)?,
        row.get(5)?,
        row.get(6)?,
        row.get(7)?,
        row.get(8)?,
    ))
}

impl TryFrom<LeaseRow> for Lease {
    type Error = StoreError;

    fn try_from(
        (task, machine, machine_name, number, since, expires, ended, email, app): LeaseRow,
    ) -> Result<Self, StoreError> {
        Ok(Self {
            task: parse_id(&task)?,
            machine: parse_id(&machine)?,
            machine_name,
            email: email.as_deref().map(parse_email).transpose()?,
            number: u64::try_from(number).unwrap_or(0),
            since,
            expires,
            ended,
            app: parse_app(&app)?,
        })
    }
}

fn lease(
    transaction: &Transaction<'_>,
    account: AccountId,
    task: Uuid,
) -> Result<Option<Lease>, StoreError> {
    transaction
        .query_row(
            "SELECT t.task, t.machine, t.machine_name, t.lease, t.since, t.expires, t.ended, a.email,
                    t.app
             FROM turns t LEFT JOIN machines m ON m.id = t.machine
             LEFT JOIN accounts a ON a.id = coalesce(t.holder_account, m.account)
             WHERE t.account = ?1 AND t.task = ?2",
            [account.to_string(), task.to_string()],
            read_lease,
        )
        .optional()?
        .map(Lease::try_from)
        .transpose()
}

/// A lease for `machine`, which runs `app`, on `task`, with a number no
/// other has had.
fn new_lease(
    transaction: &Transaction<'_>,
    (task, machine, app): (Uuid, MachineId, App),
    holder: AccountId,
    now: i64,
    expires: i64,
) -> Result<Lease, StoreError> {
    Ok(Lease {
        task,
        machine,
        machine_name: machine_name(transaction, machine)?,
        email: Some(account_email(transaction, holder)?),
        number: next_number(transaction)?,
        since: now,
        expires,
        ended: false,
        app,
    })
}

/// The number of the next grant, which no other has.
fn next_number(transaction: &Transaction<'_>) -> Result<u64, StoreError> {
    let number: i64 = transaction.query_row(
        "INSERT INTO lease_counter (id, value) VALUES (1, 1)
         ON CONFLICT (id) DO UPDATE SET value = value + 1
         RETURNING value",
        [],
        |row| row.get(0),
    )?;
    Ok(u64::try_from(number).unwrap_or(0))
}

fn put(
    transaction: &Transaction<'_>,
    account: AccountId,
    holder: AccountId,
    lease: &Lease,
) -> Result<(), StoreError> {
    transaction.execute(
        "INSERT INTO turns (account, task, machine, machine_name, lease, since, expires, ended, holder_account, app)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
         ON CONFLICT (account, task) DO UPDATE
         SET machine = excluded.machine, machine_name = excluded.machine_name,
             lease = excluded.lease, since = excluded.since, expires = excluded.expires,
             ended = excluded.ended, holder_account = excluded.holder_account,
             app = excluded.app",
        params![
            account.to_string(),
            lease.task.to_string(),
            lease.machine.to_string(),
            lease.machine_name,
            i64::try_from(lease.number).unwrap_or(i64::MAX),
            lease.since,
            lease.expires,
            lease.ended,
            holder.to_string(),
            lease.app.as_str()
        ],
    )?;
    Ok(())
}

fn account_email(
    connection: &rusqlite::Connection,
    account: AccountId,
) -> Result<EmailAddress, StoreError> {
    let email: String = connection.query_row(
        "SELECT email FROM accounts WHERE id = ?1",
        [account.to_string()],
        |row| row.get(0),
    )?;
    parse_email(&email)
}

fn is_signed_in(transaction: &Transaction<'_>, machine: MachineId) -> Result<bool, StoreError> {
    Ok(transaction.query_row(
        "SELECT EXISTS (SELECT 1 FROM machines WHERE id = ?1)",
        [machine.to_string()],
        |row| row.get(0),
    )?)
}

/// The name `machine` signed in with, or nothing if it isn't signed in.
pub(super) fn machine_name(
    connection: &rusqlite::Connection,
    machine: MachineId,
) -> Result<String, StoreError> {
    Ok(connection
        .query_row(
            "SELECT name FROM machines WHERE id = ?1",
            [machine.to_string()],
            |row| row.get(0),
        )
        .optional()?
        .unwrap_or_default())
}
