//! Builder B: the pull request through `gh`. The monitor keeps each
//! Workspace's snapshot (view, checks, threads, deployment) on one
//! coalesced deadline queue for the whole daemon, refreshed at once by the
//! local signals (a push seen as the remote-tracking ref moving, a pull
//! request command in a tool call or a terminal line, the Checks tab
//! opening, the window regaining focus, our own actions) and otherwise only
//! while a tier says so (`ensemblr_core::review::pr::tier`). It links the
//! pull request and records its state changes, puts the pill on the hub
//! (`Hub::put_pr`) and the Checks tab on its feed, and starts the
//! close-out when it sees a merge. Push, the action prompts and the compare
//! link live here too; merging is `merge`'s. Plan §2.6, §2.7.

mod actions;
pub(in crate::review) mod facts;
mod fetch;
#[cfg(test)]
pub(in crate::review) mod fixture;
mod monitor;
mod parse;
mod push;
mod queue;
mod refresh;
pub(in crate::review) mod store;
mod view;

use std::sync::Arc;
use std::time::Duration;

use ensemblr_core::review::pr::PrSnapshot;
use ensemblr_core::timeline::EntryKind;
use ensemblr_core::{Lifecycle, WorkspaceId};
use ensemblr_protocol::{Failure, GithubThreads, Response, ReviewRequest, ReviewResponse};
use serde_json::Value;

pub(crate) use actions::retarget;
pub(in crate::review) use fetch::{failure as gh_failure, pr_merge};
pub(in crate::review) use refresh::{refresh, repo};

use crate::config::Config;
use crate::outbox::Subscriber;
use crate::review::feeds::Topic;
use crate::review::merge;
use crate::shared::Shared;
use crate::watch::Batch;

/// How old a snapshot may be when the Checks tab opens before it is asked
/// for again.
const STALE: Duration = Duration::from_secs(15);

/// The least time between two sends of the Checks view that worktree
/// changes ask for: an agent's edits arrive every 100 ms, and each send
/// counts the uncommitted files again.
const RESEND_GAP: Duration = Duration::from_secs(1);

/// The pull request commands that change what GitHub says.
const PR_VERBS: [&str; 5] = ["create", "merge", "ready", "edit", "close"];

/// Builder B's PR monitor: the snapshots, the deadline queue and its one
/// timer, the backoff after failures.
#[derive(Debug)]
pub(crate) struct Monitor {
    pub(in crate::review) inner: Arc<monitor::Inner>,
}

impl Monitor {
    /// Nothing scheduled.
    pub(crate) fn new(_config: &Config) -> Self {
        Self {
            inner: Arc::new(monitor::Inner::new()),
        }
    }

    /// One of the `gh` that may run at once, which the Backlog's `issue
    /// list` takes too (phase 14).
    pub(crate) async fn gh_permit(&self) -> Option<tokio::sync::SemaphorePermit<'_>> {
        self.inner.permits.acquire().await.ok()
    }
}

/// Answers `RefreshPullRequest`, `AppFocused`, `Push`, `SendAction`,
/// `CompareUrl`, `MarkReady`, `PreviewMerge` and `MergePullRequest` (the
/// last two through `merge`); anything else is `Unsupported`.
pub(crate) async fn handle(
    shared: &Arc<Shared>,
    request: ReviewRequest,
) -> Result<Response, Failure> {
    let answer = match request {
        ReviewRequest::RefreshPullRequest { workspace } => {
            refresh(shared, workspace, false).await?;
            return Ok(Response::Done);
        }
        ReviewRequest::AppFocused { workspace } => {
            if let Some(workspace) = workspace {
                poke(shared, workspace);
            }
            return Ok(Response::Done);
        }
        ReviewRequest::Push { workspace } => push::push(shared, workspace).await?,
        ReviewRequest::SendAction {
            workspace,
            session,
            new_id,
            action,
        } => actions::send(shared, workspace, session, new_id, action).await?,
        ReviewRequest::CompareUrl { workspace } => actions::compare_url(shared, workspace).await?,
        ReviewRequest::MarkReady { workspace } => {
            return actions::mark_ready(shared, workspace).await;
        }
        ReviewRequest::PreviewMerge { workspace } => ReviewResponse::MergePreview {
            preview: Box::new(merge::preview(shared, workspace).await?),
        },
        ReviewRequest::MergePullRequest {
            workspace,
            method,
            override_checks,
            expected_head,
        } => ReviewResponse::Merged {
            outcome: merge::merge(
                shared,
                workspace,
                method,
                override_checks,
                expected_head,
                ensemblr_core::review::merge::MergeOrigin::Button,
            )
            .await?,
        },
        _ => return Err(Failure::Unsupported),
    };
    Ok(Response::Review(answer))
}

