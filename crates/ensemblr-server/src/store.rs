//! The server's SQLite database: Accounts, their Machines, the codes
//! waiting to be typed, their logs, blobs, turn leases and run requests, and
//! Published copies.
//!
//! The running server and the CLI's commands each open the file. WAL and a
//! busy timeout let the CLI change it while the server runs.

mod blobs;
mod deletion;
mod events;
mod published;
mod removal;
mod runs;
mod schema;
mod sharing;
mod turns;

pub(crate) use blobs::Recorded;
pub(crate) use deletion::SignedOut;
pub(crate) use events::{Stored, is_payload};
pub use published::CopySummary;
pub(crate) use published::{NewCopy, Publishing, WebSignIn};
pub(crate) use removal::{Removal, ScopesRemoval};
pub(crate) use runs::{MAX_WAITING_RUN_REQUESTS, RunAsked};
pub(crate) use turns::{Claimed, Ended, Lease, Renewed};

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use ensemblr_base::{AccountId, EmailAddress, MachineId};
use ensemblr_sync::wire::{AccountInfo, App, MachineInfo, NewAccountKeys};
use rusqlite::{
    Connection, OpenFlags, OptionalExtension as _, Transaction, TransactionBehavior, params,
};

use crate::secret::{Hash, hashes_match};

/// How many wrong tries burn a code.
pub(crate) const MAX_CODE_ATTEMPTS: i64 = 5;
/// How rarely `last_seen` is written for one Machine, in milliseconds.
const LAST_SEEN_EVERY: i64 = 60_000;

/// The database couldn't be opened, read or written.
#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    /// Its directory couldn't be made.
    #[error("couldn't make the database's directory {}: {source}", path.display())]
    Directory {
        /// The directory.
        path: PathBuf,
        /// Why.
        source: std::io::Error,
    },
    /// SQLite refused.
    #[error("the database failed: {0}")]
    Sqlite(#[from] rusqlite::Error),
    /// A newer server wrote it.
    #[error(
        "the database has schema version {found}, but this server knows only up to {supported}"
    )]
    NewerSchema {
        /// The version in the file.
        found: i64,
        /// The newest this build knows.
        supported: i64,
    },
    /// An older server wrote it, and only `serve` migrates.
    #[error(
        "the database has schema version {found}, but this server writes {supported}; start the server once to bring it up to date"
    )]
    OlderSchema {
        /// The version in the file.
        found: i64,
        /// The version this build writes.
        supported: i64,
    },
    /// The CLI found no database.
    #[error(
        "No database at {}; check --config or CONCIERGE_SERVER_CONFIG, or start the server once",
        path.display()
    )]
    Missing {
        /// Where the config says it is.
        path: PathBuf,
    },
    /// An Account's blobs couldn't be removed from disk.
    #[error("couldn't remove the blobs in {}: {source}", path.display())]
    Blobs {
        /// The directory.
        path: PathBuf,
        /// Why.
        source: std::io::Error,
    },
    /// A value in it isn't what the server writes.
    #[error("the database holds {0}")]
    Corrupt(String),
}

/// The database, behind one connection. Load is tiny, so one is plenty.
#[derive(Debug)]
pub(crate) struct Store {
    connection: Mutex<Connection>,
}

/// What a sign-in found.
#[derive(Debug)]
pub(crate) enum SignInOutcome {
    /// No code is waiting: it expired, was burned, used or never sent.
    NoCode,
    /// The code is wrong. It works until its fifth wrong try.
    WrongCode,
    /// The address has no Account and sign-ups are closed. The code is
    /// kept.
    SignUpsClosed,
    /// The Machine id is already signed in. The code is kept.
    MachineSignedIn,
    /// Signed in, to an Account made just now if `new` says so.
    SignedIn {
        /// The Account.
        account: AccountInfo,
        /// Whether it was made by this sign-in.
        new: bool,
        /// The Account's wrapped key, if it has one.
        wrapped_key: Option<String>,
        /// The Account's public key, if it has one.
        public_key: Option<String>,
    },
}

/// One sign-in to check and, if it holds, carry out.
#[derive(Debug)]
pub(crate) struct SignIn<'a> {
    pub(crate) email: &'a EmailAddress,
    pub(crate) code_hash: Hash,
    pub(crate) machine: MachineId,
    pub(crate) machine_name: &'a str,
    /// The app the Machine runs.
    pub(crate) app: App,
    pub(crate) token_hash: Hash,
    pub(crate) sign_ups: bool,
    /// The id the Account gets if this sign-in makes it.
    pub(crate) new_account: AccountId,
    /// The keys the Account keeps if this sign-in makes it.
    pub(crate) new_keys: Option<&'a NewAccountKeys>,
    pub(crate) now: i64,
}

