//! Where each Machine has the Folders of a Project or a Task (ADR 0076).
//!
//! A Folder is known by the path it was attached with, and the Machine that
//! attached it has it there. Any other Machine maps it with an event it
//! records itself, naming where the Folder is on that Machine, or nothing,
//! to forget it. Detaching a Folder detaches it everywhere. Both tables are
//! projections like the others: the log rebuilds them.

use std::path::{Path, PathBuf};

use concierge_core::{Folder, MachineId};
use rusqlite::{Connection, Transaction, params};
use uuid::Uuid;

use crate::error::StoreError;
use crate::projection::key;

/// A Folder of a Project or a Task, and where one Machine has it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FolderPlace {
    /// The Folder as it was attached: a path on the Machine that attached
    /// it.
    pub folder: Folder,
    /// The Machine that attached it, which has it at that path unless it
    /// has since said otherwise.
    pub attached_on: MachineId,
    /// Where the Machine asked about has it, or `None` when it hasn't
    /// mapped it.
    pub path: Option<Folder>,
}

/// What attached the Folders: a Project or a Task.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Owner {
    Project(Uuid),
    Task(Uuid),
}

impl Owner {
    const fn kind(self) -> i64 {
        match self {
            Self::Project(_) => 0,
            Self::Task(_) => 1,
        }
    }

    const fn id(self) -> Uuid {
        match self {
            Self::Project(id) | Self::Task(id) => id,
        }
    }

    /// Whether the projections hold the owner. A Folder attached to one
    /// they don't hold, or to a Task already deleted, changes nothing, as
    /// its record doesn't.
    fn exists(self, transaction: &Transaction<'_>) -> Result<bool, StoreError> {
        let select = match self {
            Self::Project(_) => "SELECT EXISTS (SELECT 1 FROM projects WHERE id = ?1)",
            Self::Task(_) => "SELECT EXISTS (SELECT 1 FROM tasks WHERE id = ?1)",
        };
        Ok(transaction
            .prepare_cached(select)?
            .query_row(params![key(self.id())], |row| row.get(0))?)
    }
}

/// `path` as text, when it is a path a Folder can be: absolute, and UTF-8.
/// Anything else came from a Machine this one can't read, so it changes
/// nothing.
fn folder_text(path: &Path) -> Option<&str> {
    path.is_absolute().then(|| path.to_str()).flatten()
}

/// Forgets every Folder of `owner`.
pub(crate) fn clear(transaction: &Transaction<'_>, owner: Owner) -> Result<(), StoreError> {
    for delete in [
        "DELETE FROM folders WHERE owner_kind = ?1 AND owner = ?2",
        "DELETE FROM folder_places WHERE owner_kind = ?1 AND owner = ?2",
    ] {
        transaction
            .prepare_cached(delete)?
            .execute(params![owner.kind(), key(owner.id())])?;
    }
    Ok(())
}

/// `owner` was made, or made again, with `folders`, which `machine`
/// attached.
pub(crate) fn created(
    transaction: &Transaction<'_>,
    owner: Owner,
    folders: &[PathBuf],
    machine: Uuid,
) -> Result<(), StoreError> {
    clear(transaction, owner)?;
    for folder in folders {
        add(transaction, owner, folder, machine)?;
    }
    Ok(())
}

/// `machine` attached `folder` to `owner`, which has it there from then on.
pub(crate) fn attached(
    transaction: &Transaction<'_>,
    owner: Owner,
    folder: &Path,
    machine: Uuid,
) -> Result<(), StoreError> {
    if owner.exists(transaction)? {
        add(transaction, owner, folder, machine)?;
    }
    Ok(())
}

