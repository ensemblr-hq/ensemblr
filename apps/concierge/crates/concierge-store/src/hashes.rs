//! The hashes of files this Machine has read (ADR 0074).
//!
//! Hashing a Scratch or a Project's files after every turn would read every
//! file again. This Machine remembers what it read: a file whose size and
//! modification time match what it remembers is taken to hold the same
//! bytes. The cache is this Machine's alone, like the catalog of
//! Connectors: it never replicates, and
//! [`Store::rebuild_projections`](crate::Store::rebuild_projections) leaves
//! it alone. A path that isn't UTF-8 is left out, so its file is read again
//! each time.

use std::path::{Path, PathBuf};

use concierge_event::BlobHash;
use rusqlite::{Connection, Transaction, params};

use crate::error::StoreError;
use crate::files::{blob_hash, from_sql, to_sql};
use crate::query::collect;

/// What this Machine read of one file: the hash of its bytes, and the size
/// and modification time the file had when it did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KnownHash {
    /// Where the file is on this Machine: absolute.
    pub path: PathBuf,
    /// Its length in bytes.
    pub size: u64,
    /// Its modification time, in nanoseconds since the Unix epoch.
    pub mtime_nanos: i64,
    /// The hash of its bytes.
    pub hash: BlobHash,
}

/// The values of `path` the cache keeps `directory` and what is under it
/// at: the directory's own path, and the range of paths that start with it
/// and a separator. `/` is the byte before `0`, so nothing else falls in
/// between.
fn bounds(directory: &Path) -> Option<[String; 3]> {
    let directory = directory.to_str()?.trim_end_matches('/');
    Some([
        directory.to_owned(),
        format!("{directory}/"),
        format!("{directory}0"),
    ])
}

/// Remembers each of `hashes`, replacing what was remembered of its file.
pub(crate) fn remember(
    transaction: &Transaction<'_>,
    hashes: &[KnownHash],
) -> Result<(), StoreError> {
    let mut insert = transaction.prepare_cached(
        "INSERT OR REPLACE INTO file_hashes (path, size, mtime_nanos, hash)
         VALUES (?1, ?2, ?3, ?4)",
    )?;
    for known in hashes {
        if let Some(path) = known.path.to_str() {
            insert.execute(params![
                path,
                to_sql(known.size),
                known.mtime_nanos,
                known.hash.as_bytes()
            ])?;
        }
    }
    Ok(())
}

/// Forgets `directory` and every file under it.
pub(crate) fn forget_under(
    transaction: &Transaction<'_>,
    directory: &Path,
) -> Result<(), StoreError> {
    let Some([exact, low, high]) = bounds(directory) else {
        return Ok(());
    };
    transaction
        .prepare_cached("DELETE FROM file_hashes WHERE path = ?1 OR (path >= ?2 AND path < ?3)")?
        .execute(params![exact, low, high])?;
    Ok(())
}

/// What is remembered of `directory` and every file under it, by path.
pub(crate) fn under(
    connection: &Connection,
    directory: &Path,
) -> Result<Vec<KnownHash>, StoreError> {
    let Some([exact, low, high]) = bounds(directory) else {
        return Ok(Vec::new());
    };
    collect(
        connection,
        "SELECT path, size, mtime_nanos, hash FROM file_hashes
         WHERE path = ?1 OR (path >= ?2 AND path < ?3) ORDER BY path",
        params![exact, low, high],
        |row| {
            Ok(KnownHash {
                path: PathBuf::from(row.get::<_, String>(0)?),
                size: from_sql(row.get(1)?)?,
                mtime_nanos: row.get(2)?,
                hash: blob_hash(row.get(3)?)?,
            })
        },
    )
}
