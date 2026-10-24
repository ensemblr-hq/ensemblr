//! A Session's timeline read back from the store, a page at a time
//! (phase 6, Builder C; ADR 0108): `ReadTimeline` answers the entries
//! before a point, or the latest, newest last, from one indexed query on
//! `timeline`'s key, so a 10,000-entry transcript's first page is one
//! query of 100 rows and the daemon never holds more than a page of it.
//! Entries the writer still holds are in the page too: the read writes
//! them first.

use std::sync::Arc;

use ensemblr_core::SessionId;
use ensemblr_core::timeline::{TimelineEntry, TimelineSeq};
use ensemblr_protocol::{Failure, Response, TimelinePage};
use rusqlite::{Connection, params};

use crate::shared::Shared;
use crate::store::StoreError;

/// The most entries one page holds.
pub(crate) const PAGE_MAX: u32 = 500;

/// A page, newest first: a range of `timeline`'s primary key, read
/// backwards, so its cost is the page's whatever the transcript's length.
const PAGE: &str =
    "SELECT body FROM timeline WHERE session = ?1 AND seq < ?2 ORDER BY seq DESC LIMIT ?3";

/// `ReadTimeline` → `Timeline`.
///
/// # Errors
///
/// `unknown_session`; `invalid_request` for a `limit` of 0 or over 500.
pub(crate) async fn read(
    shared: &Arc<Shared>,
    session: SessionId,
    before: Option<TimelineSeq>,
    limit: u32,
) -> Result<Response, Failure> {
    if limit == 0 || limit > PAGE_MAX {
        return Err(Failure::InvalidRequest {
            field: "limit".to_owned(),
        });
    }
    if shared.live.hub.session(session).is_none() {
        return Err(Failure::UnknownSession { session });
    }
    let reading = Arc::clone(shared);
    let answer = tokio::task::spawn_blocking(move || {
        reading.sessions.writer.flush(&reading);
        reading
            .state
            .store()
            .read(|sql| page(sql, session, before, limit))
    })
    .await;
    match answer {
        Ok(Ok(page)) => Ok(Response::Timeline { page }),
        Ok(Err(error)) => {
            tracing::error!(%session, %error, "couldn't read a timeline");
            Err(Failure::Internal)
        }
        Err(error) => {
            tracing::error!(%session, %error, "reading a timeline panicked");
            Err(Failure::Internal)
        }
    }
}

/// `session`'s latest `limit` entries before `before`, oldest first, and
/// whether older ones exist. A row that doesn't read, as one a newer
/// daemon wrote, is left out and logged.
fn page(
    sql: &Connection,
    session: SessionId,
    before: Option<TimelineSeq>,
    limit: u32,
) -> Result<TimelinePage, StoreError> {
    let before = before.map_or(i64::MAX, |seq| i64::try_from(seq.0).unwrap_or(i64::MAX));
    let mut select = sql.prepare_cached(PAGE)?;
    let rows = select.query_map(
        params![session.to_string(), before, i64::from(limit) + 1],
        |row| row.get::<_, String>(0),
    )?;
    let mut entries = Vec::new();
    for body in rows {
        let body = body?;
        match serde_json::from_str::<TimelineEntry>(&body) {
            Ok(entry) => entries.push(entry),
            Err(error) => {
                tracing::warn!(%session, %error, "left out a timeline row that didn't read");
            }
        }
    }
    let more = entries.len() > limit as usize;
    entries.truncate(limit as usize);
    entries.reverse();
    Ok(TimelinePage { entries, more })
}

#[cfg(test)]
mod tests {
    use ensemblr_core::SessionId;
    use ensemblr_core::timeline::{EntryKind, TimelineEntry, TimelineSeq};
    use ensemblr_protocol::TimelinePage;

    use super::{PAGE, page};
    use crate::store::{Store, TimelineRow};

    fn session(n: u8) -> SessionId {
        format!("0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d{n:02x}")
            .parse()
            .unwrap()
    }

    fn entry(seq: u64) -> TimelineEntry {
        TimelineEntry {
            seq: TimelineSeq(seq),
            turn: 1,
            at: 0,
            parent_call: None,
            kind: EntryKind::Text {
                text: format!("entry {seq}"),
                incomplete: false,
            },
        }
    }

