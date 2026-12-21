//! Full syncs read an account's scope up to its cap. When the scope is
//! fresh, the same request may refresh the account with changed issues.

use std::collections::HashSet;
use std::sync::Arc;
use std::time::{Duration, Instant};

use chrono::{DateTime, SecondsFormat, Utc};
use ensemblr_core::integrations::LinearAccountId;
use ensemblr_linear::model::IssuesPage;
use ensemblr_linear::queries;
use ensemblr_protocol::IssueScope;
use serde_json::{Value, json};
use tokio::sync::watch;

use super::problem::Problem;
use super::{accounts, cache, call};
use crate::integrations::local::{SCOPE_STARTED, SCOPE_UNSTARTED, SCOPE_WINDOW};
use crate::shared::Shared;
use crate::state::lock;

/// How old a scope may be before a read syncs it again.
pub(super) const STALE: Duration = Duration::from_mins(5);

/// Maximum Window issues per account.
pub(super) const WINDOW_CAP: u16 = 250;

/// One page's size.
const PAGE: usize = 100;

/// Minimum time between delta attempts on one account.
const DELTA_GAP: Duration = Duration::from_secs(30);

/// How far behind the last remote update to ask again.
const OVERLAP: Duration = Duration::from_secs(60);

/// Maximum pages one delta request applies before yielding.
const DELTA_PAGES: usize = 4;

/// An account's last attempt, newest applied update and unfinished delta cursor.
#[derive(Debug, Default)]
pub(super) struct DeltaState {
    attempted: Option<Instant>,
    watermark: Option<DateTime<Utc>>,
    continuation: Option<(DateTime<Utc>, String)>,
}

/// Returns the account's gate for delta attempts and full syncs.
fn delta_state(shared: &Shared, account: LinearAccountId) -> Arc<tokio::sync::Mutex<DeltaState>> {
    Arc::clone(
        lock(&shared.integrations.linear.deltas)
            .entry(account)
            .or_default(),
    )
}

/// Forgets the account's freshness and rate limit at credential replacement
/// or sign-out. The caller holds the account's credential gate exclusively.
pub(crate) fn forget(shared: &Shared, account: LinearAccountId) {
    lock(&shared.integrations.linear.synced).retain(|(held, _), _| *held != account);
    lock(&shared.integrations.linear.deltas).remove(&account);
    lock(&shared.integrations.linear.limited).remove(&account);
}

/// An account's scope.
pub(crate) type Key = (LinearAccountId, IssueScope);

/// How a sync went: whether the cache changed.
pub(crate) type Outcome = Result<bool, Problem>;

/// A scope's bit, its filter and its cap.
fn shape(scope: IssueScope) -> (i64, Value, usize) {
    match scope {
        IssueScope::Unstarted => (
            SCOPE_UNSTARTED,
            json!({"state": {"type": {"in": ["backlog", "unstarted"]}}}),
            500,
        ),
        IssueScope::Started => (
            SCOPE_STARTED,
            json!({"state": {"type": {"in": ["started"]}}}),
            500,
        ),
        IssueScope::Window => (SCOPE_WINDOW, Value::Null, usize::from(WINDOW_CAP)),
    }
}

/// Removes its sync from the ones running however its future ends.
struct Running<'a> {
    shared: &'a Arc<Shared>,
    key: Key,
    armed: bool,
}