/// Opens a checks subscription: follows `Topic::Checks(workspace)`,
/// refreshes a snapshot older than 15 s, and answers `ChecksSubscribed`.
pub(crate) async fn subscribe(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
    subscriber: Subscriber,
) -> Result<ReviewResponse, Failure> {
    facts::of(shared, workspace)?;
    shared
        .review
        .feeds
        .follow(Topic::Checks(workspace), subscriber);
    refresh::load(shared, workspace);
    let fetched_at = shared
        .review
        .github
        .inner
        .with(workspace, |watched| watched.stored.fetched_at);
    let stale = i64::try_from(STALE.as_millis()).unwrap_or(i64::MAX);
    if fetched_at.is_none_or(|at| facts::now() - at > stale) {
        poke(shared, workspace);
    }
    Ok(ReviewResponse::ChecksSubscribed {
        checks: Box::new(view::checks_view(shared, workspace).await),
    })
}

/// The daemon started: read the stored snapshots, put each live
/// Workspace's pill on the hub, and schedule each by its tier.
pub(crate) fn started(shared: &Arc<Shared>) {
    shared.review.github.inner.start(shared);
    let live: Vec<WorkspaceId> = shared
        .state
        .records()
        .workspaces
        .values()
        .filter(|entry| entry.workspace.lifecycle == Lifecycle::Live)
        .map(|entry| entry.workspace.id)
        .collect();
    let shared = Arc::clone(shared);
    tokio::spawn(async move {
        for workspace in live {
            let Ok(facts) = facts::live(&shared, workspace) else {
                continue;
            };
            refresh::load(&shared, workspace);
            let tip = view::tracking_tip(&facts).await;
            let (pill, number) = shared.review.github.inner.with(workspace, |watched| {
                watched.remote_ref = monitor::RemoteRef::Read(tip);
                (
                    ensemblr_core::review::pr::pill(
                        watched.stored.snapshot.as_ref(),
                        watched.checking(facts::now()),
                    ),
                    watched
                        .stored
                        .snapshot
                        .as_ref()
                        .map(|snapshot| snapshot.pr.number),
                )
            });
            shared.live.hub.put_pr(workspace, pill, number);
            refresh::schedule_next(&shared, &facts, tip.is_some());
        }
    });
}

/// The daemon is stopping: the timer stops.
pub(crate) fn stopping(shared: &Shared) {
    shared.review.github.inner.stop();
}

/// `workspace`'s worker saw `batch`: when its branch's remote-tracking ref
/// moved (a push from anywhere), refresh, and keep retrying at +10 s, +30 s
/// and +60 s while no pull request shows.
pub(crate) fn observe(shared: &Arc<Shared>, workspace: WorkspaceId, batch: &Batch) {
    if !(batch.refs || batch.rescan) {
        return;
    }
    let shared = Arc::clone(shared);
    tokio::spawn(async move {
        let Ok(facts) = facts::live(&shared, workspace) else {
            return;
        };
        let tip = view::tracking_tip(&facts).await;
        let now = tokio::time::Instant::now();
        let inner = &shared.review.github.inner;
        let read = monitor::RemoteRef::Read(tip);
        let poke_now = inner.with(workspace, |watched| {
            match std::mem::replace(&mut watched.remote_ref, read) {
                monitor::RemoteRef::Read(before) if before != tip && tip.is_some() => {
                    watched.pushed_at = Some(facts::now());
                    if watched.stored.snapshot.is_none() || watched.settled() {
                        for after in monitor::AFTER_PUSH {
                            watched.extras.insert(now + after, monitor::Extra::Push);
                        }
                    }
                    true
                }
                monitor::RemoteRef::Read(_) => false,
                monitor::RemoteRef::Unread => tip.is_some(),
            }
        });
        if poke_now {
            inner.poke(workspace);
        }
    });
}

/// `workspace`'s worktree changed: while its Checks feed is followed, send
/// the view again, so the PR band's uncommitted, unpushed and conflicting
/// work follows edits, commits and pushes rather than the next GitHub
/// refresh. One send at a time per Workspace; changes that come meanwhile
/// fold into one more, [`RESEND_GAP`] later.
pub(crate) fn worktree_changed(shared: &Arc<Shared>, workspace: WorkspaceId) {
    if !shared.review.feeds.followed(&Topic::Checks(workspace)) {
        return;
    }
    let inner = &shared.review.github.inner;
    let start = inner.with(workspace, |watched| {
        if watched.resending {
            watched.resend_again = true;
        }
        !std::mem::replace(&mut watched.resending, true)
    });
    if !start {
        return;
    }
    let shared = Arc::clone(shared);
    tokio::spawn(async move {
        loop {
            view::put_checks(&shared, workspace).await;
            let again = shared.review.github.inner.with(workspace, |watched| {
                let again = std::mem::take(&mut watched.resend_again);
                watched.resending = again;
                again
            });
            if !again {
                return;
            }
            tokio::time::sleep(RESEND_GAP).await;
        }
    });
}

/// Refresh `workspace` now (deduplicated within 2 s).
pub(crate) fn poke(shared: &Arc<Shared>, workspace: WorkspaceId) {
    shared.review.github.inner.poke(workspace);
}

