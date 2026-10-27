//! The cache's syncs (plan §1.2 Sync scopes): one scope of one account,
//! pages of 100, most recently updated first, up to its cap; a sync that
//! reached the end of the list prunes the rows it didn't see from that
//! scope. One sync per account and scope runs at a time; a second asks
//! joins it. Nothing here runs unless something asked (ADR 0108).

use std::collections::HashSet;
use std::sync::Arc;
use std::time::{Duration, Instant};

use ensemblr_core::integrations::LinearAccountId;
use ensemblr_linear::model::IssuesPage;
use ensemblr_linear::queries;
use ensemblr_protocol::LinearScope;
use serde_json::{Value, json};
use tokio::sync::watch;

use super::problem::Problem;
use super::{cache, call};
use crate::integrations::local::{SCOPE_STARTED, SCOPE_UNSTARTED, SCOPE_WINDOW};
use crate::shared::Shared;
use crate::state::lock;

/// How old a scope may be before a read syncs it again.
pub(super) const STALE: Duration = Duration::from_mins(5);

/// One page's size.
const PAGE: usize = 100;

/// An account's scope.
pub(crate) type Key = (LinearAccountId, LinearScope);

/// How a sync went: whether the cache changed.
pub(crate) type Outcome = Result<bool, Problem>;

/// A scope's bit, its filter and its cap.
fn shape(scope: LinearScope) -> (i64, Value, usize) {
    match scope {
        LinearScope::Unstarted => (
            SCOPE_UNSTARTED,
            json!({"state": {"type": {"in": ["backlog", "unstarted"]}}}),
            500,
        ),
        LinearScope::Started => (
            SCOPE_STARTED,
            json!({"state": {"type": {"in": ["started"]}}}),
            500,
        ),
        LinearScope::Window => (SCOPE_WINDOW, Value::Null, 250),
    }
}

/// Removes its sync from the ones running however its future ends.
struct Running<'a> {
    shared: &'a Shared,
    key: Key,
    armed: bool,
}

impl Drop for Running<'_> {
    fn drop(&mut self) {
        if self.armed {
            lock(&self.shared.integrations.linear.syncs).remove(&self.key);
        }
    }
}

impl Running<'_> {
    /// Publishes before removing the entry, under the same lock, so a
    /// forced joiner cannot join this completed sync twice.
    fn publish(mut self, sender: &watch::Sender<Option<Outcome>>, outcome: Outcome) {
        let mut syncs = lock(&self.shared.integrations.linear.syncs);
        sender.send_replace(Some(outcome));
        syncs.remove(&self.key);
        self.armed = false;
    }
}

/// Syncs `scope` of `account`, or joins the sync of it that runs.
pub(super) async fn sync(
    shared: &Arc<Shared>,
    account: LinearAccountId,
    scope: LinearScope,
) -> Outcome {
    one(shared, account, scope).await.0
}

/// Runs one refresh request. The bool says this call joined one that had
/// already started.
async fn one(
    shared: &Arc<Shared>,
    account: LinearAccountId,
    scope: LinearScope,
) -> (Outcome, bool) {
    let key = (account, scope);
    let (joined, sender) = {
        let mut syncs = lock(&shared.integrations.linear.syncs);
        if let Some(running) = syncs.get(&key) {
            (Some(running.clone()), None)
        } else {
            let (sender, receiver) = watch::channel(None);
            syncs.insert(key, receiver);
            (None, Some(sender))
        }
    };
    if let Some(mut joined) = joined {
        let outcome = match joined.wait_for(Option::is_some).await {
            Ok(outcome) => outcome.unwrap_or(Err(Problem::Unreachable)),
            Err(_) => Err(Problem::Unreachable),
        };
        return (outcome, true);
    }
    let running = Running {
        shared,
        key,
        armed: true,
    };
    let outcome = run(shared, account, scope).await;
    if scope == LinearScope::Unstarted {
        let failure = outcome
            .err()
            .and_then(|problem| serde_json::to_string(&problem.linear()).ok());
        if let Err(error) = cache::put_source(shared, account, failure.as_deref()) {
            tracing::warn!(%error, "couldn't record a Linear sync");
        }
    }
    if outcome.is_ok() {
        lock(&shared.integrations.linear.synced).insert(key, Instant::now());
    }
    match sender {
        Some(sender) => running.publish(&sender, outcome),
        None => drop(running),
    }
    (outcome, false)
}

