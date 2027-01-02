//! Builder A's entities (phase 11): the compute queue's subscription,
//! which the sidebar's panel holds, the watch that tells a composer its
//! tab's modes or plan changed, and the requests the toggles and the
//! plan's review make.

use std::collections::{BTreeMap, HashMap};

use ensemblr_client::{Client, ClientError, FeedEvent, JobView, PlanAnswer};
use ensemblr_core::modes::{ModeChange, SessionModes, apply_mode_change};
use ensemblr_core::queue::{JobId, JobOwner};
use ensemblr_core::timeline::{EntryKind, TimelineSeq};
use ensemblr_core::{EnvironmentId, SessionId, WorkspaceId};
use gpui::{
    AnyWindowHandle, App, AppContext as _, AsyncApp, Context, Entity, EventEmitter, Global,
    Subscription, Task, WeakEntity,
};

use crate::model::agent::modes::{ComposerModes, Review};
use crate::model::chat::TabKey;
use crate::model::chat::timeline::Row;
use crate::state::app::AppState;
use crate::state::chat::composer::ComposerState;
use crate::state::chat::timeline::SessionTimeline;
use crate::state::retry::{RETRY_FIRST, retried};
use crate::strings::failures;
use tokio::sync::mpsc::UnboundedSender;

/// The modes and the plan as the composer of `composer`'s tab shows them.
pub(crate) fn facts(composer: &Entity<ComposerState>, cx: &App) -> ComposerModes {
    let state = composer.read(cx);
    let app = state.app().read(cx);
    let detail = state
        .timeline()
        .and_then(|timeline| timeline.read(cx).detail());
    ComposerModes::of(state.tab(), app.store(), &app.chat().drafts, detail)
}

/// Tells one composer when its tab's modes or plan change: a mode set
/// elsewhere, a plan the agent submits or the user decides.
///
/// shortcut: the composer's own `Facts` (phase 8's) don't carry the modes
/// or the plan, so it draws only when something else changes; this watch
/// notifies it. Delete it once `ui::chat::composer::Facts` holds
/// [`ComposerModes`].
pub(crate) struct ModesWatch {
    composer: WeakEntity<ComposerState>,
    seen: ComposerModes,
    _subscriptions: Vec<Subscription>,
}

/// Each tab's composer, for the commands, which run on the window's root
/// with no composer at hand.
#[derive(Default)]
struct Composers(HashMap<TabKey, WeakEntity<ComposerState>>);

impl Global for Composers {}

impl ModesWatch {
    /// Watches `composer`'s tab.
    pub(crate) fn new(composer: &Entity<ComposerState>, cx: &mut Context<'_, Self>) -> Self {
        let state = composer.read(cx);
        let (tab, app, timeline) = (state.tab(), state.app().clone(), state.timeline().cloned());
        let composers = &mut cx.default_global::<Composers>().0;
        composers.retain(|_, composer| composer.upgrade().is_some());
        composers.insert(tab, composer.downgrade());
        let mut subscriptions = vec![cx.observe(&app, |this, _, cx| this.refresh(cx))];
        if let Some(timeline) = timeline {
            subscriptions.push(cx.observe(&timeline, |this, _, cx| this.refresh(cx)));
        }
        Self {
            composer: composer.downgrade(),
            seen: facts(composer, cx),
            _subscriptions: subscriptions,
        }
    }

    fn refresh(&mut self, cx: &mut Context<'_, Self>) {
        let Some(composer) = self.composer.upgrade() else {
            return;
        };
        let now = facts(&composer, cx);
        if now != self.seen {
            self.seen = now;
            composer.update(cx, |_, cx| cx.notify());
        }
    }
}

/// The composer of `tab`, while it is drawn.
pub(crate) fn composer_of(tab: TabKey, cx: &App) -> Option<Entity<ComposerState>> {
    cx.try_global::<Composers>()
        .and_then(|composers| composers.0.get(&tab))
        .and_then(WeakEntity::upgrade)
}

/// The open tab of the selected Workspace.
pub(crate) fn open_tab(app: &Entity<AppState>, cx: &App) -> Option<(WorkspaceId, TabKey)> {
    let app = app.read(cx);
    let workspace = app.selected()?;
    let tab = app.chat().workspaces.get(&workspace)?.active?;
    Some((workspace, tab))
}

