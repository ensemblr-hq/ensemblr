//! Compacting a database in WAL mode, as the log keeps it: the pages a
//! delete freed go back to the file system, and what is left reads as it
//! did.

use ensemblr_log::compact;
use rusqlite::Connection;

#[test]
fn compact_gives_back_the_pages_a_delete_freed() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("log.db");
    let connection = Connection::open(&path).unwrap();
    connection
        .pragma_update(None, "journal_mode", "WAL")
        .unwrap();
    connection
        .execute_batch("CREATE TABLE rows (n INTEGER PRIMARY KEY, body TEXT NOT NULL);")
        .unwrap();
    let body = "x".repeat(1024);
    connection.execute_batch("BEGIN").unwrap();
    for n in 0..2_000 {
        connection
            .execute(
                "INSERT INTO rows (n, body) VALUES (?1, ?2)",
                rusqlite::params![n, body],
            )
            .unwrap();
    }
    connection.execute_batch("COMMIT").unwrap();
    connection
        .execute("DELETE FROM rows WHERE n >= 10", [])
        .unwrap();

    let compacted = compact(&connection).unwrap();

    assert!(compacted.after < compacted.before / 10, "{compacted:?}");
    let left: i64 = connection
        .query_row("SELECT count(*) FROM rows", [], |row| row.get(0))
        .unwrap();
    assert_eq!(left, 10);
    let on_disk = std::fs::metadata(&path).unwrap().len();
    assert_eq!(on_disk, compacted.after);
}