impl Drop for Running<'_> {
    /// Removes an unfinished sync and lets the Backlog show it has ended.
    fn drop(&mut self) {
        if self.armed {
            lock(&self.shared.integrations.linear.syncs).remove(&self.key);
            if self.key.1 == IssueScope::Unstarted {
                crate::integrations::trackers::changed(self.shared);
            }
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
    scope: IssueScope,
) -> Outcome {
    one(shared, account, scope).await.0
}

/// Runs one refresh request. The bool says this call joined one that had
/// already started.
async fn one(shared: &Arc<Shared>, account: LinearAccountId, scope: IssueScope) -> (Outcome, bool) {
    let _credentials = accounts::credentials(shared, account).read_owned().await;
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
    if scope == IssueScope::Unstarted {
        crate::integrations::trackers::changed(shared);
    }
    let gate = delta_state(shared, account);
    let mut delta = gate.lock().await;
    let outcome = run(shared, account, scope).await;
    if outcome.is_ok() {
        delta.continuation = None;
    }
    if scope == IssueScope::Unstarted {
        let failure = outcome
            .err()
            .and_then(|problem| serde_json::to_string(&problem.linear()).ok());
        if let Err(error) = cache::put_source(shared, account, failure.as_deref()) {
            tracing::warn!(%error, "couldn't record a Linear sync");
        }
    }
    if outcome.is_ok() {
        lock(&shared.integrations.linear.synced).insert(key, Some(Instant::now()));
    }
    match sender {
        Some(sender) => running.publish(&sender, outcome),
        None => drop(running),
    }
    if scope == IssueScope::Unstarted {
        crate::integrations::trackers::changed(shared);
    }
    (outcome, false)
}

/// Forces a sync after any older one this request had to join.
async fn forced(shared: &Arc<Shared>, account: LinearAccountId, scope: IssueScope) -> Outcome {
    let (outcome, joined) = one(shared, account, scope).await;
    if joined {
        one(shared, account, scope).await.0
    } else {
        outcome
    }
}

/// Reads the account's scope and prunes unseen rows through the later of
/// sync start and the newest result. A capped state scope keeps older rows.
/// Returns whether the cache changed or the sync failed.
async fn run(shared: &Arc<Shared>, account: LinearAccountId, scope: IssueScope) -> Outcome {
    let (bit, filter, cap) = shape(scope);
    let started = Utc::now().to_rfc3339_opts(SecondsFormat::Millis, true);
    let mut seen = HashSet::new();
    let mut after: Option<String> = None;
    let mut complete = false;
    let mut changed = false;
    let (mut oldest, mut newest): (Option<String>, Option<String>) = (None, None);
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
        if cache::upsert(shared, account, &page.nodes, bit).map_err(|_| Problem::Unreachable)? {
            changed = true;
            super::changed(shared, None);
        }
        for issue in page.nodes {
            if oldest.as_ref().is_none_or(|held| *held > issue.updated_at) {
                oldest = Some(issue.updated_at.clone());
            }
            if newest.as_ref().is_none_or(|held| *held < issue.updated_at) {
                newest = Some(issue.updated_at);
            }
            seen.insert(issue.id);
        }
        if !page.page_info.has_next_page {
            complete = true;
            break;
        }
        if page.page_info.end_cursor.is_none() || page.page_info.end_cursor == after {
            return Err(Problem::Unreachable);
        }
        after = page.page_info.end_cursor;
    }
    let upper = newest
        .as_ref()
        .map_or(&started, |newest| newest.max(&started));
    if cache::prune(
        shared,
        account,
        bit,
        &seen,
        oldest
            .as_deref()
            .filter(|_| !complete && scope != IssueScope::Window),
        upper,
    )
    .map_err(|_| Problem::Unreachable)?
    {
        changed = true;
        super::changed(shared, None);
    }
    tracing::debug!(%account, ?scope, rows = seen.len(), complete, "synced Linear");
    Ok(changed)
}

/// Whether `scope` of `account` synced within [`STALE`]. An explicit
/// invalidation takes precedence over the Backlog's persisted timestamp.
pub(super) fn fresh(shared: &Shared, account: LinearAccountId, scope: IssueScope) -> bool {
    if let Some(at) = lock(&shared.integrations.linear.synced).get(&(account, scope)) {
        return at.is_some_and(|at| at.elapsed() < STALE);
    }
    scope == IssueScope::Unstarted
        && cache::source(shared, account)
            .0
            .is_some_and(|at| super::now_ms().saturating_sub(at) < 5 * 60 * 1000)
}

/// Where a successful list refresh got its rows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ReadSource {
    /// Linear answered the refresh.
    Remote,
    /// The refresh failed or was deferred, so the existing cache is served.
    Cache,
}