/// The Machine a token belongs to.
#[derive(Debug, Clone)]
pub(crate) struct TokenOwner {
    pub(crate) machine: MachineId,
    pub(crate) account: AccountInfo,
    /// The app the Machine runs, whose events, turns and pushes are the
    /// only ones it gets.
    pub(crate) app: App,
}

/// An Account, as the CLI lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccountSummary {
    /// The Account.
    pub account: AccountInfo,
    /// When it was made, in milliseconds since the Unix epoch.
    pub created: i64,
    /// How many Machines are signed in to it.
    pub machines: u64,
}

/// A signed-in Machine, as the CLI lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MachineSummary {
    /// The Machine.
    pub machine: MachineInfo,
    /// The address of the Account it is signed in to.
    pub account: EmailAddress,
}

/// What removing an Account removed with it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RemovedAccount {
    /// The Machines that were signed in to it.
    pub machines: u64,
    /// Its Published copies.
    pub published_copies: u64,
}

impl Store {
    /// Opens the database at `path` for the running server: makes it and
    /// its directory if they are missing, and brings its schema up to date.
    pub(crate) fn open_for_serving(path: &Path) -> Result<Self, StoreError> {
        if let Some(directory) = path
            .parent()
            .filter(|parent| !parent.as_os_str().is_empty())
        {
            fs::create_dir_all(directory).map_err(|source| StoreError::Directory {
                path: directory.to_owned(),
                source,
            })?;
        }
        let mut connection = Connection::open(path)?;
        connection.busy_timeout(Duration::from_secs(5))?;
        connection.pragma_update(None, "journal_mode", "WAL")?;
        connection.pragma_update(None, "foreign_keys", true)?;
        schema::migrate(&mut connection)?;
        Ok(Self {
            connection: Mutex::new(connection),
        })
    }

    /// Opens the database a server already made at `path`, for the CLI. It
    /// makes nothing and migrates nothing: a missing file or a schema of
    /// another version is refused, since either means the CLI was pointed
    /// at the wrong place or the wrong server.
    pub(crate) fn open_existing(path: &Path) -> Result<Self, StoreError> {
        if !path.is_file() {
            return Err(StoreError::Missing {
                path: path.to_owned(),
            });
        }
        let connection = Connection::open_with_flags(
            path,
            OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )?;
        connection.busy_timeout(Duration::from_secs(5))?;
        connection.pragma_update(None, "foreign_keys", true)?;
        schema::check_current(&connection)?;
        Ok(Self {
            connection: Mutex::new(connection),
        })
    }

    fn lock(&self) -> MutexGuard<'_, Connection> {
        self.connection
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    /// Whether `email` has an Account.
    pub(crate) fn has_account(&self, email: &EmailAddress) -> Result<bool, StoreError> {
        Ok(self
            .lock()
            .query_row(
                "SELECT 1 FROM accounts WHERE email = ?1",
                [email.as_str()],
                |_| Ok(()),
            )
            .optional()?
            .is_some())
    }

    /// Drops the code waiting for `email` if it is still the one with
    /// `hash`, after its email couldn't be sent. A newer code stays.
    pub(crate) fn drop_code(&self, email: &EmailAddress, hash: &Hash) -> Result<(), StoreError> {
        self.lock().execute(
            "DELETE FROM codes WHERE email = ?1 AND code_hash = ?2",
            params![email.as_str(), hash.as_slice()],
        )?;
        Ok(())
    }

    /// Keeps the code about to be mailed to `email`, replacing any before
    /// it, and drops every code that has expired.
    pub(crate) fn replace_code(
        &self,
        email: &EmailAddress,
        hash: &Hash,
        expires: i64,
        now: i64,
    ) -> Result<(), StoreError> {
        let mut connection = self.lock();
        let transaction = connection.transaction()?;
        transaction.execute("DELETE FROM codes WHERE expires <= ?1", [now])?;
        transaction.execute(
            "INSERT INTO codes (email, code_hash, expires, attempts) VALUES (?1, ?2, ?3, 0)
             ON CONFLICT (email) DO UPDATE
             SET code_hash = excluded.code_hash, expires = excluded.expires, attempts = 0",
            params![email.as_str(), hash.as_slice(), expires],
        )?;
        transaction.commit()?;
        Ok(())
    }

    /// Checks a sign-in's code and, if it holds, signs the Machine in.
    pub(crate) fn sign_in(&self, attempt: &SignIn<'_>) -> Result<SignInOutcome, StoreError> {
        let mut connection = self.lock();
        let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let outcome =
            match spend_code(&transaction, attempt.email, &attempt.code_hash, attempt.now)? {
                Some(refused) => refused,
                None => sign_machine_in(&transaction, attempt)?,
            };
        transaction.commit()?;
        Ok(outcome)
    }