    /// A store holding `count` entries of Session 1 and one of Session 2.
    fn store(count: u64) -> (tempfile::TempDir, Store) {
        let dir = tempfile::tempdir().unwrap();
        let mut store = Store::open(&dir.path().join("ensemblr.db")).unwrap();
        let mut rows: Vec<_> = (1..=count)
            .map(|seq| TimelineRow::new(session(1), &entry(seq)).unwrap())
            .collect();
        rows.push(TimelineRow::new(session(2), &entry(1)).unwrap());
        store.append_timeline(&rows).unwrap();
        (dir, store)
    }

    fn read(store: &Store, before: Option<u64>, limit: u32) -> TimelinePage {
        store
            .read(|sql| page(sql, session(1), before.map(TimelineSeq), limit))
            .unwrap()
    }

    fn seqs(page: &TimelinePage) -> Vec<u64> {
        page.entries.iter().map(|entry| entry.seq.0).collect()
    }

    #[test]
    fn an_empty_timeline_reads_as_an_empty_last_page() {
        let (_dir, store) = store(0);

        let page = read(&store, None, 100);

        assert_eq!((seqs(&page), page.more), (vec![], false));
    }

    #[test]
    fn pages_go_back_newest_last_until_the_first_entry() {
        let (_dir, store) = store(7);

        let latest = read(&store, None, 3);
        let earlier = read(&store, Some(5), 3);
        let first = read(&store, Some(2), 3);

        assert_eq!((seqs(&latest), latest.more), (vec![5, 6, 7], true));
        assert_eq!((seqs(&earlier), earlier.more), (vec![2, 3, 4], true));
        assert_eq!((seqs(&first), first.more), (vec![1], false));
        assert_eq!(latest.entries[0], entry(5));
    }

    #[test]
    fn a_timeline_of_exact_pages_says_when_none_is_left() {
        let (_dir, store) = store(6);

        let latest = read(&store, None, 3);
        let first = read(&store, Some(4), 3);

        assert_eq!((seqs(&latest), latest.more), (vec![4, 5, 6], true));
        assert_eq!((seqs(&first), first.more), (vec![1, 2, 3], false));
        assert_eq!(seqs(&read(&store, Some(1), 3)), Vec::<u64>::new());
    }

    #[test]
    fn before_past_the_end_reads_the_latest() {
        let (_dir, store) = store(4);

        let past = read(&store, Some(u64::MAX), 10);

        assert_eq!((seqs(&past), past.more), (vec![1, 2, 3, 4], false));
    }

    #[test]
    fn a_row_that_doesnt_read_is_left_out() {
        let (_dir, mut store) = store(2);
        store
            .local(|sql| {
                sql.execute(
                    "INSERT INTO timeline (session, seq, turn, kind, body, at)
                     VALUES (?1, 3, 1, 'from_the_future', '{\"kind\":{\"type\":\"new\"}}', 0)",
                    [session(1).to_string()],
                )?;
                Ok(())
            })
            .unwrap();

        let page = read(&store, None, 10);

        assert_eq!(seqs(&page), [1, 2]);
    }

    #[test]
    fn a_page_is_one_range_of_the_primary_key_whatever_the_length() {
        let (_dir, store) = store(10_000);

        let plan: Vec<String> = store
            .read(|sql| {
                let mut explain = sql.prepare(&format!("EXPLAIN QUERY PLAN {PAGE}"))?;
                let rows = explain.query_map(
                    rusqlite::params![session(1).to_string(), i64::MAX, 101],
                    |row| row.get::<_, String>(3),
                )?;
                Ok(rows.collect::<Result<_, _>>()?)
            })
            .unwrap();
        let page = read(&store, None, 100);

        assert_eq!(plan.len(), 1, "{plan:?}");
        assert!(plan[0].contains("USING PRIMARY KEY"), "{plan:?}");
        assert_eq!(seqs(&page), (9_901..=10_000).collect::<Vec<_>>());
        assert!(page.more);
    }
}
