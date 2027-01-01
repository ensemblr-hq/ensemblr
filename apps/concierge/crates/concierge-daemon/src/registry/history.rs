//! Reading what Tasks said: a page of one Task's history, with who sent
//! each message, a search across them all, and what a Task's actor starts
//! with from its history.

use concierge_core::{Harness, TaskId};
use concierge_event::{Author, Event, Hlc, TaskActivity};
use concierge_protocol::{
    EntryId, Failure, FailureKind, HistoryCursor, HistoryPage, SearchHit, SnippetPart,
};
use concierge_store::{MAX_PAGE, Reader, StoreError};

use super::{Registry, internal, roots_of, unknown_task};
use crate::task::record;

impl Registry {
    /// A page of `task`'s history, newest first.
    pub(crate) async fn history(
        &self,
        task: TaskId,
        before: Option<HistoryCursor>,
        limit: u32,
    ) -> Result<HistoryPage, Failure> {
        let before = match before {
            Some(token) => Some(record::parse_cursor(&token).ok_or_else(|| {
                Failure::new(
                    FailureKind::InvalidRequest,
                    "Couldn't load more. Reopen the Task.",
                )
            })?),
            None => None,
        };
        let limit = usize::try_from(limit).unwrap_or(MAX_PAGE).min(MAX_PAGE);
        let layout = self.shared.layout.clone();
        let this = self
            .shared
            .store
            .stream_of(&concierge_store::Thing::Task(task));
        let (page, accesses, roots, senders, own) = self
            .shared
            .store
            .read(move |reader| {
                let Some(roots) = roots_of(reader, &layout, this, task)? else {
                    return Ok(None);
                };
                let page = reader.history(task, before, limit)?;
                let changes = record::access::changes(&page.entries);
                let accesses = record::access::accesses_before(reader, task, &changes)?;
                let senders = record::Senders::of(reader.other_accounts_machines()?);
                let own = reader.own_streams()?;
                Ok(Some((page, accesses, roots, senders, own)))
            })
            .await
            .map_err(|error| internal(&error))?
            .ok_or_else(|| unknown_task(task))?;
        let shown = record::page(&page, &accesses, record::PAGE_BUDGET, &roots, &senders);
        Ok(HistoryPage {
            entries: shown
                .entries
                .into_iter()
                .map(|entry| {
                    let here = own.contains(&entry.id.machine);
                    record::failed_here(entry, here)
                })
                .collect(),
            older: shown.older,
        })
    }

    /// The best matches for `query` across every Task's history. A query
    /// with no searchable words matches nothing.
    pub(crate) async fn search(
        &self,
        query: String,
        limit: u32,
    ) -> Result<Vec<SearchHit>, Failure> {
        let limit = usize::try_from(limit).unwrap_or(MAX_PAGE).min(MAX_PAGE);
        // The store returns at least one hit whatever it is asked for.
        if limit == 0 {
            return Ok(Vec::new());
        }
        let hits = self
            .shared
            .store
            .read(move |reader| reader.search(&query, limit))
            .await
            .map_err(|error| internal(&error))?;
        Ok(hits.into_iter().map(search_hit).collect())
    }
}

fn search_hit(hit: concierge_store::SearchHit) -> SearchHit {
    SearchHit {
        task: hit.task,
        entry: record::entry_id(hit.event),
        at: hit.at.wall_millis(),
        snippet: hit
            .snippet
            .into_iter()
            .map(|part| match part {
                concierge_store::SnippetPart::Text(text) => SnippetPart::Text(text),
                concierge_store::SnippetPart::Match(text) => SnippetPart::Match(text),
            })
            .collect(),
    }
}

/// What a Task's actor starts with from its history.
pub(super) struct Facts {
    /// The newest entry in it.
    pub(super) last_entry: Option<EntryId>,
    /// The reading of the history's clock at its newest event.
    pub(super) last_at: Hlc,
    /// Whether the Task's harness ever worked on it, which means its
    /// session exists to resume.
    pub(super) resume: bool,
}

/// What `task`'s actor starts with from its history.
pub(super) fn facts(reader: &Reader, task: TaskId, harness: Harness) -> Result<Facts, StoreError> {
    let mut facts = Facts {
        last_entry: None,
        last_at: Hlc::ZERO,
        resume: false,
    };
    let mut before = None;
    loop {
        let page = reader.history(task, before, MAX_PAGE)?;
        for recorded in &page.entries {
            facts.last_at = facts.last_at.max(recorded.at);
            if facts.last_entry.is_none() {
                facts.last_entry = record::shown_id(recorded);
            }
            if counts_as_work(&recorded.event, harness) {
                // The newest entry comes no later than the newest activity.
                facts.resume = true;
                return Ok(facts);
            }
        }
        match page.older {
            Some(older) => before = Some(older),
            None => return Ok(facts),
        }
    }
}

/// Whether `event` says the Task's harness worked on it, so that its session
/// exists to resume. Claude Code keeps its session from the first message
/// written to it. Codex keeps a thread, and Pi writes its session file, only
/// once it takes a message, which only what the model did shows: an answer,
/// a tool call and what came of it. The user's message doesn't, and
/// neither does a notice, such as the one a turn the Harness refused to
/// start leaves (ADR 0087, ADR 0089).
fn counts_as_work(event: &Event, harness: Harness) -> bool {
    match event {
        Event::Activity(
            TaskActivity::Message {
                author: Author::User,
                ..
            }
            | TaskActivity::Notice { .. },
        ) => harness == Harness::ClaudeCode,
        Event::Activity(_) => true,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use concierge_core::{Harness, TaskId};
    use concierge_event::{Author, Event, TaskActivity};

    use super::counts_as_work;

    fn task() -> TaskId {
        "0190f0e2-6c1e-7b1a-9f00-000000000001".parse().unwrap()
    }

    fn message(author: Author) -> Event {
        Event::Activity(TaskActivity::Message {
            task: task(),
            author,
            text: "hi".to_owned(),
            attachments: Vec::new(),
            mentions: Vec::new(),
            subagent: None,
        })
    }

    #[test]
    fn only_what_the_model_did_proves_a_codex_or_pi_session() {
        let notice = Event::Activity(TaskActivity::Notice {
            task: task(),
            text: "Pi couldn't start the turn: No API key found.".to_owned(),
            remedy: None,
            cause: None,
        });
        let called = Event::Activity(TaskActivity::ToolCalled {
            task: task(),
            call: "call-1".to_owned(),
            tool: "Bash".to_owned(),
            input: "{}".to_owned(),
            subagent: None,
        });

        for harness in [Harness::Codex, Harness::Pi] {
            assert!(!counts_as_work(&message(Author::User), harness));
            assert!(!counts_as_work(&notice, harness));
            assert!(counts_as_work(&message(Author::Claude), harness));
            assert!(counts_as_work(&called, harness));
        }
        assert!(counts_as_work(&message(Author::User), Harness::ClaudeCode));
        assert!(counts_as_work(&notice, Harness::ClaudeCode));
    }
}