/// A Folder that is attached already stays attached on the Machine that
/// attached it first. The Machine that attaches it again has it at that
/// path.
fn add(
    transaction: &Transaction<'_>,
    owner: Owner,
    folder: &Path,
    machine: Uuid,
) -> Result<(), StoreError> {
    let Some(folder) = folder_text(folder) else {
        return Ok(());
    };
    transaction
        .prepare_cached(
            "INSERT OR IGNORE INTO folders (owner_kind, owner, folder, attached_on, ordinal)
             SELECT ?1, ?2, ?3, ?4, coalesce(max(ordinal) + 1, 0) FROM folders
             WHERE owner_kind = ?1 AND owner = ?2",
        )?
        .execute(params![owner.kind(), key(owner.id()), folder, key(machine)])?;
    transaction
        .prepare_cached(
            "INSERT OR REPLACE INTO folder_places (owner_kind, owner, folder, machine, path)
             VALUES (?1, ?2, ?3, ?4, ?3)",
        )?
        .execute(params![owner.kind(), key(owner.id()), folder, key(machine)])?;
    Ok(())
}

/// `folder` was detached from `owner`, on every Machine.
pub(crate) fn detached(
    transaction: &Transaction<'_>,
    owner: Owner,
    folder: &Path,
) -> Result<(), StoreError> {
    let Some(folder) = folder_text(folder) else {
        return Ok(());
    };
    for delete in [
        "DELETE FROM folders WHERE owner_kind = ?1 AND owner = ?2 AND folder = ?3",
        "DELETE FROM folder_places WHERE owner_kind = ?1 AND owner = ?2 AND folder = ?3",
    ] {
        transaction.prepare_cached(delete)?.execute(params![
            owner.kind(),
            key(owner.id()),
            folder
        ])?;
    }
    Ok(())
}

/// `machine` says where `owner`'s `folder` is on it, or with `None` that it
/// no longer says. A Folder `owner` doesn't have attached changes nothing.
pub(crate) fn mapped(
    transaction: &Transaction<'_>,
    owner: Owner,
    folder: &Path,
    path: Option<&Path>,
    machine: Uuid,
) -> Result<(), StoreError> {
    let Some(folder) = folder_text(folder) else {
        return Ok(());
    };
    match path {
        None => {
            transaction
                .prepare_cached(
                    "DELETE FROM folder_places
                     WHERE owner_kind = ?1 AND owner = ?2 AND folder = ?3 AND machine = ?4",
                )?
                .execute(params![owner.kind(), key(owner.id()), folder, key(machine)])?;
        }
        Some(path) => {
            let Some(path) = folder_text(path) else {
                return Ok(());
            };
            transaction
                .prepare_cached(
                    "INSERT OR REPLACE INTO folder_places
                     (owner_kind, owner, folder, machine, path)
                     SELECT owner_kind, owner, folder, ?4, ?5 FROM folders
                     WHERE owner_kind = ?1 AND owner = ?2 AND folder = ?3",
                )?
                .execute(params![
                    owner.kind(),
                    key(owner.id()),
                    folder,
                    key(machine),
                    path
                ])?;
        }
    }
    Ok(())
}

/// The Folders `owner` has attached, in the order they were attached, with
/// where `machine` has each.
pub(crate) fn of(
    connection: &Connection,
    owner: Owner,
    machine: MachineId,
) -> Result<Vec<FolderPlace>, StoreError> {
    let mut statement = connection.prepare_cached(
        "SELECT folders.folder, folders.attached_on, folder_places.path
         FROM folders LEFT JOIN folder_places
           ON folder_places.owner_kind = folders.owner_kind
          AND folder_places.owner = folders.owner
          AND folder_places.folder = folders.folder
          AND folder_places.machine = ?3
         WHERE folders.owner_kind = ?1 AND folders.owner = ?2
         ORDER BY folders.ordinal",
    )?;
    let mut rows = statement.query(params![owner.kind(), key(owner.id()), key(machine.uuid())])?;
    let mut places = Vec::new();
    while let Some(row) = rows.next()? {
        places.push(FolderPlace {
            folder: folder(row.get(0)?)?,
            attached_on: MachineId::from_uuid(Uuid::from_bytes(row.get(1)?)),
            path: row.get::<_, Option<String>>(2)?.map(folder).transpose()?,
        });
    }
    Ok(places)
}

fn folder(path: String) -> Result<Folder, StoreError> {
    Folder::new(path).map_err(|error| StoreError::Corrupt {
        reason: error.to_string(),
    })
}
