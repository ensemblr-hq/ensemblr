use ensemblr_core::SessionId;
use ensemblr_core::timeline::{EntryKind, TimelineEntry, TimelineSeq};
use serde_json::json;

use super::{
    LOCAL_V10, LOCAL_V15, MIGRATIONS, Store, TimelineRow, drop_workspace, local_setting,
    put_local_setting,
};

#[test]
fn self_check_reports_the_fresh_store_schema_and_event_format() {
    let directory = tempfile::tempdir().unwrap();
    let store = Store::open(&directory.path().join("store.sqlite3")).unwrap();
    let schema: u32 = store
        .log
        .connection()
        .pragma_query_value(None, "user_version", |row| row.get(0))
        .unwrap();
    let report = ensemblr_update::daemon::self_check_json("0.3.0", crate::STORE_FORMATS).unwrap();
    let report: serde_json::Value = serde_json::from_slice(&report).unwrap();
    assert_eq!(
        report["store_formats"],
        json!({ "history_schema": schema, "events": crate::EVENT_FORMAT }),
    );
}

const SYNC_TABLES: [&str; 10] = [
    "sync_meta",
    "inbound_waiting",
    "event_epochs",
    "removed_subjects",
    "workspace_sync",
    "context_hashes",
    "transcript_held",
    "timeline_sent",
    "parked_messages",
    "pinned_keys",
];

fn present(connection: &rusqlite::Connection) -> Vec<String> {
    SYNC_TABLES
        .iter()
        .filter(|name| {
            connection
                .query_row(
                    "SELECT count(*) FROM sqlite_schema WHERE type = 'table' AND name = ?1",
                    [name],
                    |row| row.get::<_, i64>(0),
                )
                .unwrap()
                > 0
        })
        .map(|name| (*name).to_owned())
        .collect()
}

#[test]
fn the_migration_drops_the_sync_tables_a_store_held() {
    let connection = rusqlite::Connection::open_in_memory().unwrap();
    connection.execute_batch(LOCAL_V10).unwrap();
    assert_eq!(present(&connection).len(), 10);
    connection.execute_batch(LOCAL_V15).unwrap();
    assert_eq!(present(&connection), Vec::<String>::new());
}

#[test]
fn a_store_opened_fresh_has_no_sync_tables() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("store.sqlite3");
    drop(Store::open(&path).unwrap());
    let connection = rusqlite::Connection::open(&path).unwrap();
    assert_eq!(present(&connection), Vec::<String>::new());
}

#[test]
fn a_dropped_workspace_leaves_no_review_rows() {
    let directory = tempfile::tempdir().unwrap();
    let mut store = Store::open(&directory.path().join("store.sqlite3")).unwrap();
    let (gone, kept) = (
        "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d01",
        "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d02",
    );
    let rows = |store: &Store, workspace: &str| -> i64 {
        store
            .read(|sql| {
                let mut count = 0;
                for table in ["comment_positions", "pr_snapshots", "github_threads"] {
                    count += sql.query_row(
                        &format!("SELECT count(*) FROM {table} WHERE workspace = ?1"),
                        [workspace],
                        |row| row.get::<_, i64>(0),
                    )?;
                }
                Ok(count)
            })
            .unwrap()
    };
    store
        .local(|sql| {
            for (n, workspace) in [gone, kept].into_iter().enumerate() {
                sql.execute(
                    "INSERT INTO comment_positions (comment, workspace, content, placement) \
                     VALUES (?1, ?2, 'c', 'p')",
                    [format!("comment-{n}"), workspace.to_owned()],
                )?;
                sql.execute(
                    "INSERT INTO pr_snapshots (workspace, snapshot, fetched_at) \
                     VALUES (?1, '{}', 1)",
                    [workspace],
                )?;
                sql.execute(
                    "INSERT INTO github_threads (workspace, threads, fetched_at) \
                     VALUES (?1, '[]', 1)",
                    [workspace],
                )?;
            }
            Ok(())
        })
        .unwrap();

    store
        .local(|sql| drop_workspace(sql, gone.parse().unwrap()))
        .unwrap();

    assert_eq!((rows(&store, gone), rows(&store, kept)), (0, 3));
}