/// The modes `tab` has now.
fn modes_of(app: &AppState, tab: TabKey) -> SessionModes {
    match tab {
        TabKey::Session(session) => app
            .store()
            .sessions
            .get(&session)
            .map(|summary| summary.modes)
            .unwrap_or_default(),
        TabKey::Draft(_) => app
            .chat()
            .drafts
            .get(&tab)
            .map(|draft| draft.modes)
            .unwrap_or_default(),
    }
}

/// Flips `tab`'s Plan Mode (`plan`) or AFK, as the keyboard command does.
pub(crate) fn toggle(
    app: &Entity<AppState>,
    tab: TabKey,
    plan: bool,
    window: AnyWindowHandle,
    cx: &mut App,
) {
    let now = modes_of(app.read(cx), tab);
    let on = if plan { now.plan } else { now.afk };
    set_mode(app, tab, plan, !on, window, cx);
}

/// Sets `tab`'s Plan Mode (`plan`) or AFK to `on`, never toggling: a Session's
/// through the daemon, which decides which may be on and whose summaries
/// feed shows the result (an answer arriving after a newer change from
/// another client would show a stale mode); a draft tab's in its draft,
/// which its first message opens the Session with. `app` holds the draft; a
/// refusal is said in `window`; `cx` runs the request.
pub(crate) fn set_mode(
    app: &Entity<AppState>,
    tab: TabKey,
    plan: bool,
    on: bool,
    window: AnyWindowHandle,
    cx: &mut App,
) {
    let change = if plan {
        ModeChange::Plan(on)
    } else {
        ModeChange::Afk(on)
    };
    let TabKey::Session(session) = tab else {
        app.update(cx, |app, cx| {
            let draft = app.chat_mut().edit_draft(tab);
            draft.modes = apply_mode_change(draft.modes, change);
            cx.notify();
        });
        return;
    };
    request(
        app,
        Some(session),
        window,
        cx,
        move |client| async move { client.set_session_modes(session, change).await },
        |_modes, _cx| {},
    );
}

/// Decides on `session`'s waiting plan, the revision its tab shows, so a
/// newer one another client's Refine brought in isn't decided unseen; a tab
/// whose plan hasn't loaded yet sends nothing, its bar showing the
/// decisions waiting ([`Review::Pending`]).
/// Approve carries the draft of its
/// composer, which empties once the daemon took it; a hand-off's new
/// Session joins the summaries unless the summaries feed brought it first,
/// whose summary is newer than the answer's. One decision at a time: a
/// second click while one is on its way sends nothing. The draft settles in
/// the tab's composer as it is when the answer comes, since a tab switch
/// meanwhile builds another.
///
/// Asks `app`'s daemon from `window`, through `cx`; `tab` and `answer` say
/// which tab decides and what.
pub(crate) fn answer(
    app: &Entity<AppState>,
    session: SessionId,
    answer: PlanAnswer,
    window: AnyWindowHandle,
    cx: &mut App,
) {
    let composer = composer_of(TabKey::Session(session), cx);
    let approves = matches!(answer, PlanAnswer::Approve { .. });
    if approves
        && let Some(composer) = &composer
        && composer.update(cx, ComposerState::waits_for_storing)
    {
        return;
    }
    let answer = match answer {
        PlanAnswer::Approve { .. } => PlanAnswer::Approve {
            message: composer
                .as_ref()
                .map(|composer| composer.read(cx).draft(cx).message)
                .filter(|message| !message.is_blank()),
        },
        answer => answer,
    };
    let carried = match &answer {
        PlanAnswer::Approve { message } => message.clone(),
        _ => None,
    };
    let Some(revision) = composer
        .as_ref()
        .and_then(|composer| match facts(composer, cx).review {
            Some(Review::Pending { revision, .. }) => revision,
            _ => None,
        })
    else {
        return;
    };
    if !set_deciding(session, true, cx) {
        return;
    }
    let target = app.clone();
    request_to(
        app,
        At::Session(Some(session)),
        window,
        cx,
        move |client| async move {
            client
                .answer_revision(session, Some(revision), answer)
                .await
        },
        move |opened, cx| {
            if let Some(summary) = opened {
                target.update(cx, |app, cx| {
                    if !app.store().sessions.contains_key(&summary.id) {
                        app.session_changed(summary, cx);
                    }
                });
            }
            let composer = composer_of(TabKey::Session(session), cx).or(composer);
            if let (Some(composer), Some(carried)) = (composer, carried) {
                composer.update(cx, |composer, cx| composer.settle_approved(&carried, cx));
            }
        },
        move |cx| {
            set_deciding(session, false, cx);
        },
    );
}