/// Refreshes an account's cached issues if its delta is due. Concurrent
/// callers wait for the attempt. A failed or deferred delta serves the cache.
/// Any failed read drops the saved cursor so the next eligible read starts
/// again from the watermark.
async fn delta(shared: &Arc<Shared>, account: LinearAccountId) -> ReadSource {
    let _credentials = accounts::credentials(shared, account).read_owned().await;
    let gate = delta_state(shared, account);
    let mut state = gate.lock().await;
    if call::limited(shared, account).is_some()
        || state.attempted.is_some_and(|at| at.elapsed() < DELTA_GAP)
    {
        return ReadSource::Cache;
    }
    state.attempted = Some(Instant::now());
    let outcome = read_delta(shared, account, &mut state).await;
    state.attempted = Some(Instant::now());
    match outcome {
        Ok(_) => ReadSource::Remote,
        Err(problem) => {
            state.continuation = None;
            tracing::debug!(%account, ?problem, "couldn't refresh changed Linear issues");
            ReadSource::Cache
        }
    }
}

/// Reads up to four pages for the account and applies them in one transaction.
/// Resumes an unfinished range at its cursor, preserving issues with tied
/// timestamps. A new range starts [`OVERLAP`] before the watermark, however
/// long ago that was, since the ascending cursor bounds each read and a
/// capped full sync may have kept rows older than any floor; with no
/// watermark it starts at the five-minute full-sync window and a two-minute
/// margin. Advances `state` only after a successful cache write.
async fn read_delta(
    shared: &Arc<Shared>,
    account: LinearAccountId,
    state: &mut DeltaState,
) -> Outcome {
    let (since, mut after) = state.continuation.as_ref().map_or_else(
        || {
            let since = state.watermark.map_or_else(
                || Utc::now() - STALE - Duration::from_mins(2),
                |watermark| watermark - OVERLAP,
            );
            (since, None)
        },
        |(since, after)| (*since, Some(after.clone())),
    );
    let formatted = since.to_rfc3339_opts(SecondsFormat::Millis, true);
    let mut issues = Vec::new();
    for _ in 0..DELTA_PAGES {
        let page: IssuesPage = call::run(
            shared,
            account,
            queries::ISSUES_DELTA,
            json!({"since": formatted, "after": after}),
        )
        .await?;
        issues.extend(page.issues.nodes);
        let page = page.issues.page_info;
        if !page.has_next_page {
            after = None;
            break;
        }
        if page.end_cursor.is_none() || page.end_cursor == after {
            return Err(Problem::Unreachable);
        }
        after = page.end_cursor;
    }
    let newest = issues
        .last()
        .map(|issue| issue.updated_at.parse::<DateTime<Utc>>())
        .transpose()
        .map_err(|_| Problem::Unreachable)?;
    let changed =
        cache::upsert(shared, account, &issues, SCOPE_WINDOW).map_err(|_| Problem::Unreachable)?;
    state.watermark = state.watermark.into_iter().chain(newest).max();
    state.continuation = after.map(|after| (since, after));
    if changed {
        super::changed(shared, None);
    }
    Ok(changed)
}

/// Whether the account has a delta range it has not finished reading. A
/// scheduled read finishes it before a due full sync may drop its cursor,
/// or a bulk change older than the cursor hides the changes that follow it.
async fn draining(shared: &Shared, account: LinearAccountId) -> bool {
    delta_state(shared, account)
        .lock()
        .await
        .continuation
        .is_some()
}

#[cfg(test)]
/// Makes the account's Backlog scope stale, as [`STALE`] idle minutes would.
pub(super) fn expire(shared: &Shared, account: LinearAccountId) {
    lock(&shared.integrations.linear.synced).insert((account, IssueScope::Unstarted), None);
}

#[cfg(test)]
/// Sets the account's newest applied update to `at`, as an earlier delta would have.
pub(super) async fn set_watermark(shared: &Shared, account: LinearAccountId, at: DateTime<Utc>) {
    delta_state(shared, account).lock().await.watermark = Some(at);
}

#[cfg(test)]
/// Allows the next test read of the account to attempt a delta without waiting.
pub(super) async fn make_delta_due(shared: &Shared, account: LinearAccountId) {
    delta_state(shared, account).lock().await.attempted = None;
}

