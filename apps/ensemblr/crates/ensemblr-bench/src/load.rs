//! The bench's client, subscribed the way the app is (ADR 0108): every
//! summary, the visible Workspace's detail, and its Sessions in full. It
//! starts the Sessions, sends `continue` to each one that goes idle while
//! the load runs, and interrupts them all at the end. A Session that was
//! there before it, as the long transcript setup seeds, it leaves be.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use ensemblr_client::{
    Client, ClientError, NewSession, NewWorkspace, SessionEvent, SessionState, SessionSubscription,
    SourceRequest, WorkspaceSubscription, WorkspacesEvent, WorkspacesSubscription,
};
use ensemblr_core::message::Message;
use ensemblr_core::timeline::TurnFailure;
use ensemblr_core::{SessionId, WorkspaceId, WorktreeId};
use ensemblr_fake_harness::monotonic_nanos;
use tokio::task::JoinSet;
use tokio::time::{Instant, sleep, sleep_until};

use crate::latency::Latency;
use crate::{BenchError, Scenario};

/// Between two Workspace switches of the probe.
const SWITCH_EVERY: Duration = Duration::from_millis(250);

/// How long the Sessions may take to stop once interrupted.
const PATIENCE: Duration = Duration::from_secs(30);

/// Between two looks at whether they have.
const POLL: Duration = Duration::from_millis(20);