/// Opens the plan in `timeline`: its card, the newest, opened whole and
/// scrolled into view; the newest entries when the window doesn't hold it.
pub(crate) fn reveal_plan(timeline: &Entity<SessionTimeline>, cx: &mut App) {
    timeline.update(cx, |timeline, cx| {
        let found = timeline
            .rows()
            .iter()
            .enumerate()
            .rev()
            .find_map(|(at, row)| match row {
                Row::Entry(entry) if matches!(entry.entry.kind, EntryKind::Plan { .. }) => {
                    Some((at, entry.entry.seq))
                }
                _ => None,
            });
        let Some((at, seq)) = found else {
            timeline.jump_to_latest(cx);
            return;
        };
        // Entries count from 1, so seq 0 is never toggled: it says the default.
        if timeline.is_expanded(seq) == timeline.is_expanded(TimelineSeq(0)) {
            timeline.toggle(seq, cx);
        }
        timeline.list().scroll_to_reveal_item(at);
        cx.notify();
    });
}

/// Cancels `job`, on the Machine of `owner`, whose queue it is in.
pub(crate) fn cancel_job(
    app: &Entity<AppState>,
    owner: JobOwner,
    job: JobId,
    window: AnyWindowHandle,
    cx: &mut App,
) {
    request_to(
        app,
        At::Owner(owner),
        window,
        cx,
        move |client| async move { client.cancel_job(job).await },
        |(), _| {},
        |_| {},
    );
}

/// Starts `job` now, past the slots of the Machine of `owner`.
pub(crate) fn start_job_now(
    app: &Entity<AppState>,
    owner: JobOwner,
    job: JobId,
    window: AnyWindowHandle,
    cx: &mut App,
) {
    request_to(
        app,
        At::Owner(owner),
        window,
        cx,
        move |client| async move { client.start_job_now(job).await },
        |(), _| {},
        |_| {},
    );
}

/// Runs `work` through the client of the Environment that holds
/// `session`'s Workspace (the own for `None`) on `app`'s runtime, then
/// `done` with the answer; a refusal or a lost daemon is said in `window`.
///
/// Runs in `cx`.
pub(crate) fn request<T, W, F>(
    app: &Entity<AppState>,
    session: Option<SessionId>,
    window: AnyWindowHandle,
    cx: &mut App,
    work: W,
    done: impl FnOnce(T, &mut App) + 'static,
) where
    W: FnOnce(Client) -> F,
    F: Future<Output = Result<T, ClientError>> + Send + 'static,
    T: Send + 'static,
{
    request_to(app, At::Session(session), window, cx, work, done, |_| {});
}

/// Whose client a request goes to.
#[derive(Debug, Clone, Copy)]
enum At {
    /// The Environment that holds this Session's Workspace; the own for
    /// `None`.
    Session(Option<SessionId>),
    /// The Environment whose compute queue holds a job of this owner.
    Owner(JobOwner),
}

/// [`request`] on the client `at` names, then `settled` however it ended.
///
/// `app`, `window`, `cx`, `work` and `done` are as there.
fn request_to<T, W, F>(
    app: &Entity<AppState>,
    at: At,
    window: AnyWindowHandle,
    cx: &mut App,
    work: W,
    done: impl FnOnce(T, &mut App) + 'static,
    settled: impl FnOnce(&mut App) + 'static,
) where
    W: FnOnce(Client) -> F,
    F: Future<Output = Result<T, ClientError>> + Send + 'static,
    T: Send + 'static,
{
    let running = {
        let app = app.read(cx);
        let client = match at {
            At::Session(None) => app.client(),
            At::Session(Some(session)) => app.client_of_session(session),
            At::Owner(owner) => app.client_of_owner(&owner),
        };
        let (Some(client), Some(io)) = (client, app.io()) else {
            crate::state::toast::error(window, failures::of(&ClientError::Disconnected), cx);
            settled(cx);
            return;
        };
        io.run(work(client.clone()))
    };
    cx.spawn(async move |cx: &mut AsyncApp| {
        let outcome = running.await.unwrap_or(Err(ClientError::Disconnected));
        cx.update(|cx| {
            settled(cx);
            match outcome {
                Ok(answer) => done(answer, cx),
                Err(error) => {
                    tracing::warn!(%error, "the daemon refused");
                    crate::state::toast::error(window, failures::of(&error), cx);
                }
            }
        });
    })
    .detach();
}