/// Forces a sync after any older one this request had to join.
async fn forced(shared: &Arc<Shared>, account: LinearAccountId, scope: LinearScope) -> Outcome {
    let (outcome, joined) = one(shared, account, scope).await;
    if joined {
        one(shared, account, scope).await.0
    } else {
        outcome
    }
}

async fn run(shared: &Arc<Shared>, account: LinearAccountId, scope: LinearScope) -> Outcome {
    let (bit, filter, cap) = shape(scope);
    let mut seen = HashSet::new();
    let mut after: Option<String> = None;
    let mut complete = false;
    let mut changed = false;
    while seen.len() < cap {
        let first = PAGE.min(cap - seen.len());
        let page: IssuesPage = call::run(
            shared,
            account,
            queries::ISSUES_PAGE,
            json!({"filter": filter, "after": after, "first": first}),
        )
        .await?;
        let page = page.issues;
        changed |= cache::upsert(shared, account, &page.nodes, bit, false)
            .map_err(|_| Problem::Unreachable)?;
        seen.extend(page.nodes.iter().map(|issue| issue.id.clone()));
        after = page.page_info.end_cursor;
        if !page.page_info.has_next_page || page.nodes.is_empty() || after.is_none() {
            complete = true;
            break;
        }
    }
    if complete {
        changed |= cache::prune(shared, account, bit, &seen).map_err(|_| Problem::Unreachable)?;
    }
    tracing::debug!(%account, ?scope, rows = seen.len(), complete, "synced Linear");
    Ok(changed)
}

/// Whether `scope` of `account` synced within [`STALE`].
pub(super) fn fresh(shared: &Shared, account: LinearAccountId, scope: LinearScope) -> bool {
    lock(&shared.integrations.linear.synced)
        .get(&(account, scope))
        .is_some_and(|at| at.elapsed() < STALE)
        || (scope == LinearScope::Unstarted
            && cache::source(shared, account)
                .0
                .is_some_and(|at| super::now_ms().saturating_sub(at) < 5 * 60 * 1000))
}

/// Syncs `scope` of each of `accounts` that isn't fresh (every one with
/// `force`), all at once: each account's outcome, `Ok(false)` for one left
/// alone.
pub(super) async fn each(
    shared: &Arc<Shared>,
    accounts: &[LinearAccountId],
    scope: LinearScope,
    force: bool,
) -> Vec<(LinearAccountId, Outcome)> {
    let mut running = tokio::task::JoinSet::new();
    let mut outcomes = Vec::new();
    for account in accounts.iter().copied() {
        if !force && fresh(shared, account, scope) {
            outcomes.push((account, Ok(false)));
            continue;
        }
        let shared = Arc::clone(shared);
        running.spawn(async move {
            let outcome = if force {
                forced(&shared, account, scope).await
            } else {
                sync(&shared, account, scope).await
            };
            (account, outcome)
        });
    }
    while let Some(done) = running.join_next().await {
        match done {
            Ok(done) => outcomes.push(done),
            Err(error) => tracing::warn!(%error, "a Linear sync stopped"),
        }
    }
    outcomes
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use ensemblr_core::integrations::LinearAccountId;
    use ensemblr_protocol::LinearScope;
    use tokio::sync::watch;

    use super::{Problem, Running, forced};
    use crate::control::ops::workspace::tests::fixture::Fixture;
    use crate::state::lock;

    #[tokio::test]
    async fn a_forced_join_runs_once_more_after_the_older_sync() {
        let fixture = Fixture::new().await;
        let shared = Arc::clone(&fixture.shared);
        let account: LinearAccountId = "00000000-0000-0000-0000-000000000001".parse().unwrap();
        let key = (account, LinearScope::Window);
        let (sender, receiver) = watch::channel(None);
        lock(&shared.integrations.linear.syncs).insert(key, receiver);
        let running = Running {
            shared: &shared,
            key,
            armed: true,
        };
        let refreshing = Arc::clone(&shared);
        let result =
            tokio::spawn(async move { forced(&refreshing, account, LinearScope::Window).await });
        tokio::task::yield_now().await;

        running.publish(&sender, Ok(false));

        assert_eq!(result.await.unwrap(), Err(Problem::NotConnected));
    }
}
