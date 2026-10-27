//! Giving a database's free pages back to the file system: `VACUUM`, then a
//! checkpoint that truncates the write-ahead log, so the file shrinks now
//! rather than at the next checkpoint. A mechanism only (ADR 0104): the app
//! decides when, and holds its write lock while it runs.

use rusqlite::Connection;

use crate::error::LogError;

/// A database's size before and after [`compact`], in bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Compacted {
    /// Before.
    pub before: u64,
    /// After.
    pub after: u64,
}

/// Rewrites the database `connection` has open without its free pages.
/// It runs outside any transaction, and nothing else may write meanwhile:
/// call it through the one connection that writes.
///
/// # Errors
///
/// [`LogError::Database`] when SQLite refuses: a transaction is open, the
/// disk is too full to hold the copy `VACUUM` writes, and so on.
pub fn compact(connection: &Connection) -> Result<Compacted, LogError> {
    let before = size(connection)?;
    connection.execute_batch("VACUUM")?;
    // In WAL mode the rewritten pages sit in the log until a checkpoint.
    connection.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(()))?;
    Ok(Compacted {
        before,
        after: size(connection)?,
    })
}

/// The database's size: its pages times their size.
fn size(connection: &Connection) -> Result<u64, LogError> {
    let pages: i64 = connection.pragma_query_value(None, "page_count", |row| row.get(0))?;
    let page: i64 = connection.pragma_query_value(None, "page_size", |row| row.get(0))?;
    Ok(u64::try_from(pages.saturating_mul(page)).unwrap_or(0))
}