/// Refreshes the requested scope across accounts in parallel. Returns each
/// account's read source or failure. Fresh scopes, and accounts with an
/// unfinished delta range, use the delta unless `force` is set.
pub(super) async fn each(
    shared: &Arc<Shared>,
    accounts: &[LinearAccountId],
    scope: IssueScope,
    force: bool,
) -> Vec<(LinearAccountId, Result<ReadSource, Problem>)> {
    let mut running = tokio::task::JoinSet::new();
    let mut outcomes = Vec::new();
    for account in accounts.iter().copied() {
        let shared = Arc::clone(shared);
        running.spawn(async move {
            let outcome = if force {
                forced(&shared, account, scope)
                    .await
                    .map(|_| ReadSource::Remote)
            } else if fresh(&shared, account, scope) || draining(&shared, account).await {
                Ok(delta(&shared, account).await)
            } else {
                sync(&shared, account, scope)
                    .await
                    .map(|_| ReadSource::Remote)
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
    use ensemblr_protocol::IssueScope;
    use tokio::sync::watch;

    use super::{Problem, Running, forced};
    use crate::control::ops::workspace::tests::fixture::Fixture;
    use crate::state::lock;

    /// The Backlog sees an Unstarted sync begin, before it receives rows.
    #[tokio::test]
    async fn unstarted_sync_announces_refreshing_before_finishing() {
        let fixture = Fixture::new().await;
        let shared = &fixture.shared;
        let account: LinearAccountId = "00000000-0000-0000-0000-000000000001".parse().unwrap();
        super::accounts::upsert(
            shared,
            &super::accounts::Row {
                id: account,
                organization: ensemblr_core::integrations::LinearOrganizationId::new("org"),
                organization_name: "Organization".to_owned(),
                url_key: "org".to_owned(),
                viewer_id: "viewer".to_owned(),
                viewer_name: "Viewer".to_owned(),
                access_expires_at: 0,
                reconnect: false,
                waiting: false,
                client_id: None,
            },
        )
        .unwrap();
        let (frames, mut received) = tokio::sync::mpsc::channel(8);
        let outbox = crate::outbox::Outbox::new(crate::outbox::ConnectionId(1), frames);
        let subscriber = crate::outbox::Subscriber::new(ensemblr_protocol::RequestId(1), outbox);
        crate::integrations::trackers::subscribe(shared, subscriber);

        let gate = super::delta_state(shared, account);
        let held = gate.lock().await;
        let syncing = Box::pin(super::sync(shared, account, IssueScope::Unstarted));
        let frame = async {
            let frame = received.recv().await.unwrap();
            let ensemblr_protocol::ServerFrame::Update {
                update:
                    ensemblr_protocol::Update::Integrations(
                        ensemblr_protocol::IntegrationsUpdate::Trackers { freshness, .. },
                    ),
                ..
            } = frame
            else {
                panic!("expected Backlog freshness, got {frame:?}");
            };
            assert!(freshness.iter().flatten().any(|source| source.refreshing));
            drop(held);
        };
        tokio::time::timeout(std::time::Duration::from_secs(5), async {
            tokio::join!(syncing, frame)
        })
        .await
        .unwrap()
        .0
        .unwrap_err();
    }

    #[tokio::test]
    async fn a_forced_join_runs_once_more_after_the_older_sync() {
        let fixture = Fixture::new().await;
        let shared = Arc::clone(&fixture.shared);
        let account: LinearAccountId = "00000000-0000-0000-0000-000000000001".parse().unwrap();
        let key = (account, IssueScope::Window);
        let (sender, receiver) = watch::channel(None);
        lock(&shared.integrations.linear.syncs).insert(key, receiver);
        let running = Running {
            shared: &shared,
            key,
            armed: true,
        };
        let refreshing = Arc::clone(&shared);
        let result =
            tokio::spawn(async move { forced(&refreshing, account, IssueScope::Window).await });
        tokio::task::yield_now().await;

        running.publish(&sender, Ok(false));

        assert_eq!(result.await.unwrap(), Err(Problem::NotConnected));
    }
}