/// The Sessions whose plan decision is on its way: the card's buttons wait.
#[derive(Default)]
struct Deciding(std::collections::HashSet<SessionId>);

impl Global for Deciding {}

/// Whether `session`'s plan decision is on its way.
pub(crate) fn deciding(session: SessionId, cx: &App) -> bool {
    cx.try_global::<Deciding>()
        .is_some_and(|deciding| deciding.0.contains(&session))
}

/// Marks `session` deciding, or done; answers false when it already was.
fn set_deciding(session: SessionId, on: bool, cx: &mut App) -> bool {
    let deciding = &mut cx.default_global::<Deciding>().0;
    let changed = if on {
        deciding.insert(session)
    } else {
        deciding.remove(&session)
    };
    cx.refresh_windows();
    changed
}

/// Asks the queue's panel to come into view.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Reveal;

/// The compute queue of every Ready Environment, followed through its
/// daemon for as long as the app runs: one subscription per Machine however
/// many panels show it, their jobs together as the sidebar's Workspaces are.
pub(crate) struct Queue {
    jobs: Vec<JobView>,
    each: BTreeMap<EnvironmentId, Vec<JobView>>,
    follows: BTreeMap<EnvironmentId, Task<()>>,
    _app: Option<Subscription>,
}

impl EventEmitter<Reveal> for Queue {}

/// How long after an Environment's queue feed ended it is followed again.
const REFOLLOW: std::time::Duration = std::time::Duration::from_secs(30);

/// The app's one [`Queue`].
struct Shared(Entity<Queue>);

impl Global for Shared {}

impl Queue {
    /// The app's queue, made and followed the first time it is asked for.
    pub(crate) fn of(app: &Entity<AppState>, cx: &mut App) -> Entity<Self> {
        if let Some(Shared(queue)) = cx.try_global::<Shared>() {
            return queue.clone();
        }
        let queue = cx.new(|cx| {
            let mut queue = Self {
                jobs: Vec::new(),
                each: BTreeMap::new(),
                follows: BTreeMap::new(),
                _app: Some(cx.observe(
                    app,
                    |queue: &mut Self, app: Entity<AppState>, cx: &mut Context<'_, Self>| {
                        queue.follow(&app, cx);
                    },
                )),
            };
            queue.follow(app, cx);
            queue
        });
        cx.set_global(Shared(queue.clone()));
        queue
    }

    /// The app's queue holding `jobs` and following nothing: the snapshots'
    /// and view tests' way to show one with no daemon.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) fn showing(jobs: Vec<JobView>, cx: &mut App) -> Entity<Self> {
        let queue = cx.new(|_| Self {
            jobs,
            each: BTreeMap::new(),
            follows: BTreeMap::new(),
            _app: None,
        });
        cx.set_global(Shared(queue.clone()));
        queue
    }

    /// Every job of every Ready Environment, as their daemons last said.
    pub(crate) fn jobs(&self) -> &[JobView] {
        &self.jobs
    }

    /// Follows the queue of each Environment that became Ready, and lets go
    /// of each that isn't any more, its jobs with it. A followed client's
    /// feed reconnects by itself.
    fn follow(&mut self, entity: &Entity<AppState>, cx: &mut Context<'_, Self>) {
        let app = entity.read(cx);
        let Some(io) = app.io().cloned() else {
            return;
        };
        let ready = app.ready_clients();
        self.follows
            .retain(|env, _| ready.iter().any(|(ready, _)| ready == env));
        let follows = &self.follows;
        let before = self.each.len();
        self.each.retain(|env, _| follows.contains_key(env));
        if self.each.len() != before {
            self.merge(cx);
        }
        for (env, client) in ready {
            if self.follows.contains_key(&env) {
                continue;
            }
            let mut feed = io.forward(move |sender| follow_queue(client, sender));
            let entity = entity.clone();
            let task = cx.spawn(async move |this, cx| {
                while let Some(jobs) = feed.recv().await {
                    if this
                        .update(cx, |queue, cx| queue.receive_from(env, jobs, cx))
                        .is_err()
                    {
                        return;
                    }
                }
                // The feed ended for a reason waiting won't fix, such as a
                // daemon that came back on another version: its jobs go now,
                // and after a pause it is followed again, if still Ready.
                let _gone = this.update(cx, |queue, cx| queue.forget(env, cx));
                cx.background_executor().timer(REFOLLOW).await;
                let _gone = this.update(cx, |queue, cx| {
                    if let Some(ended) = queue.follows.remove(&env) {
                        ended.detach();
                    }
                    queue.follow(&entity, cx);
                });
            });
            self.follows.insert(env, task);
        }
    }

    /// Drops `env`'s jobs, whose feed ended.
    fn forget(&mut self, env: EnvironmentId, cx: &mut Context<'_, Self>) {
        if self.each.remove(&env).is_some() {
            self.merge(cx);
        }
    }

    /// Takes `env`'s jobs as they are now.
    fn receive_from(&mut self, env: EnvironmentId, jobs: Vec<JobView>, cx: &mut Context<'_, Self>) {
        if self.each.get(&env) != Some(&jobs) {
            self.each.insert(env, jobs);
            self.merge(cx);
        }
    }

    /// Joins every Environment's jobs; draws again only when they changed.
    fn merge(&mut self, cx: &mut Context<'_, Self>) {
        let jobs: Vec<JobView> = self.each.values().flatten().cloned().collect();
        self.receive(jobs, cx);
    }

    /// Takes the jobs as they are now; draws again only when they changed.
    pub(crate) fn receive(&mut self, jobs: Vec<JobView>, cx: &mut Context<'_, Self>) {
        if jobs != self.jobs {
            self.jobs = jobs;
            cx.notify();
        }
    }
}

