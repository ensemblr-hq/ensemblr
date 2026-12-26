//! A Session's timeline read back from the store, a page at a time
//! (phase 6, Builder C; ADR 0108): `ReadTimeline` answers the entries
//! before a point, after one (phase 8, for a window coming back down), or
//! the latest, newest last, from one indexed query on `timeline`'s key,
//! so a 10,000-entry transcript's first page is one query of 100 rows and
//! the daemon never holds more than a page of it. Whether entries lie
//! past the page on either side is one more row of the key each. Entries
//! the writer still holds are in the page too: the read writes them
//! first.

use std::sync::Arc;

use ensemblr_core::SessionId;
use ensemblr_core::timeline::{TimelineEntry, TimelineSeq};
use ensemblr_protocol::{Failure, Response, TimelinePage};
use rusqlite::{Connection, params};

use crate::shared::Shared;
use crate::store::StoreError;

/// The most entries one page holds.
pub(crate) const PAGE_MAX: u32 = 500;

/// The most a page's entries may weigh, as their stored JSON, past its
/// first: a page stays well under a frame's 16 MiB, so the connection
/// that reads it never has to drop.
const PAGE_BYTES: usize = 4 << 20;

/// A page, newest first: a range of `timeline`'s primary key, read
/// backwards, so its cost is the page's whatever the transcript's length.
const PAGE: &str = "SELECT body FROM timeline WHERE session = ?1 AND seq < ?2 ORDER BY seq DESC";

/// A page after a point, oldest first: the same range read forwards.
const PAGE_AFTER: &str =
    "SELECT body FROM timeline WHERE session = ?1 AND seq > ?2 ORDER BY seq ASC";

/// Whether an entry follows a point.
const ANY_AFTER: &str = "SELECT EXISTS (SELECT 1 FROM timeline WHERE session = ?1 AND seq > ?2)";

/// Whether an entry precedes a point.
const ANY_BEFORE: &str = "SELECT EXISTS (SELECT 1 FROM timeline WHERE session = ?1 AND seq < ?2)";

/// Whether a Session's (`?1`) timeline holds more than what setting it up
/// leaves there before its first message: a change of its modes, or of its
/// linked directories.
const USED: &str = "SELECT EXISTS (SELECT 1 FROM timeline WHERE session = ?1
     AND (kind <> 'notice' OR COALESCE(json_extract(body, '$.kind.notice.code'), '')
          NOT IN ('modes_changed', 'linked_directories_applied')))";

/// Which page `ReadTimeline` asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Page {
    /// The latest.
    Latest,
    /// The entries before this one.
    Before(TimelineSeq),
    /// The entries after this one.
    After(TimelineSeq),
}

impl Page {
    /// The page `before` and `after` ask for.
    ///
    /// # Errors
    ///
    /// `invalid_request` when both are set.
    pub(crate) fn of(
        before: Option<TimelineSeq>,
        after: Option<TimelineSeq>,
    ) -> Result<Self, Failure> {
        match (before, after) {
            (None, None) => Ok(Self::Latest),
            (Some(before), None) => Ok(Self::Before(before)),
            (None, Some(after)) => Ok(Self::After(after)),
            (Some(_), Some(_)) => Err(Failure::InvalidRequest {
                field: "after".to_owned(),
            }),
        }
    }
}