    /// The Machine `token_hash` belongs to, noting that it was seen at
    /// `now` if it wasn't in the last minute.
    pub(crate) fn token_owner(
        &self,
        token_hash: &Hash,
        now: i64,
    ) -> Result<Option<TokenOwner>, StoreError> {
        let connection = self.lock();
        let found: Option<(String, String, String, String)> = connection
            .query_row(
                "SELECT machines.id, accounts.id, accounts.email, machines.app
                 FROM machines JOIN accounts ON accounts.id = machines.account
                 WHERE machines.token_hash = ?1",
                [token_hash.as_slice()],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
            )
            .optional()?;
        let Some((machine, account, email, app)) = found else {
            return Ok(None);
        };
        connection.execute(
            "UPDATE machines SET last_seen = ?1 WHERE id = ?2 AND last_seen <= ?1 - ?3",
            params![now, machine, LAST_SEEN_EVERY],
        )?;
        Ok(Some(TokenOwner {
            machine: parse_id(&machine)?,
            account: AccountInfo {
                id: parse_id(&account)?,
                email: parse_email(&email)?,
                public_key: None,
            },
            app: parse_app(&app)?,
        }))
    }

    /// Replaces the Account's wrapped key, and sets its public key to
    /// `public_key` if it has none (ADR 0098).
    pub(crate) fn replace_wrapped_key(
        &self,
        account: AccountId,
        wrapped_key: &str,
        public_key: Option<&str>,
    ) -> Result<(), StoreError> {
        self.lock().execute(
            "UPDATE accounts SET wrapped_key = ?2, public_key = coalesce(public_key, ?3)
             WHERE id = ?1",
            params![account.to_string(), wrapped_key, public_key],
        )?;
        Ok(())
    }

    /// Whether a Machine still holds `token_hash`.
    pub(crate) fn token_is_signed_in(&self, token_hash: &Hash) -> Result<bool, StoreError> {
        Ok(self
            .lock()
            .query_row(
                "SELECT 1 FROM machines WHERE token_hash = ?1",
                [token_hash.as_slice()],
                |_| Ok(()),
            )
            .optional()?
            .is_some())
    }

    /// The Machines signed in to `account`, the earliest signed in first.
    pub(crate) fn machines_of(&self, account: AccountId) -> Result<Vec<MachineInfo>, StoreError> {
        let connection = self.lock();
        let mut statement = connection.prepare(
            "SELECT id, name, signed_in, last_seen, app FROM machines
             WHERE account = ?1 ORDER BY signed_in, id",
        )?;
        let rows = statement
            .query_map([account.to_string()], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get(1)?,
                    row.get(2)?,
                    row.get(3)?,
                    row.get::<_, String>(4)?,
                ))
            })?
            .collect::<Result<Vec<_>, _>>()?;
        rows.into_iter()
            .map(|(id, name, signed_in, last_seen, app)| {
                Ok(MachineInfo {
                    id: parse_id(&id)?,
                    name,
                    signed_in,
                    last_seen,
                    app: parse_app(&app)?,
                })
            })
            .collect()
    }

    /// Every Account, in the order of their addresses.
    pub(crate) fn accounts(&self) -> Result<Vec<AccountSummary>, StoreError> {
        let connection = self.lock();
        let mut statement = connection.prepare(
            "SELECT accounts.id, accounts.email, accounts.created, COUNT(machines.id)
             FROM accounts LEFT JOIN machines ON machines.account = accounts.id
             GROUP BY accounts.id ORDER BY accounts.email",
        )?;
        let rows = statement
            .query_map([], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get(2)?,
                    row.get::<_, i64>(3)?,
                ))
            })?
            .collect::<Result<Vec<_>, _>>()?;
        rows.into_iter()
            .map(|(id, email, created, machines)| {
                Ok(AccountSummary {
                    account: AccountInfo {
                        id: parse_id(&id)?,
                        email: parse_email(&email)?,
                        public_key: None,
                    },
                    created,
                    machines: u64::try_from(machines).unwrap_or(0),
                })
            })
            .collect()
    }

    /// Every signed-in Machine, or those of the Account at `email`, by
    /// Account and then the earliest signed in first.
    pub(crate) fn machines(
        &self,
        email: Option<&EmailAddress>,
    ) -> Result<Vec<MachineSummary>, StoreError> {
        let connection = self.lock();
        let mut statement = connection.prepare(
            "SELECT machines.id, machines.name, machines.signed_in, machines.last_seen, accounts.email,
                    machines.app
             FROM machines JOIN accounts ON accounts.id = machines.account
             WHERE ?1 IS NULL OR accounts.email = ?1
             ORDER BY accounts.email, machines.signed_in, machines.id",
        )?;
        let rows = statement
            .query_map([email.map(EmailAddress::as_str)], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get(1)?,
                    row.get(2)?,
                    row.get(3)?,
                    row.get::<_, String>(4)?,
                    row.get::<_, String>(5)?,
                ))
            })?
            .collect::<Result<Vec<_>, _>>()?;
        rows.into_iter()
            .map(|(id, name, signed_in, last_seen, email, app)| {
                Ok(MachineSummary {
                    machine: MachineInfo {
                        id: parse_id(&id)?,
                        name,
                        signed_in,
                        last_seen,
                        app: parse_app(&app)?,
                    },
                    account: parse_email(&email)?,
                })
            })
            .collect()
    }
}