/// Follows the queue until nobody listens; dropping the feed when that
/// happens ends the subscription at the daemon too.
async fn follow_queue(client: Client, sender: UnboundedSender<Vec<JobView>>) {
    tokio::select! {
        () = sender.closed() => {}
        () = pump(&client, &sender) => {}
    }
}

/// Sends the opening jobs and every change from `client` through `sender`.
/// A first subscription lost to a dropped connection is asked for again.
/// Returns when the sender closes or a permanent subscription failure occurs.
async fn pump(client: &Client, sender: &UnboundedSender<Vec<JobView>>) {
    let opened = retried(
        || client.subscribe_queue(),
        RETRY_FIRST,
        |error, _| tracing::debug!(%error, "the compute queue is asked for again"),
    )
    .await;
    let mut feed = match opened {
        Ok(feed) => feed,
        Err(error) => {
            tracing::warn!(%error, "the compute queue can't be followed");
            return;
        }
    };
    if sender.send(feed.start().clone()).is_err() {
        return;
    }
    loop {
        let jobs = match feed.next().await {
            Ok(FeedEvent::Changed(jobs) | FeedEvent::Resubscribed(jobs)) => jobs,
            Ok(FeedEvent::Disconnected) => Vec::new(),
            Err(error) => {
                tracing::warn!(%error, "the compute queue stopped");
                return;
            }
        };
        if sender.send(jobs).is_err() {
            return;
        }
    }
}

#[cfg(test)]
mod queue_tests {
    use serde_json::json;

    use crate::state::fake_daemon::retry::first_after_a_drop;

    /// Checks that the queue receives its jobs after its first subscription drops.
    #[test]
    fn the_queue_is_followed_when_its_first_subscription_is_dropped() {
        let first = first_after_a_drop(
            json!({"ok": {"type": "agent", "agent": "jobs", "jobs": []}}),
            super::follow_queue,
        );
        assert!(first.is_some_and(|jobs| jobs.is_empty()));
    }
}

#[cfg(test)]
mod deciding_tests {
    use ensemblr_core::SessionId;
    use gpui::TestAppContext;

    use super::{deciding, set_deciding};

    #[gpui::test]
    fn a_plan_is_decided_once_while_its_answer_is_on_its_way(cx: &mut TestAppContext) {
        let session = SessionId::from_uuid(uuid::Uuid::from_u128(7));
        cx.update(|cx| {
            assert!(set_deciding(session, true, cx), "the first click sends");
            assert!(!set_deciding(session, true, cx), "the second waits");
            assert!(deciding(session, cx));
            set_deciding(session, false, cx);
            assert!(!deciding(session, cx));
        });
    }
}
