//! Builder A's entities (phase 11): the compute queue's subscription,
//! which the sidebar's panel holds, the watch that tells a composer its
//! tab's modes or plan changed, and the requests the toggles and the
//! plan's review make.

use std::collections::HashMap;

use ensemblr_client::{Client, ClientError, FeedEvent, JobView, PlanAnswer, SessionSummary};
use ensemblr_core::modes::{ModeChange, SessionModes, apply_mode_change};
use ensemblr_core::queue::JobId;
use ensemblr_core::timeline::{EntryKind, TimelineSeq};
use ensemblr_core::{SessionId, WorkspaceId};
use gpui::{
    AnyWindowHandle, App, AppContext as _, AsyncApp, Context, Entity, EventEmitter, Global,
    Subscription, Task, WeakEntity,
};

use crate::model::agent::modes::ComposerModes;
use crate::model::chat::TabKey;
use crate::model::chat::timeline::Row;
use crate::state::app::AppState;
use crate::state::chat::composer::{ComposerEvent, ComposerState};
use crate::state::chat::timeline::SessionTimeline;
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

/// Turns `tab`'s Plan Mode (`plan`) or AFK on or off: a Session's through
/// the daemon, which decides which may be on; a draft tab's in its draft,
/// which its first message opens the Session with.
pub(crate) fn toggle(
    app: &Entity<AppState>,
    tab: TabKey,
    plan: bool,
    window: AnyWindowHandle,
    cx: &mut App,
) {
    let now = modes_of(app.read(cx), tab);
    let change = if plan {
        ModeChange::Plan(!now.plan)
    } else {
        ModeChange::Afk(!now.afk)
    };
    let TabKey::Session(session) = tab else {
        app.update(cx, |app, cx| {
            let draft = app.chat_mut().drafts.entry(tab).or_default();
            draft.modes = apply_mode_change(draft.modes, change);
            cx.notify();
        });
        return;
    };
    let target = app.clone();
    request(
        app,
        Some(session),
        window,
        cx,
        move |client| async move { client.set_session_modes(session, change).await },
        move |modes, cx| {
            target.update(cx, |app, cx| {
                let summary = app.store().sessions.get(&session).cloned();
                if let Some(summary) = summary {
                    let summary = SessionSummary { modes, ..summary };
                    app.session_changed(summary, cx);
                }
            });
        },
    );
}

/// Decides on `session`'s waiting plan. Approve carries the draft of its
/// composer, which empties once the daemon took it; a hand-off's new
/// Session joins the summaries.
pub(crate) fn answer(
    app: &Entity<AppState>,
    session: SessionId,
    answer: PlanAnswer,
    window: AnyWindowHandle,
    cx: &mut App,
) {
    let composer = composer_of(TabKey::Session(session), cx);
    let answer = match answer {
        PlanAnswer::Approve { .. } => PlanAnswer::Approve {
            message: composer
                .as_ref()
                .map(|composer| composer.read(cx).draft(cx).message)
                .filter(|message| !message.is_blank()),
        },
        answer => answer,
    };
    let carried = matches!(&answer, PlanAnswer::Approve { message: Some(_) });
    // One decision at a time: a second click while it's on its way sends
    // nothing.
    if !set_deciding(session, true, cx) {
        return;
    }
    let target = app.clone();
    request_settled(
        app,
        Some(session),
        window,
        cx,
        move |client| async move { client.answer_plan(session, answer).await },
        move |opened, cx| {
            if let Some(summary) = opened {
                target.update(cx, |app, cx| {
                    app.session_changed(summary, cx);
                });
            }
            if let Some(composer) = composer.filter(|_| carried) {
                composer.update(cx, |composer, cx| {
                    let tab = composer.tab();
                    composer.app().clone().update(cx, |app, _| {
                        app.chat_mut().drafts.entry(tab).or_default().message =
                            ensemblr_core::message::Message::default();
                    });
                    cx.emit(ComposerEvent::Sent);
                });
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

/// Cancels `job`.
pub(crate) fn cancel_job(
    app: &Entity<AppState>,
    job: JobId,
    window: AnyWindowHandle,
    cx: &mut App,
) {
    request(
        app,
        None,
        window,
        cx,
        move |client| async move { client.cancel_job(job).await },
        |(), _| {},
    );
}

/// Starts `job` now, past the slots.
pub(crate) fn start_job_now(
    app: &Entity<AppState>,
    job: JobId,
    window: AnyWindowHandle,
    cx: &mut App,
) {
    request(
        app,
        None,
        window,
        cx,
        move |client| async move { client.start_job_now(job).await },
        |(), _| {},
    );
}

/// Runs `work` through the client of the Environment that holds
/// `session`'s Workspace (the own for `None`) on `app`'s runtime, then
/// `done` with the answer; a refusal or a lost daemon is said in `window`.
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
    request_settled(app, session, window, cx, work, done, |_| {});
}

/// [`request`], then `settled` however it ended.
fn request_settled<T, W, F>(
    app: &Entity<AppState>,
    session: Option<SessionId>,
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
        let client = session.map_or_else(|| app.client(), |at| app.client_of_session(at));
        let (Some(client), Some(io)) = (client, app.io()) else {
            failed(window, failures::of(&ClientError::Disconnected), cx);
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
                    failed(window, failures::of(&error), cx);
                }
            }
        });
    })
    .detach();
}

/// Says in `window`, as a failure, why a request didn't go.
fn failed(window: AnyWindowHandle, text: String, cx: &mut App) {
    crate::state::toast::error(window, text, cx);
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

/// The compute queue, followed through the daemon for as long as the app
/// runs: one subscription however many panels show it.
pub(crate) struct Queue {
    jobs: Vec<JobView>,
    follow: Option<Task<()>>,
    _app: Option<Subscription>,
}

impl EventEmitter<Reveal> for Queue {}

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
                follow: None,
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
            follow: None,
            _app: None,
        });
        cx.set_global(Shared(queue.clone()));
        queue
    }

    /// Every job, as the daemon last said.
    pub(crate) fn jobs(&self) -> &[JobView] {
        &self.jobs
    }

    /// Follows the queue once `app` has a client; the client's feed
    /// reconnects by itself after that.
    fn follow(&mut self, app: &Entity<AppState>, cx: &mut Context<'_, Self>) {
        if self.follow.is_some() {
            return;
        }
        let app = app.read(cx);
        let (Some(client), Some(io)) = (app.client(), app.io()) else {
            return;
        };
        let client = client.clone();
        let mut feed = io.forward(move |sender| follow_queue(client, sender));
        self.follow = Some(cx.spawn(async move |this, cx| {
            while let Some(jobs) = feed.recv().await {
                if this
                    .update(cx, |queue, cx| queue.receive(jobs, cx))
                    .is_err()
                {
                    return;
                }
            }
        }));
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

/// Hands on every change: the jobs at the start, then all of them again
/// on each change; none while the daemon is gone, whose queue goes with
/// it.
async fn pump(client: &Client, sender: &UnboundedSender<Vec<JobView>>) {
    let mut feed = match client.subscribe_queue().await {
        Ok(feed) => feed,
        Err(error) => {
            tracing::warn!(%error, "the compute queue can't be followed");
            return;
        }
    };
    if sender.send(feed.start().to_vec()).is_err() {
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