#[test]
fn a_local_setting_is_set_replaced_and_removed() {
    let directory = tempfile::tempdir().unwrap();
    let mut store = Store::open(&directory.path().join("store.sqlite3")).unwrap();
    let read = |store: &Store| store.read(|sql| local_setting(sql, "root")).unwrap();
    assert_eq!(read(&store), None);
    for value in ["/tmp/a", "/tmp/b"] {
        store
            .local(|sql| put_local_setting(sql, "root", Some(value)))
            .unwrap();
        assert_eq!(read(&store).as_deref(), Some(value));
    }
    store
        .local(|sql| put_local_setting(sql, "root", None))
        .unwrap();
    assert_eq!(read(&store), None);
}

#[test]
fn a_batch_of_timeline_entries_reads_back_in_order() {
    let directory = tempfile::tempdir().unwrap();
    let mut store = Store::open(&directory.path().join("store.sqlite3")).unwrap();
    let session: SessionId = "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d70".parse().unwrap();
    let entry = |seq, text: &str| TimelineEntry {
        seq: TimelineSeq(seq),
        turn: 1,
        at: 1_700_000_000_000,
        parent_call: None,
        kind: EntryKind::Text {
            text: text.to_owned(),
            incomplete: false,
        },
    };
    let entries = [entry(1, "one"), entry(2, "two")];
    let rows: Vec<_> = entries
        .iter()
        .map(|entry| TimelineRow::new(session, entry).unwrap())
        .collect();

    store.append_timeline(&rows).unwrap();

    let mut select = store
        .log
        .connection()
        .prepare("SELECT kind, body FROM timeline WHERE session = ?1 ORDER BY seq")
        .unwrap();
    let read: Vec<(String, TimelineEntry)> = select
        .query_map([session.to_string()], |row| {
            Ok((row.get(0)?, row.get::<_, String>(1)?))
        })
        .unwrap()
        .map(|row| {
            let (kind, body) = row.unwrap();
            (kind, serde_json::from_str(&body).unwrap())
        })
        .collect();
    assert_eq!(
        read,
        [
            ("text".to_owned(), entries[0].clone()),
            ("text".to_owned(), entries[1].clone())
        ]
    );
}

