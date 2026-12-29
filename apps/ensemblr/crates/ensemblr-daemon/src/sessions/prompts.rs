//! Every prompt of a Session's timeline, however long (`ReadPrompts`):
//! what the app's rail ticks past the window a tab holds. One pass over
//! the Session's top-level prompts and texts reads only each row's `seq`
//! and `kind`; the bodies it needs, each prompt's and its first answer's,
//! are read by key after, so the rest stay on disk.

use std::sync::Arc;

use ensemblr_core::SessionId;
use ensemblr_core::timeline::{EntryKind, TimelineEntry, TimelineSeq};
use ensemblr_protocol::{Failure, Response, TimelinePrompt};
use rusqlite::{Connection, OptionalExtension as _, params};

use crate::shared::Shared;
use crate::store::StoreError;

/// The most characters of a prompt's text an answer carries.
const TEXT_MOST: usize = 300;

/// The most characters of a prompt's reply an answer carries.
const REPLY_MOST: usize = 600;

/// A Session's top-level prompts and texts, oldest first, without their
/// bodies. The kinds are `EntryKind::code`'s.
const MARKS: &str = "SELECT seq, kind FROM timeline \
     WHERE session = ?1 AND parent_call IS NULL AND kind IN ('user_prompt', 'text') \
     ORDER BY seq";

/// One row's body, by key.
const BODY: &str = "SELECT body FROM timeline WHERE session = ?1 AND seq = ?2";

/// Flushes pending entries in `shared` and reads `session`'s latest `command` prompt.
/// Returns no command when entries could not be persisted, so callers fail closed.
/// # Errors
/// Returns database or malformed timeline errors.
pub(crate) fn latest_live_command(
    shared: &Shared,
    session: SessionId,
    command: &str,
) -> Result<Option<String>, StoreError> {
    if shared.sessions.writer.flush(shared) {
        tracing::error!(%session, "couldn't persist prompts before judging factory command");
        return Ok(None);
    }
    shared
        .state
        .store()
        .read(|sql| latest_command(sql, session, command))
}

/// Returns the latest top-level prompt in `session` starting with the word `command`.
/// Reads full bodies from `sql`, preserving commands across restarts.
/// # Errors
/// Returns database or malformed timeline errors.
fn latest_command(
    sql: &Connection,
    session: SessionId,
    command: &str,
) -> Result<Option<String>, StoreError> {
    let mut statement = sql.prepare_cached("SELECT body FROM timeline WHERE session = ?1 AND parent_call IS NULL AND kind = 'user_prompt' ORDER BY seq DESC")?;
    let rows = statement.query_map(params![session.to_string()], |row| row.get::<_, String>(0))?;
    for row in rows {
        let entry: TimelineEntry = serde_json::from_str(&row?).map_err(|error| {
            tracing::error!(%session, %error, "couldn't read command prompt");
            rusqlite::Error::InvalidQuery
        })?;
        if let EntryKind::UserPrompt { text, .. } = entry.kind
            && text.split_whitespace().next() == Some(command)
        {
            return Ok(Some(text));
        }
    }
    Ok(None)
}

/// `ReadPrompts` → `Prompts`.
///
/// # Errors
///
/// `unknown_session`.
pub(crate) async fn read(shared: &Arc<Shared>, session: SessionId) -> Result<Response, Failure> {
    if shared.live.hub.session(session).is_none() {
        return Err(Failure::UnknownSession { session });
    }
    let reading = Arc::clone(shared);
    let answer = tokio::task::spawn_blocking(move || {
        reading.sessions.writer.flush(&reading);
        reading.state.store().read(|sql| prompts(sql, session))
    })
    .await;
    match answer {
        Ok(Ok(prompts)) => Ok(Response::Prompts { prompts }),
        Ok(Err(error)) => {
            tracing::error!(%session, %error, "couldn't read a timeline's prompts");
            Err(Failure::Internal)
        }
        Err(error) => {
            tracing::error!(%session, %error, "reading a timeline's prompts panicked");
            Err(Failure::Internal)
        }
    }
}

/// `session`'s prompts, oldest first, each with the first text after it
/// and before the next prompt. A row that doesn't read is left out.
fn prompts(sql: &Connection, session: SessionId) -> Result<Vec<TimelinePrompt>, StoreError> {
    let id = session.to_string();
    let mut marks = sql.prepare_cached(MARKS)?;
    let rows = marks.query_map(params![id], |row| {
        Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?))
    })?;
    // Each prompt's seq, and its reply's once one came.
    let mut found: Vec<(i64, Option<i64>)> = Vec::new();
    for row in rows {
        let (seq, kind) = row?;
        if kind == "user_prompt" {
            found.push((seq, None));
        } else if let Some(last) = found.last_mut().filter(|last| last.1.is_none()) {
            last.1 = Some(seq);
        }
    }
    let mut body = sql.prepare_cached(BODY)?;
    let mut entry = |seq: i64| -> Result<Option<TimelineEntry>, StoreError> {
        let Some(json) = body
            .query_row(params![id, seq], |row| row.get::<_, String>(0))
            .optional()?
        else {
            return Ok(None);
        };
        Ok(serde_json::from_str(&json)
            .inspect_err(|error| {
                tracing::warn!(%session, %error, "left out a timeline row that didn't read");
            })
            .ok())
    };
    let mut prompts = Vec::with_capacity(found.len());
    for (seq, reply) in found {
        let Some(EntryKind::UserPrompt { text, .. }) = entry(seq)?.map(|entry| entry.kind) else {
            continue;
        };
        let reply = match reply.map(&mut entry).transpose()?.flatten() {
            Some(TimelineEntry {
                kind: EntryKind::Text { text, .. },
                ..
            }) => start(&text, REPLY_MOST),
            _ => String::new(),
        };
        prompts.push(TimelinePrompt {
            seq: TimelineSeq(u64::try_from(seq).unwrap_or_default()),
            text: start(&text, TEXT_MOST),
            reply,
        });
    }
    Ok(prompts)
}

