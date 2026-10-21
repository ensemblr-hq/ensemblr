//! Reading what Tasks said: a page of one Task's history, with who sent
//! each message, and a search across them all.

use concierge_core::TaskId;
use concierge_protocol::{
    Failure, FailureKind, HistoryCursor, HistoryPage, SearchHit, SnippetPart,
};
use concierge_store::MAX_PAGE;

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
                    "That history cursor didn't come from this daemon.",
                )
            })?),
            None => None,
        };
        let limit = usize::try_from(limit).unwrap_or(MAX_PAGE).min(MAX_PAGE);
        let layout = self.shared.layout.clone();
        let this = self.shared.store.machine();
        let (page, accesses, roots, senders) = self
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
                Ok(Some((page, accesses, roots, senders)))
            })
            .await
            .map_err(|error| internal(&error))?
            .ok_or_else(|| unknown_task(task))?;
        Ok(record::page(
            &page,
            &accesses,
            record::PAGE_BUDGET,
            &roots,
            &senders,
        ))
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