/// A Session of `workspace` made a tool call (`entry` is an
/// `EntryKind::ToolCall`): a shell command that runs
/// `gh pr create|merge|ready|edit|close` pokes it.
pub(crate) fn tool_call_seen(shared: &Arc<Shared>, workspace: WorkspaceId, entry: &EntryKind) {
    if let EntryKind::ToolCall { input, .. } = entry
        && mentions(input)
    {
        command(shared, workspace);
    }
}

/// A command line of `workspace`'s (a terminal's): one that runs
/// `gh pr create|merge|ready|edit|close` pokes it.
pub(crate) fn command_seen(shared: &Arc<Shared>, workspace: WorkspaceId, line: &str) {
    if runs_pr_command(line) {
        command(shared, workspace);
    }
}

/// A pull request command ran, or is about to: ask now and soon after.
fn command(shared: &Arc<Shared>, workspace: WorkspaceId) {
    actions::expect_command(shared, workspace);
    poke(shared, workspace);
}

/// Whether any text in a tool call's `input` runs a pull request command:
/// Claude's `Bash`, Codex's and Pi's shell tools all carry the command
/// line as a string, or a list of them.
fn mentions(input: &Value) -> bool {
    match input {
        Value::String(text) => runs_pr_command(text),
        Value::Array(items) => {
            let joined: Vec<&str> = items.iter().filter_map(Value::as_str).collect();
            runs_pr_command(&joined.join(" ")) || items.iter().any(mentions)
        }
        Value::Object(fields) => fields.values().any(mentions),
        _ => false,
    }
}

/// Whether `line` runs `gh pr create|merge|ready|edit|close`.
fn runs_pr_command(line: &str) -> bool {
    let words: Vec<&str> = line
        .split(|c: char| {
            c.is_whitespace() || matches!(c, ';' | '&' | '|' | '(' | ')' | '`' | '"' | '\'')
        })
        .filter(|word| !word.is_empty())
        .collect();
    words.windows(3).any(|window| {
        matches!(window, [gh, "pr", verb]
            if (*gh == "gh" || gh.ends_with("/gh")) && PR_VERBS.contains(verb))
    })
}

/// The pull request `workspace` saw last, as stored: Continue reads that
/// it merged, and at which head (ADR 0156).
pub(crate) fn last_pr(shared: &Shared, workspace: WorkspaceId) -> Option<PrSnapshot> {
    refresh::load(shared, workspace);
    shared
        .review
        .github
        .inner
        .with(workspace, |watched| watched.stored.snapshot.clone())
}

/// `workspace` moved onto a successor branch (ADR 0156): once a refresh
/// of the old branch in flight has ended, forget the pull request and the
/// threads it saw, so the pill, the summary and Checks show none until
/// the new branch has its own. The poller asks GitHub by branch, so it
/// never finds the old one again.
pub(crate) async fn left_branch(shared: &Arc<Shared>, workspace: WorkspaceId) {
    let inner = &shared.review.github.inner;
    let held = inner.refresh_lock(workspace);
    let _held = held.lock().await;
    let now = facts::now();
    let stored = store::Stored {
        fetched_at: Some(now),
        threads_at: Some(now),
        ..store::Stored::default()
    };
    inner.with(workspace, |watched| {
        *watched = monitor::Watched {
            loaded: true,
            stored: stored.clone(),
            last_started: watched.last_started,
            ..monitor::Watched::default()
        };
    });
    store::save(shared, workspace, &stored);
    refresh::put(shared, workspace, true).await;
}

/// `workspace`'s GitHub threads, as last read.
pub(in crate::review) fn threads(shared: &Shared, workspace: WorkspaceId) -> GithubThreads {
    refresh::load(shared, workspace);
    shared
        .review
        .github
        .inner
        .with(workspace, |watched| watched.threads())
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::{mentions, runs_pr_command};

    #[test]
    fn a_pull_request_command_is_seen_in_a_line_or_a_tool_input() {
        for line in [
            "gh pr create --fill",
            "cd app && gh pr merge 7 --squash",
            "/usr/bin/gh pr ready",
            "git push; gh pr edit --title 'x'",
        ] {
            assert!(runs_pr_command(line), "{line}");
        }
        for line in ["gh pr view 7", "gh pr checks", "echo gh pr", "ghpr create"] {
            assert!(!runs_pr_command(line), "{line}");
        }
        assert!(mentions(&json!({"command": "gh pr create --draft"})));
        assert!(mentions(
            &json!({"command": ["bash", "-lc", "gh pr close 3"]})
        ));
        assert!(mentions(&json!({"command": ["gh", "pr", "merge"]})));
        assert!(!mentions(
            &json!({"file_path": "gh/pr/create.md", "content": 3})
        ));
    }
}

#[cfg(test)]
mod ownership_tests;
#[cfg(test)]
mod schedule_tests;