/// `text` from its first character that isn't blank, at most `most`
/// characters of it.
fn start(text: &str, most: usize) -> String {
    text.trim_start().chars().take(most).collect()
}

#[cfg(test)]
mod tests {
    use ensemblr_core::SessionId;
    use ensemblr_core::timeline::{EntryKind, TimelineEntry, TimelineSeq};

    use super::prompts;
    use crate::store::{Store, TimelineRow};

    fn session() -> SessionId {
        "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d01".parse().unwrap()
    }

    fn entry(seq: u64, kind: EntryKind) -> TimelineEntry {
        TimelineEntry {
            seq: TimelineSeq(seq),
            turn: 1,
            at: 0,
            parent_call: None,
            kind,
        }
    }

    fn prompt(seq: u64, text: &str) -> TimelineEntry {
        entry(
            seq,
            EntryKind::UserPrompt {
                text: text.to_owned(),
                steered: false,
                tokens: Vec::new(),
                tray: Vec::new(),
                linked: Vec::new(),
                checkpoint: None,
                prompt_id: None,
                continued_by: None,
            },
        )
    }

    fn said(seq: u64, text: &str) -> TimelineEntry {
        entry(
            seq,
            EntryKind::Text {
                text: text.to_owned(),
                incomplete: false,
            },
        )
    }

    fn store(entries: &[TimelineEntry]) -> (tempfile::TempDir, Store) {
        let dir = tempfile::tempdir().unwrap();
        let mut store = Store::open(&dir.path().join("ensemblr.db")).unwrap();
        let rows: Vec<_> = entries
            .iter()
            .map(|entry| TimelineRow::new(session(), entry).unwrap())
            .collect();
        store.append_timeline(&rows).unwrap();
        (dir, store)
    }

    #[test]
    fn every_prompt_reads_back_with_the_first_answer_after_it() {
        let subagent = TimelineEntry {
            parent_call: Some("c1".to_owned()),
            ..said(3, "a Subagent's words")
        };
        let (_dir, store) = store(&[
            prompt(1, "\n\n  Fix the band\nand the dock"),
            entry(
                2,
                EntryKind::Thinking {
                    text: "hm".to_owned(),
                    incomplete: false,
                },
            ),
            subagent,
            said(4, "Fixed it."),
            said(5, "Anything else?"),
            prompt(6, "Ship it"),
            prompt(7, &"long ".repeat(200)),
            said(8, &"word ".repeat(200)),
        ]);

        let read = store.read(|sql| prompts(sql, session())).unwrap();

        let got: Vec<_> = read
            .iter()
            .map(|prompt| (prompt.seq.0, prompt.text.len(), prompt.reply.len()))
            .collect();
        assert_eq!(got, [(1, 25, 9), (6, 7, 0), (7, 300, 600)]);
        assert_eq!(read[0].text, "Fix the band\nand the dock");
        assert_eq!(read[0].reply, "Fixed it.");
    }

    #[test]
    fn latest_factory_command_survives_reopening_and_ignores_prefixes() {
        let (dir, store) = store(&[
            prompt(1, "/factory:maintain explore"),
            prompt(2, "continue"),
            prompt(3, "/factory:maintain-other implement"),
            prompt(4, "Please run /factory:maintain implement"),
        ]);
        assert_eq!(
            store
                .read(|sql| super::latest_command(sql, session(), "/factory:maintain"))
                .unwrap()
                .as_deref(),
            Some("/factory:maintain explore")
        );
        drop(store);
        let reopened = Store::open(&dir.path().join("ensemblr.db")).unwrap();
        assert_eq!(
            reopened
                .read(|sql| super::latest_command(sql, session(), "/factory:maintain"))
                .unwrap()
                .as_deref(),
            Some("/factory:maintain explore")
        );
    }

    #[test]
    fn the_latest_factory_command_replaces_an_earlier_explore() {
        let (_dir, store) = store(&[
            prompt(1, "/factory:maintain explore"),
            prompt(2, "/factory:maintain implement"),
            prompt(3, "continue"),
        ]);
        assert_eq!(
            store
                .read(|sql| super::latest_command(sql, session(), "/factory:maintain"))
                .unwrap()
                .as_deref(),
            Some("/factory:maintain implement")
        );
    }

    #[test]
    fn a_timeline_without_prompts_reads_none() {
        let (_dir, store) = store(&[said(1, "Hello")]);

        let read = store.read(|sql| prompts(sql, session())).unwrap();

        assert_eq!(read, Vec::<ensemblr_protocol::TimelinePrompt>::new());
    }
}