/// Spends one try of the code waiting for the sign-in's address: `None`
/// when it is right, the refusal otherwise. Five wrong tries burn it.
fn spend_code(
    transaction: &Transaction<'_>,
    email: &EmailAddress,
    code_hash: &Hash,
    now: i64,
) -> Result<Option<SignInOutcome>, StoreError> {
    let email = email.as_str();
    let code: Option<(Vec<u8>, i64, i64)> = transaction
        .query_row(
            "SELECT code_hash, expires, attempts FROM codes WHERE email = ?1",
            [email],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .optional()?;
    let Some((stored, expires, attempts)) = code else {
        return Ok(Some(SignInOutcome::NoCode));
    };
    let used_up = expires <= now || attempts >= MAX_CODE_ATTEMPTS;
    if !used_up && hashes_match(&stored, code_hash) {
        return Ok(None);
    }
    if used_up || attempts + 1 >= MAX_CODE_ATTEMPTS {
        transaction.execute("DELETE FROM codes WHERE email = ?1", [email])?;
    } else {
        transaction.execute(
            "UPDATE codes SET attempts = attempts + 1 WHERE email = ?1",
            [email],
        )?;
    }
    Ok(Some(if used_up {
        SignInOutcome::NoCode
    } else {
        SignInOutcome::WrongCode
    }))
}

/// With the code right: makes the Account if the address has none and
/// sign-ups are open, signs the Machine in and drops the code. A refusal
/// keeps the code.
fn sign_machine_in(
    transaction: &Transaction<'_>,
    attempt: &SignIn<'_>,
) -> Result<SignInOutcome, StoreError> {
    let email = attempt.email.as_str();
    let existing: Option<String> = transaction
        .query_row("SELECT id FROM accounts WHERE email = ?1", [email], |row| {
            row.get(0)
        })
        .optional()?;
    if existing.is_none() && !attempt.sign_ups {
        return Ok(SignInOutcome::SignUpsClosed);
    }
    let machine = attempt.machine.to_string();
    let taken = transaction
        .query_row("SELECT 1 FROM machines WHERE id = ?1", [&machine], |_| {
            Ok(())
        })
        .optional()?
        .is_some();
    if taken {
        return Ok(SignInOutcome::MachineSignedIn);
    }
    let new = existing.is_none();
    let account = if let Some(id) = existing {
        parse_id(&id)?
    } else {
        transaction.execute(
            "INSERT INTO accounts (id, email, created, wrapped_key, public_key)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                attempt.new_account.to_string(),
                email,
                attempt.now,
                attempt.new_keys.map(|keys| keys.wrapped_key.as_str()),
                attempt.new_keys.map(|keys| keys.public_key.as_str()),
            ],
        )?;
        attempt.new_account
    };
    transaction.execute(
        "INSERT INTO machines (id, account, name, token_hash, signed_in, last_seen, app)
         VALUES (?1, ?2, ?3, ?4, ?5, ?5, ?6)",
        params![
            machine,
            account.to_string(),
            attempt.machine_name,
            attempt.token_hash.as_slice(),
            attempt.now,
            attempt.app.as_str()
        ],
    )?;
    transaction.execute("DELETE FROM codes WHERE email = ?1", [email])?;
    let (wrapped_key, public_key) = transaction.query_row(
        "SELECT wrapped_key, public_key FROM accounts WHERE id = ?1",
        [account.to_string()],
        |row| Ok((row.get(0)?, row.get(1)?)),
    )?;
    Ok(SignInOutcome::SignedIn {
        account: AccountInfo {
            id: account,
            email: attempt.email.clone(),
            public_key: None,
        },
        new,
        wrapped_key,
        public_key,
    })
}

/// An id the server wrote.
fn parse_id<T: std::str::FromStr>(text: &str) -> Result<T, StoreError> {
    text.parse()
        .map_err(|_| StoreError::Corrupt(format!("\"{text}\" where an id belongs")))
}

/// An app the server wrote.
fn parse_app(text: &str) -> Result<App, StoreError> {
    text.parse()
        .map_err(|_| StoreError::Corrupt(format!("\"{text}\" where an app belongs")))
}

/// An address the server wrote.
fn parse_email(text: &str) -> Result<EmailAddress, StoreError> {
    EmailAddress::parse(text)
        .map_err(|_| StoreError::Corrupt(format!("\"{text}\" where an email address belongs")))
}