/// Migrates the original forge tables and checks their repositories and issue rows survive.
#[test]
fn the_forge_migration_carries_a_github_repository_and_its_issues_over() {
    let connection = rusqlite::Connection::open_in_memory().unwrap();
    let before = MIGRATIONS
        .iter()
        .position(|migration| *migration == crate::review::LOCAL_FORGE)
        .unwrap();
    for migration in &MIGRATIONS[..before] {
        connection.execute_batch(migration).unwrap();
    }
    connection
        .execute(
            "INSERT INTO repo_github (project, owner, name, url, merge_methods, fetched_at) \
             VALUES ('p1', 'octocat', 'demo', 'https://github.com/octocat/demo', '[]', 5)",
            [],
        )
        .unwrap();
    connection
        .execute(
            "INSERT INTO github_issues \
             (project, repo, number, title, url, labels_json, author, updated_at) \
             VALUES ('p1', 'octocat/demo', 3, 't', 'u', '[]', NULL, 'x')",
            [],
        )
        .unwrap();

    for migration in &MIGRATIONS[before..] {
        connection.execute_batch(migration).unwrap();
    }

    let row: (String, String, String, String) = connection
        .query_row(
            "SELECT forge, host, path, web_url FROM forge_repo WHERE project = 'p1'",
            [],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
        )
        .unwrap();
    assert_eq!(
        row,
        (
            "github".to_owned(),
            "github.com".to_owned(),
            "octocat/demo".to_owned(),
            "https://github.com/octocat/demo".to_owned()
        )
    );
    let forge: String = connection
        .query_row(
            "SELECT forge FROM github_issues WHERE number = 3",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(forge, "github");
    let old: i64 = connection
        .query_row(
            "SELECT count(*) FROM sqlite_schema WHERE name = 'repo_github'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(old, 0);
}

/// Opens the schema of an earlier release, whose issue cache has no `forge_id`,
/// and checks the column arrives once, beside what the migrations add.
#[test]
fn the_issue_cache_of_an_earlier_release_gains_the_forge_id() {
    const RELEASED_SCHEMA: u32 = 26;
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("store.sqlite");
    let insert = "INSERT INTO github_issues \
                  (project, repo, number, title, url, labels_json, author, updated_at, forge) \
                  VALUES ('p1', 'octocat/demo', ?1, 't', 'u', '[]', NULL, 'x', 'github')";
    let id = |connection: &rusqlite::Connection, number: u32| -> Option<String> {
        connection
            .query_row(
                "SELECT forge_id FROM github_issues WHERE number = ?1",
                [number],
                |row| row.get(0),
            )
            .unwrap()
    };
    let connection = rusqlite::Connection::open(&path).unwrap();
    for migration in &MIGRATIONS[..RELEASED_SCHEMA as usize] {
        connection.execute_batch(migration).unwrap();
    }
    connection.execute(insert, [1]).unwrap();
    connection
        .pragma_update(None, "user_version", RELEASED_SCHEMA)
        .unwrap();
    drop(connection);

    drop(Store::open(&path).unwrap());

    let connection = rusqlite::Connection::open(&path).unwrap();
    let version: u32 = connection
        .pragma_query_value(None, "user_version", |row| row.get(0))
        .unwrap();
    assert_eq!(version, super::SCHEMA_VERSION);
    let added: u32 = connection
        .query_row(
            "SELECT count(*) FROM sqlite_schema
             WHERE type = 'table' AND name IN ('automation_pickup_runs', 'fleet_automations')",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(added, 2);
    assert_eq!(id(&connection, 1), None);
    connection.execute(insert, [2]).unwrap();
    connection
        .execute(
            "UPDATE github_issues SET forge_id = 'I_1' WHERE number = 1",
            [],
        )
        .unwrap();
    drop(connection);

    drop(Store::open(&path).unwrap());

    let connection = rusqlite::Connection::open(&path).unwrap();
    assert_eq!(id(&connection, 1).as_deref(), Some("I_1"));
    assert_eq!(id(&connection, 2), None);
}

/// A Fleet stamp at `revision`, as the store keeps one.
fn fleet_stamp(revision: u64) -> serde_json::Value {
    json!({"revision": revision, "deleted": false, "renewal": 3, "fresh": i64::MAX, "by": "k"})
}

/// Makes a store at `path` as it was before Issue links, with one Linear issue
/// and the items `0` and `4`, each stamped at that revision.
fn store_from_before_issue_links(path: &std::path::Path) {
    let connection = rusqlite::Connection::open(path).unwrap();
    let before = MIGRATIONS
        .iter()
        .position(|migration| *migration == crate::integrations::local::LOCAL_ISSUE_LINKS)
        .unwrap();
    assert_eq!(before, 26);
    for migration in &MIGRATIONS[..before] {
        connection.execute_batch(migration).unwrap();
    }
    connection
        .execute(
            "INSERT INTO linear_issues (account, id, identifier, team_id, team_key, title, \
             state_id, state_type, priority, url, updated_at, scopes) \
             VALUES ('a', 'i', 'ENG-1', 't', 'ENG', 'T', 's', 'unstarted', 0, 'u', 'x', 1)",
            [],
        )
        .unwrap();
    for revision in [0, 4] {
        connection
            .execute(
                "INSERT INTO fleet_items (item, stamp, account) VALUES (?1, ?2, 'a')",
                [revision.to_string(), fleet_stamp(revision).to_string()],
            )
            .unwrap();
    }
    connection
        .pragma_update(None, "user_version", u32::try_from(before).unwrap())
        .unwrap();
}

/// Opens the schema before Issue links were kept, and checks the table and the
/// issue cache's project column arrive with the cached issues still there, and
/// that a stamp left at revision 0 becomes 1 and changes in nothing else. A build
/// between two releases left the same schema version with the tables of issue
/// pickup beside it, which stay as they are.
#[test]
fn a_store_from_before_issue_links_gains_them_and_loses_its_stamps_at_zero() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("store.sqlite");
    store_from_before_issue_links(&path);
    let connection = rusqlite::Connection::open(&path).unwrap();
    super::tables::add(&connection).unwrap();
    let selected = "INSERT INTO fleet_automations (key, duty) VALUES ('k', '{}')";
    connection.execute(selected, []).unwrap();
    drop(connection);

    let store = Store::open(&path).unwrap();

    store
        .read(|db| {
            for (item, revision) in [("0", 1), ("4", 4)] {
                let read: String = db.query_row(
                    "SELECT stamp FROM fleet_items WHERE item = ?1 AND account = 'a'",
                    [item],
                    |row| row.get(0),
                )?;
                let read: serde_json::Value = serde_json::from_str(&read).unwrap();
                assert_eq!(read, fleet_stamp(revision), "none is stored at 0 any more");
            }
            let project: Option<String> =
                db.query_row("SELECT project_id FROM linear_issues", [], |row| row.get(0))?;
            assert_eq!(project, None);
            let picks: i64 =
                db.query_row("SELECT count(*) FROM issue_links", [], |row| row.get(0))?;
            assert_eq!(picks, 0);
            let kept: i64 = db.query_row("SELECT count(*) FROM fleet_automations", [], |row| {
                row.get(0)
            })?;
            assert_eq!(kept, 1);
            Ok(())
        })
        .unwrap();
}

/// Opens the schema before Kaneo's migration through the normal store migration, preserving existing identities.
#[test]
fn kaneo_migrates_the_previous_schema_without_changing_linear_accounts() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("store.sqlite");
    let connection = rusqlite::Connection::open(&path).unwrap();
    let before = MIGRATIONS
        .iter()
        .position(|migration| *migration == crate::integrations::kaneo::MIGRATION)
        .unwrap();
    for migration in &MIGRATIONS[..before] {
        connection.execute_batch(migration).unwrap();
    }
    connection.execute("INSERT INTO linear_accounts(id,organization_id,organization_name,url_key,viewer_id,viewer_name,access_expires_at,state,added_at) VALUES('00000000-0000-0000-0000-000000000001','org','Existing organization','existing','viewer','Existing viewer',42,'connected',1)",[]).unwrap();
    connection
        .pragma_update(None, "user_version", u32::try_from(before).unwrap())
        .unwrap();
    drop(connection);
    let store = Store::open(&path).unwrap();
    store
        .read(|db| {
            let version: u32 = db.pragma_query_value(None, "user_version", |row| row.get(0))?;
            assert_eq!(version, u32::try_from(MIGRATIONS.len()).unwrap());
            for table in ["kaneo_accounts", "kaneo_metadata", "kaneo_issues"] {
                let count: i64 =
                    db.query_row(&format!("SELECT count(*) FROM {table}"), [], |row| {
                        row.get(0)
                    })?;
                assert_eq!(count, 0);
            }
            let existing: (String, i64) = db.query_row(
                "SELECT viewer_name,access_expires_at FROM linear_accounts WHERE id='00000000-0000-0000-0000-000000000001'",
                [],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )?;
            assert_eq!(existing, ("Existing viewer".into(), 42));
            Ok(())
        })
        .unwrap();
}