/// `ReadTimeline` → `Timeline`.
///
/// # Errors
///
/// `unknown_session`; `invalid_request` for a `limit` of 0 or over 500.
pub(crate) async fn read(
    shared: &Arc<Shared>,
    session: SessionId,
    at: Page,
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
            .read(|sql| page(sql, session, at, limit))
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

/// Whether nothing has been said in `session` of `shared` yet, its waiting
/// entries written first: its timeline is empty but for what setting it up
/// notes.
///
/// # Errors
///
/// `internal` when the timeline can't be read.
pub(crate) async fn unused(shared: &Arc<Shared>, session: SessionId) -> Result<bool, Failure> {
    let reading = Arc::clone(shared);
    let answer = tokio::task::spawn_blocking(move || {
        super::flush_timeline(&reading);
        reading.state.store().read(|sql| {
            let used: bool = sql
                .prepare_cached(USED)?
                .query_row([session.to_string()], |row| row.get(0))?;
            Ok(!used)
        })
    })
    .await;
    match answer {
        Ok(Ok(unused)) => Ok(unused),
        Ok(Err(error)) => {
            tracing::error!(%session, %error, "couldn't read whether a chat was used");
            Err(Failure::Internal)
        }
        Err(error) => {
            tracing::error!(%session, %error, "reading whether a chat was used panicked");
            Err(Failure::Internal)
        }
    }
}

/// `session`'s page `at`, at most `limit` entries, oldest first, and
/// whether entries lie past it on each side: one entry read past the page in
/// the query's direction, or a page cut at its byte budget, says so. A row
/// that doesn't read, as one a newer daemon wrote, is left out and logged.
fn page(
    sql: &Connection,
    session: SessionId,
    at: Page,
    limit: u32,
) -> Result<TimelinePage, StoreError> {
    let seq = |seq: TimelineSeq| i64::try_from(seq.0).unwrap_or(i64::MAX);
    let (query, from) = match at {
        Page::Latest => (PAGE, i64::MAX),
        Page::Before(before) => (PAGE, seq(before)),
        Page::After(after) => (PAGE_AFTER, seq(after)),
    };
    let (mut entries, cut) = rows(sql, session, query, from, limit)?;
    let beyond = cut || entries.len() > limit as usize;
    entries.truncate(limit as usize);
    if !matches!(at, Page::After(_)) {
        entries.reverse();
    }
    let any = |query: &str, from: Option<&TimelineEntry>| -> Result<bool, StoreError> {
        let Some(from) = from else {
            return Ok(false);
        };
        let mut select = sql.prepare_cached(query)?;
        Ok(
            select.query_row(params![session.to_string(), seq(from.seq)], |row| {
                row.get(0)
            })?,
        )
    };
    let (more, more_after) = match at {
        Page::Latest => (beyond, false),
        Page::Before(_) => (beyond, any(ANY_AFTER, entries.last())?),
        Page::After(_) => (any(ANY_BEFORE, entries.first())?, beyond),
    };
    Ok(TimelinePage {
        entries,
        more,
        more_after,
    })
}

/// Up to `limit + 1` entries of `session` from `from`, as `query` reads
/// them from `sql`, and whether they stopped short at [`PAGE_BYTES`]. A row
/// that doesn't read takes no place among them.
fn rows(
    sql: &Connection,
    session: SessionId,
    query: &str,
    from: i64,
    limit: u32,
) -> Result<(Vec<TimelineEntry>, bool), StoreError> {
    let mut select = sql.prepare_cached(query)?;
    let rows = select.query_map(params![session.to_string(), from], |row| {
        row.get::<_, String>(0)
    })?;
    let mut entries = Vec::new();
    let mut bytes = 0;
    for body in rows {
        if entries.len() > limit as usize {
            break;
        }
        let body = body?;
        bytes += body.len();
        if bytes > PAGE_BYTES && !entries.is_empty() {
            return Ok((entries, true));
        }
        match serde_json::from_str::<TimelineEntry>(&body) {
            Ok(entry) => entries.push(entry),
            Err(error) => {
                tracing::warn!(%session, %error, "left out a timeline row that didn't read");
            }
        }
    }
    Ok((entries, false))
}

#[cfg(test)]
mod tests {
    use ensemblr_core::SessionId;
    use ensemblr_core::timeline::{EntryKind, TimelineEntry, TimelineSeq};
    use ensemblr_protocol::TimelinePage;

    use super::{PAGE, Page, page};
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
        let at = before.map_or(Page::Latest, |seq| Page::Before(TimelineSeq(seq)));
        store.read(|sql| page(sql, session(1), at, limit)).unwrap()
    }

    fn read_after(store: &Store, after: u64, limit: u32) -> TimelinePage {
        let at = Page::After(TimelineSeq(after));
        store.read(|sql| page(sql, session(1), at, limit)).unwrap()
    }

    fn seqs(page: &TimelinePage) -> Vec<u64> {
        page.entries.iter().map(|entry| entry.seq.0).collect()
    }

    #[test]
    fn a_page_of_big_entries_stops_at_its_byte_budget_and_fits_a_frame() {
        let dir = tempfile::tempdir().unwrap();
        let mut store = Store::open(&dir.path().join("ensemblr.db")).unwrap();
        let big = |seq: u64| TimelineEntry {
            kind: EntryKind::Text {
                text: "x".repeat(1 << 20),
                incomplete: false,
            },
            ..entry(seq)
        };
        let rows: Vec<_> = (1..=30)
            .map(|seq| TimelineRow::new(session(1), &big(seq)).unwrap())
            .collect();
        store.append_timeline(&rows).unwrap();

        let page = read(&store, None, 100);
        let older = read(&store, Some(page.entries[0].seq.0), 100);

        let frame = ensemblr_protocol::ServerFrame::Response {
            id: ensemblr_protocol::RequestId(1),
            outcome: ensemblr_protocol::Outcome::Ok(ensemblr_protocol::Response::Timeline {
                page: page.clone(),
            }),
        };
        let encoded = serde_json::to_vec(&frame).unwrap().len();
        assert!(
            encoded < ensemblr_protocol::frame::MAX_FRAME as usize,
            "{encoded}"
        );
        assert!(page.more);
        assert_eq!(page.entries.last().unwrap().seq, TimelineSeq(30));
        // The next page back ends where this one starts.
        assert_eq!(
            older.entries.last().unwrap().seq.0 + 1,
            page.entries[0].seq.0
        );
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
    fn pages_come_back_down_after_a_point_and_say_whats_on_each_side() {
        let (_dir, store) = store(7);

        let middle = read_after(&store, 2, 3);
        let last = read_after(&store, 5, 3);
        let past = read_after(&store, 7, 3);
        let earlier = read(&store, Some(4), 2);

        assert_eq!(
            (seqs(&middle), middle.more, middle.more_after),
            (vec![3, 4, 5], true, true)
        );
        assert_eq!(
            (seqs(&last), last.more, last.more_after),
            (vec![6, 7], true, false)
        );
        assert_eq!(
            (seqs(&past), past.more, past.more_after),
            (vec![], false, false)
        );
        assert_eq!((seqs(&earlier), earlier.more_after), (vec![2, 3], true));
        assert!(!read(&store, None, 3).more_after);
    }

    #[test]
    fn a_page_asked_both_before_and_after_a_point_is_refused() {
        let at = Page::of(Some(TimelineSeq(9)), Some(TimelineSeq(2)));

        assert!(matches!(
            at,
            Err(ensemblr_protocol::Failure::InvalidRequest { .. })
        ));
        assert_eq!(Page::of(None, None), Ok(Page::Latest));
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
    fn a_row_that_doesnt_read_inside_a_page_hides_nothing_past_it() {
        let (_dir, mut store) = store(4);
        store
            .local(|sql| {
                sql.execute(
                    "UPDATE timeline SET body = '{}' WHERE session = ?1 AND seq = 3",
                    [session(1).to_string()],
                )?;
                Ok(())
            })
            .unwrap();

        let before = read(&store, None, 2);
        let after = read_after(&store, 1, 1);

        assert_eq!(seqs(&before), [2, 4]);
        assert!(before.more);
        assert_eq!(seqs(&after), [2]);
        assert!(after.more_after);
    }

    #[test]
    fn a_page_is_one_range_of_the_primary_key_whatever_the_length() {
        let (_dir, store) = store(10_000);

        let plan: Vec<String> = store
            .read(|sql| {
                let mut explain = sql.prepare(&format!("EXPLAIN QUERY PLAN {PAGE}"))?;
                let rows = explain
                    .query_map(rusqlite::params![session(1).to_string(), i64::MAX], |row| {
                        row.get::<_, String>(3)
                    })?;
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