/// A [`BenchError::Run`] for `what`.
fn failed(what: &'static str) -> impl FnOnce(ClientError) -> BenchError {
    move |error| BenchError::Run(format!("{what}: {error}"))
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Whether a Session in `state` takes a message to keep streaming.
const fn takes_message(state: SessionState) -> bool {
    matches!(
        state,
        SessionState::Idle
            | SessionState::Failed {
                failure: TurnFailure::RateLimit { .. }
            }
    )
}

/// Whether a Session in `state` crashed: failed other than by a rate limit,
/// which the bench rides out, or an interrupt.
pub(crate) const fn crashed(state: SessionState) -> bool {
    matches!(
        state,
        SessionState::Failed { failure }
            if !matches!(failure, TurnFailure::RateLimit { .. } | TurnFailure::Interrupted)
    )
}

/// Whether a Session in `state` has stopped streaming.
const fn settled(state: SessionState) -> bool {
    matches!(state, SessionState::Idle | SessionState::Failed { .. })
}

/// Opens each of `repos` as a Project through `client` and creates
/// Workspaces in it from its default branch until it has `per_project`,
/// keeping those setup already made (the long transcript's, phase 8) as its
/// first ones. Answers them in order, `bench-<n>` by place.
///
/// One setup made is told by being there, not by its name: the daemon may
/// store the name a caller asks for in another form.
///
/// # Errors
///
/// [`BenchError`] when the daemon refuses a Project or a Workspace.
pub async fn workspaces(
    client: &Client,
    repos: &[PathBuf],
    per_project: u32,
) -> Result<Vec<WorkspaceId>, BenchError> {
    let mut workspaces = Vec::new();
    for repo in repos {
        let project = client
            .add_project(repo.clone())
            .await
            .map_err(failed("adding a Project"))?;
        let made = client
            .list_workspaces(Some(project.id), false)
            .await
            .map_err(failed("listing the Workspaces"))?;
        let mut kept = made.iter().map(|made| made.id);
        for _ in 0..per_project {
            if let Some(kept) = kept.next() {
                workspaces.push(kept);
                continue;
            }
            let new = NewWorkspace {
                id: None,
                project: project.id,
                source: SourceRequest::DefaultBranch,
                base: None,
                name: Some(name(workspaces.len())),
                prompt: None,
            };
            let created = client
                .create_workspace(new)
                .await
                .map_err(failed("creating a Workspace"))?;
            workspaces.push(created.summary.id);
        }
    }
    Ok(workspaces)
}

/// Cuts `per_workspace` Child worktrees, `child-<n>`, in each of
/// `workspaces`. Answers each Workspace's children, in the order of
/// `workspaces`.
pub(crate) async fn cut_children(
    client: &Client,
    workspaces: &[WorkspaceId],
    per_workspace: u32,
) -> Result<Vec<Vec<WorktreeId>>, BenchError> {
    let mut all = Vec::with_capacity(workspaces.len());
    for workspace in workspaces {
        let mut children = Vec::new();
        for n in 1..=per_workspace {
            let cut = client
                .cut_worktree(*workspace, format!("child-{n}"))
                .await
                .map_err(failed("cutting a Child worktree"))?;
            children.push(cut.summary.id);
        }
        all.push(children);
    }
    Ok(all)
}

/// The worktree the `index`th Session of a Workspace runs in: the root
/// (`None`) and then each of `children`, round-robin.
fn worktree_of<T: Copy>(index: usize, children: &[T]) -> Option<T> {
    match index % (children.len() + 1) {
        0 => None,
        slot => children.get(slot - 1).copied(),
    }
}

/// The name of the bench's `index`th Workspace: `bench-<index>`.
pub(crate) fn name(index: usize) -> String {
    format!("bench-{index}")
}

/// What the client's tasks share.
#[derive(Debug, Default)]
struct Shared {
    /// Each Session's state, as the summaries say.
    states: Mutex<HashMap<SessionId, SessionState>>,
    /// The visible Sessions' stamps.
    latency: Mutex<Latency>,
    /// Whether the load window is open.
    measuring: AtomicBool,
    /// Whether an idle Session gets `continue`.
    driving: AtomicBool,
    /// `continue`s sent but not answered.
    in_flight: AtomicUsize,
    /// `continue`s the daemon refused: each leaves its Session idle for
    /// good, since only a change to idle sends another.
    stalled: AtomicU64,
    /// Updates read while measuring, every feed.
    updates: AtomicU64,
    /// Times a feed lost the daemon.
    disconnects: AtomicU64,
    /// Requests the daemon refused.
    refused: AtomicU64,
    /// The Sessions the load started, the only ones it drives and waits
    /// for: not the long transcript's (phase 8), nor the control agents
    /// (phase 12), which would run their scripts again on `continue`.
    ours: Mutex<HashSet<SessionId>>,
}

impl Shared {
    /// A Session's new state; one that now takes a message gets
    /// `continue` while driving.
    fn changed(self: &Arc<Self>, client: &Client, session: SessionId, state: SessionState) {
        if !lock(&self.ours).contains(&session) {
            return;
        }
        let before = lock(&self.states).insert(session, state);
        if before == Some(state) || !takes_message(state) {
            return;
        }
        // Counted before `driving` is read, so that `stop_streams`, which
        // clears `driving` and then waits for none in flight, misses none.
        self.in_flight.fetch_add(1, Ordering::SeqCst);
        if !self.driving.load(Ordering::SeqCst) {
            self.in_flight.fetch_sub(1, Ordering::SeqCst);
            return;
        }
        let (shared, client) = (Arc::clone(self), client.clone());
        tokio::spawn(async move {
            if client.send_message(session, "continue").await.is_err() {
                shared.refused.fetch_add(1, Ordering::Relaxed);
                shared.stalled.fetch_add(1, Ordering::Relaxed);
            }
            shared.in_flight.fetch_sub(1, Ordering::SeqCst);
        });
    }

    fn update(&self) {
        if self.measuring.load(Ordering::Relaxed) {
            self.updates.fetch_add(1, Ordering::Relaxed);
        }
    }

    fn all_settled(&self) -> bool {
        lock(&self.states).values().all(|state| settled(*state))
    }
}

/// Follows every summary, and drives the Sessions from theirs.
async fn summaries(mut feed: WorkspacesSubscription, client: Client, shared: Arc<Shared>) {
    while let Ok(event) = feed.next().await {
        shared.update();
        match event {
            WorkspacesEvent::SessionsChanged(sessions)
            | WorkspacesEvent::Resubscribed { sessions, .. } => {
                for summary in sessions {
                    shared.changed(&client, summary.id, summary.state);
                }
            }
            WorkspacesEvent::Disconnected => {
                shared.disconnects.fetch_add(1, Ordering::Relaxed);
            }
            _ => {}
        }
    }
}

/// Reads a Workspace's detail, as the app would render it.
async fn detail(mut feed: WorkspaceSubscription, shared: Arc<Shared>) {
    while feed.next().await.is_ok() {
        shared.update();
    }
}

/// Follows one visible Session, timing its stamps.
async fn follow(mut feed: SessionSubscription, shared: Arc<Shared>) {
    let session = feed.session();
    lock(&shared.latency).view(session, feed.view(), monotonic_nanos(), false);
    while let Ok(event) = feed.next().await {
        let arrival = monotonic_nanos();
        let measuring = shared.measuring.load(Ordering::Relaxed);
        shared.update();
        match event {
            SessionEvent::Changes(changes) => {
                lock(&shared.latency).changes(session, &changes, arrival, measuring);
            }
            SessionEvent::Resync(view) | SessionEvent::Resubscribed(view) => {
                lock(&shared.latency).view(session, &view, arrival, measuring);
            }
            SessionEvent::Disconnected => {
                shared.disconnects.fetch_add(1, Ordering::Relaxed);
            }
        }
    }
}

/// What the client saw.
#[derive(Debug)]
pub(crate) struct Seen {
    /// The visible Sessions' stamps and counts.
    pub(crate) latency: Latency,
    /// Updates read while measuring.
    pub(crate) updates: u64,
    /// Times a feed lost the daemon.
    pub(crate) disconnects: u64,
    /// Requests the daemon refused.
    pub(crate) refused: u64,
}

/// The client, its feeds and its Sessions.
#[derive(Debug)]
pub(crate) struct Load {
    client: Client,
    shared: Arc<Shared>,
    /// The summaries.
    feeds: JoinSet<()>,
    /// The visible Workspace's detail and Sessions.
    visible: JoinSet<()>,
    /// Every Session, with its Workspace, in the order started.
    sessions: Vec<(WorkspaceId, SessionId)>,
    /// The fixture Session expected to fail with `ContextFull`.
    context_full: Option<SessionId>,
}

impl Load {
    /// Subscribes to every summary, then to `visible`'s detail, which opens
    /// it.
    pub(crate) async fn open(client: &Client, visible: WorkspaceId) -> Result<Self, BenchError> {
        let mut feeds = JoinSet::new();
        let summaries_feed = client
            .subscribe_workspaces()
            .await
            .map_err(failed("subscribing to the summaries"))?;
        let shared = Arc::new(Shared::default());
        shared.driving.store(true, Ordering::SeqCst);
        feeds.spawn(summaries(
            summaries_feed,
            client.clone(),
            Arc::clone(&shared),
        ));
        let mut load = Self {
            client: client.clone(),
            shared,
            feeds,
            visible: JoinSet::new(),
            sessions: Vec::new(),
            context_full: None,
        };
        let detail_feed = client
            .subscribe_workspace(visible)
            .await
            .map_err(failed("subscribing to a Workspace"))?;
        load.visible
            .spawn(detail(detail_feed, Arc::clone(&load.shared)));
        Ok(load)
    }

    /// Starts `scenario`'s Sessions in `workspaces`, one every
    /// `start_every`, the scripts round-robin, and follows those of the
    /// first Workspace in full. Each Workspace's Sessions spread round-robin
    /// over its root worktree and its `children` (phase 21), which are
    /// those `cut_children` answered, in the order of `workspaces`. Extra
    /// scripts each get a Session in the first Workspace's root worktree.
    pub(crate) async fn start_sessions(
        &mut self,
        workspaces: &[WorkspaceId],
        children: &[Vec<WorktreeId>],
        scenario: &Scenario,
    ) -> Result<(), BenchError> {
        let per_workspace = usize::try_from(scenario.sessions_per_workspace).unwrap_or(0);
        let all = workspaces.iter().enumerate().flat_map(|(at, workspace)| {
            let own = children.get(at).map_or(&[][..], Vec::as_slice);
            (0..per_workspace).map(move |index| (*workspace, worktree_of(index, own)))
        });
        let scripts = scenario
            .scripts
            .iter()
            .cycle()
            .map(|script| (script, false));
        let extra = workspaces.first().into_iter().flat_map(|workspace| {
            scenario
                .extra_scripts
                .iter()
                .map(move |script| ((*workspace, None), (script, true)))
        });
        let mut next = Instant::now();
        for ((workspace, worktree), (script, extra)) in all.zip(scripts).chain(extra) {
            sleep_until(next).await;
            next += scenario.start_every;
            self.start_script(
                workspace,
                worktree,
                script,
                workspaces.first() == Some(&workspace),
                extra,
            )
            .await?;
        }
        Ok(())
    }

    /// Opens `script` in the given `workspace` and `worktree`, following its
    /// feed if it is `visible`. An `extra` fixture sends after registration
    /// so the load observes its failure even if the turn returns immediately.
    async fn start_script(
        &mut self,
        workspace: WorkspaceId,
        worktree: Option<WorktreeId>,
        script: &str,
        visible: bool,
        extra: bool,
    ) -> Result<(), BenchError> {
        let expected_failure = script == crate::CONTEXT_FULL_SCRIPT;
        let summary = self
            .client
            .open_session(NewSession {
                prompt_id: None,
                id: None,
                workspace,
                model: Some(format!("fake/{script}")),
                thinking: None,
                prompt: (!extra).then(|| Message::text("go")),
                modes: None,
                linked: Vec::new(),
                worktree,
            })
            .await
            .map_err(failed("starting a Session"))?;
        if expected_failure {
            self.context_full = Some(summary.id);
        }
        lock(&self.shared.states)
            .entry(summary.id)
            .or_insert(summary.state);
        lock(&self.shared.ours).insert(summary.id);
        self.sessions.push((workspace, summary.id));
        if visible {
            let feed = self
                .client
                .subscribe_session(summary.id)
                .await
                .map_err(failed("subscribing to a Session"))?;
            self.visible.spawn(follow(feed, Arc::clone(&self.shared)));
        }
        if extra {
            self.client
                .send_message(summary.id, "go")
                .await
                .map_err(failed("sending the error fixture its first prompt"))?;
        }
        Ok(())
    }

    /// Opens or closes the measured window.
    pub(crate) fn measure(&self, on: bool) {
        self.shared.measuring.store(on, Ordering::SeqCst);
    }

    /// The Workspace switch probe: `switches` times, closes what is on
    /// screen and opens another Workspace's detail and Sessions, timing
    /// until all of them answered. In nanoseconds.
    pub(crate) async fn switch_probe(
        &mut self,
        workspaces: &[WorkspaceId],
        switches: u32,
    ) -> Result<Vec<u64>, BenchError> {
        let switches = usize::try_from(switches).unwrap_or(0);
        let others = workspaces.get(1..).unwrap_or_default();
        if switches == 0 || others.is_empty() {
            return Ok(Vec::new());
        }
        // Ends the visible detail and Session feeds.
        self.visible.shutdown().await;
        let mut times = Vec::new();
        let mut shown = None;
        for workspace in others.iter().cycle().take(switches) {
            drop(shown.take());
            let started = Instant::now();
            shown = Some(self.open_workspace(*workspace).await?);
            times.push(u64::try_from(started.elapsed().as_nanos()).unwrap_or(u64::MAX));
            sleep(SWITCH_EVERY).await;
        }
        Ok(times)
    }

    /// `workspace`'s detail and its Sessions, subscribed at once.
    async fn open_workspace(
        &self,
        workspace: WorkspaceId,
    ) -> Result<(WorkspaceSubscription, Vec<SessionSubscription>), BenchError> {
        let mut opening = JoinSet::new();
        for (_, session) in self.sessions.iter().filter(|(of, _)| *of == workspace) {
            let (client, session) = (self.client.clone(), *session);
            opening.spawn(async move { client.subscribe_session(session).await });
        }
        let detail = self
            .client
            .subscribe_workspace(workspace)
            .await
            .map_err(failed("switching Workspace"))?;
        let mut sessions = Vec::new();
        while let Some(opened) = opening.join_next().await {
            let opened = opened.map_err(|error| BenchError::Run(error.to_string()))?;
            sessions.push(opened.map_err(failed("switching Workspace"))?);
        }
        Ok((detail, sessions))
    }

    /// Stops driving, fails if a Session crashed or a `continue` was
    /// refused (the last ones in flight counted too), interrupts every
    /// Session, waits until each one has stopped, and checks for crashes
    /// again.
    pub(crate) async fn stop_streams(&self) -> Result<(), BenchError> {
        self.shared.driving.store(false, Ordering::SeqCst);
        wait_until("the last `continue` answered", || {
            self.shared.in_flight.load(Ordering::SeqCst) == 0
        })
        .await?;
        self.ensure_no_crashes()?;
        for (_, session) in &self.sessions {
            if self.client.interrupt_session(*session).await.is_err() {
                self.shared.refused.fetch_add(1, Ordering::Relaxed);
            }
        }
        wait_until("every Session stopped", || self.shared.all_settled()).await?;
        // A crash its feed told after the first check: a failed Session
        // counts as settled.
        self.ensure_no_crashes()
    }

    /// Fails when a Session streams again: its idle window would measure
    /// it.
    pub(crate) fn ensure_settled(&self) -> Result<(), BenchError> {
        if self.shared.all_settled() {
            return Ok(());
        }
        Err(BenchError::Run(
            "a Session ran on after it was interrupted".to_owned(),
        ))
    }

    /// Fails when a Session crashed, or the daemon refused one its
    /// `continue`: it stopped streaming, and a lighter load could pass the
    /// budgets.
    fn ensure_no_crashes(&self) -> Result<(), BenchError> {
        let states = lock(&self.shared.states);
        let expected = SessionState::Failed {
            failure: TurnFailure::ContextFull,
        };
        if self
            .context_full
            .is_some_and(|id| states.get(&id) != Some(&expected))
        {
            return Err(BenchError::Run(
                "the context-full fixture did not report ContextFull".into(),
            ));
        }
        let crashes = states
            .iter()
            .filter(|(id, state)| Some(**id) != self.context_full && crashed(**state))
            .count();
        let stalled = self.shared.stalled.load(Ordering::Relaxed);
        if crashes == 0 && stalled == 0 {
            return Ok(());
        }
        Err(BenchError::Run(format!(
            "{crashes} Sessions crashed and {stalled} `continue`s were refused during the load"
        )))
    }

    /// Ends every feed, and answers what they saw.
    pub(crate) async fn finish(mut self) -> Seen {
        self.feeds.shutdown().await;
        self.visible.shutdown().await;
        let latency = std::mem::take(&mut *lock(&self.shared.latency));
        Seen {
            latency,
            updates: self.shared.updates.load(Ordering::Relaxed),
            disconnects: self.shared.disconnects.load(Ordering::Relaxed),
            refused: self.shared.refused.load(Ordering::Relaxed),
        }
    }
}

/// Waits until `done`, at most [`PATIENCE`].
async fn wait_until(what: &str, done: impl Fn() -> bool) -> Result<(), BenchError> {
    let deadline = Instant::now() + PATIENCE;
    while !done() {
        if Instant::now() > deadline {
            return Err(BenchError::Run(format!("{what} took over 30 s")));
        }
        sleep(POLL).await;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use ensemblr_client::SessionState;
    use ensemblr_core::timeline::TurnFailure;

    use super::{crashed, settled, takes_message, worktree_of};

    #[test]
    fn five_sessions_over_two_children_put_one_or_more_in_each_child() {
        let children = [10_u32, 20];
        let spread: Vec<_> = (0..5).map(|index| worktree_of(index, &children)).collect();
        assert_eq!(spread, [None, Some(10), Some(20), None, Some(10)]);
    }

    #[test]
    fn a_workspace_without_children_keeps_every_session_in_the_root() {
        assert!((0..5).all(|index| worktree_of::<u32>(index, &[]).is_none()));
    }

    #[test]
    fn idle_and_rate_limited_sessions_are_sent_continue_and_crashed_ones_not() {
        assert!(takes_message(SessionState::Idle));
        assert!(takes_message(SessionState::Failed {
            failure: TurnFailure::RateLimit { resets_at: None }
        }));
        assert!(!takes_message(SessionState::Running));
        assert!(!takes_message(SessionState::Failed {
            failure: TurnFailure::Crash { exit: Some(101) }
        }));
        assert!(settled(SessionState::Failed {
            failure: TurnFailure::Crash { exit: Some(101) }
        }));
        assert!(!settled(SessionState::AwaitingApproval));
    }

    #[test]
    fn only_a_crash_is_a_crash_not_a_rate_limit_or_an_interrupt() {
        assert!(crashed(SessionState::Failed {
            failure: TurnFailure::Crash { exit: Some(101) }
        }));
        assert!(!crashed(SessionState::Failed {
            failure: TurnFailure::RateLimit { resets_at: None }
        }));
        assert!(!crashed(SessionState::Failed {
            failure: TurnFailure::Interrupted
        }));
        assert!(!crashed(SessionState::Idle));
    }
}
