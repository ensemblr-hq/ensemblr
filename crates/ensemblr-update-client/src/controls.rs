//! GPUI ownership of the shared update controls and their in-flight actions.

use std::future::Future;
use std::time::Duration;

use ensemblr_base::update::{UpdateRestart, UpdateSnapshot};
use ensemblr_runtime::Io;
use gpui::{AnyWindowHandle, App, Context, Entity, Task, WeakEntity};
use tokio::sync::mpsc::UnboundedSender;

use super::model::{Approval, Model, NoticeKey};

const DEFER_LIMIT: Duration = Duration::from_millis(500);

/// How long the notice of a check's result stays up: the design language's
/// six seconds for an information toast.
const CHECKED_FOR: Duration = Duration::from_secs(6);

/// The current snapshot and changes from a local update subscription.
pub trait UpdateSubscription: Send {
    /// Returns the initial snapshot received from the daemon.
    fn snapshot(&self) -> &UpdateSnapshot;
    /// Waits for the next snapshot or a terminal failure.
    fn next(&mut self) -> impl Future<Output = Result<UpdateSnapshot, RequestFailure>> + Send;
}

/// The failure of a request, with optional app-localized detail.
#[derive(Debug)]
pub enum RequestFailure {
    /// The pinned daemon connection closed.
    Disconnected,
    /// The request was sent and the reply did not arrive before the deadline.
    Unconfirmed,
    /// A live daemon refused or the request could not be sent.
    Failed(String),
}

impl RequestFailure {
    /// Any localized detail the app supplied.
    pub(super) fn message(self) -> String {
        match self {
            Self::Disconnected | Self::Unconfirmed => String::new(),
            Self::Failed(message) => message,
        }
    }
}

/// Provides the local daemon's snapshots and operations to the update controls.
pub trait UpdateEndpoint: Clone + Send + 'static {
    /// Reads the initial snapshot and opens a subscription for changes.
    fn subscribe(
        &self,
    ) -> impl Future<Output = Result<impl UpdateSubscription, RequestFailure>> + Send;
    /// Saves the chosen preference on this Machine.
    fn set_automatic(
        &self,
        enabled: bool,
    ) -> impl Future<Output = Result<(), RequestFailure>> + Send;
    /// Checks for updates now and returns the snapshot the check left.
    fn check(&self) -> impl Future<Output = Result<UpdateSnapshot, RequestFailure>> + Send;
    /// Installs the shown version when at most `approved` items would be interrupted.
    fn restart(
        &self,
        version: String,
        approved: u32,
    ) -> impl Future<Output = Result<UpdateRestart, RequestFailure>> + Send;
    /// Requests that the daemon install `version` on its next start.
    fn defer(
        &self,
        version: String,
    ) -> impl Future<Output = Result<UpdateRestart, RequestFailure>> + Send;
}

/// What this app's daemon includes in its interruption count.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunningWork {
    TurnsScriptsAndJobs,
    TurnsAndWaitingMessages,
}

struct QuestionAfterRefresh {
    id: u64,
    version: String,
    count: usize,
    window: AnyWindowHandle,
}

/// Presents a counted restart question in the window that started it.
type Present<C> =
    fn(&WeakEntity<Updates<C>>, AnyWindowHandle, String, Approval, RunningWork, &mut App);
type BeforeRestart = fn(String, AnyWindowHandle, &mut App);

/// One update controller per app process, shared by all windows and entry points.
#[derive(Debug)]
pub struct Updates<C> {
    link: Option<(C, Io)>,
    link_generation: u64,
    watch: Option<Task<()>>,
    pub(super) model: Model,
    work: RunningWork,
    confirmation_window: Option<gpui::Subscription>,
    exit: fn(&mut App),
    present: Present<C>,
    before_restart: Option<BeforeRestart>,
}

impl<C: UpdateEndpoint> Updates<C> {
    /// Creates an offline controller with the app's exit and question presenter.
    #[must_use]
    pub fn new(work: RunningWork, exit: fn(&mut App), present: Present<C>) -> Self {
        Self {
            link: None,
            link_generation: 0,
            watch: None,
            model: Model::default(),
            work,
            confirmation_window: None,
            exit,
            present,
            before_restart: None,
        }
    }

    /// Runs the app's unsaved-edit guard before requesting a visible restart.
    #[must_use]
    pub const fn with_restart_guard(mut self, guard: BeforeRestart) -> Self {
        self.before_restart = Some(guard);
        self
    }

    /// The last snapshot and actions for a view to render.
    #[must_use]
    pub const fn model(&self) -> &Model {
        &self.model
    }

    /// Dismisses the currently displayed notice identified by `key`.
    pub fn dismiss(&mut self, key: NoticeKey, cx: &mut Context<'_, Self>) {
        self.model.dismiss(key);
        cx.notify();
    }

    /// Connects to the local daemon through `client` and installs a fresh snapshot before enabling actions.
    pub fn connect(&mut self, client: C, io: Io, cx: &mut Context<'_, Self>) {
        self.model.disconnect();
        self.link_generation = self.link_generation.wrapping_add(1);
        self.confirmation_window = None;
        self.link = Some((client, io));
        self.model.disconnected = false;
        self.follow(None, cx);
    }

    /// Drops the watcher and approvals after a summaries-feed disconnect.
    pub fn disconnect(&mut self, cx: &mut Context<'_, Self>) {
        self.link_generation = self.link_generation.wrapping_add(1);
        self.link = None;
        self.watch = None;
        self.model.disconnect();
        self.confirmation_window = None;
        cx.notify();
    }

    /// Returns the actionable version for desktop commands, if the controls are free.
    #[must_use]
    pub fn available_restart(&self) -> Option<&str> {
        (!self.model.busy()).then(|| self.model.ready()).flatten()
    }

    /// Builds offline controls showing `snapshot` and the app's `work` count.
    #[cfg(feature = "test-support")]
    #[must_use]
    pub fn fixture(snapshot: UpdateSnapshot, work: RunningWork, present: Present<C>) -> Self {
        let mut controls = Self::new(work, |_| {}, present);
        controls.model.replace(snapshot);
        controls
    }

    /// Starts a fresh watch and resolves an action against its first snapshot when needed.
    fn follow(&mut self, mut after: Option<QuestionAfterRefresh>, cx: &mut Context<'_, Self>) {
        let Some((client, io)) = self.link.clone() else {
            return;
        };
        let mut feed = io.forward(move |send| forward_snapshots(client, send));
        self.watch = Some(cx.spawn(async move |this, cx| {
            while let Some(result) = feed.recv().await {
                let stopping = result.is_err();
                if this
                    .update(cx, |this, cx| this.observed(result, after.take(), cx))
                    .is_err()
                    || stopping
                {
                    return;
                }
            }
            let _gone = this.update(cx, |this, cx| {
                this.observed(worker_unavailable(), after, cx);
            });
        }));
        cx.notify();
    }

    /// Publishes the latest daemon answer, then resolves a request waiting for it.
    fn observed(
        &mut self,
        result: Result<UpdateSnapshot, RequestFailure>,
        after: Option<QuestionAfterRefresh>,
        cx: &mut Context<'_, Self>,
    ) {
        match result {
            Ok(snapshot) => {
                if let Some(id) = self.model.observe(snapshot) {
                    Self::expire_check(id, cx);
                }
            }
            Err(error) => {
                tracing::debug!(?error, "couldn't watch application updates");
                self.model.forget_snapshot();
            }
        }
        self.model.refreshed();
        if let Some(QuestionAfterRefresh {
            id,
            version,
            count,
            window,
        }) = after
            && let Some(approval) =
                self.model
                    .restart_answer(id, &version, Ok(UpdateRestart::TurnsRunning { count }))
        {
            self.show_confirmation(window, version, approval, cx);
        }
        cx.notify();
    }

    /// Displays `approval` in the originating window and cancels it if the window closes.
    fn show_confirmation(
        &mut self,
        window: AnyWindowHandle,
        version: String,
        approval: Approval,
        cx: &mut Context<'_, Self>,
    ) {
        if approval.id() != approval.question() {
            return;
        }
        let this = cx.weak_entity();
        let closing = this.clone();
        self.confirmation_window = Some(cx.on_window_closed(move |cx, closed| {
            if closed == window.window_id() {
                Self::cancel(&closing, approval, cx);
            }
        }));
        let work = self.work;
        let present = self.present;
        cx.defer(move |cx| present(&this, window, version, approval, work, cx));
    }

    /// Opens the counted interruption question in a fixture.
    #[cfg(feature = "test-support")]
    pub fn preview_confirmation(
        &mut self,
        count: usize,
        window: AnyWindowHandle,
        cx: &mut Context<'_, Self>,
    ) {
        if let Some(version) = self.model.ready().map(str::to_owned)
            && let Some(id) = self.model.begin_restart(&version, None)
            && let Some(approval) =
                self.model
                    .restart_answer(id, &version, Ok(UpdateRestart::TurnsRunning { count }))
        {
            self.show_confirmation(window, version, approval, cx);
        }
    }

    /// Shows the request in flight for a fixture that needs paused controls.
    #[cfg(feature = "test-support")]
    pub fn preview_restart_pending(&mut self, cx: &mut Context<'_, Self>) {
        if let Some(version) = self.model.ready().map(str::to_owned) {
            self.model.begin_restart(&version, None);
            cx.notify();
        }
    }

    /// Saves the new switch value, retaining the current value until the daemon answers.
    pub fn set_automatic(&mut self, enabled: bool, cx: &mut Context<'_, Self>) {
        let Some((client, io)) = self.link.clone() else {
            return;
        };
        let Some(id) = self.model.begin_set(enabled) else {
            return;
        };
        let answer = io.run(async move { client.set_automatic(enabled).await });
        cx.spawn(async move |this, cx| {
            let answer = answer.await.unwrap_or_else(worker_unavailable);
            let _gone = this.update(cx, |this, cx| {
                if !this.model.owns(id) {
                    return;
                }
                if matches!(answer, Err(RequestFailure::Disconnected)) {
                    this.disconnect(cx);
                    return;
                }
                this.model
                    .set_answer(id, enabled, answer.map_err(RequestFailure::message));
                this.follow(None, cx);
            });
        })
        .detach();
        cx.notify();
    }

    /// Asks the daemon to check for updates now, for the user, when
    /// [`Model::can_check`] allows it. What the check found shows as a
    /// notice for [`CHECKED_FOR`]; a release it found shows as its own.
    pub fn check(&mut self, cx: &mut Context<'_, Self>) {
        let Some((client, io)) = self.link.clone() else {
            return;
        };
        let Some(id) = self.model.begin_check() else {
            return;
        };
        let generation = self.link_generation;
        let answer = io.run(async move { client.check().await });
        cx.spawn(async move |this, cx| {
            let answer = answer.await.unwrap_or_else(worker_unavailable);
            let _gone = this.update(cx, |this, cx| this.checked(id, generation, answer, cx));
        })
        .detach();
        cx.notify();
    }

    /// Folds check `id`'s `answer`, sent on link `generation`, into the
    /// model. A check still running is followed on a fresh watch, whose
    /// first snapshot may already show it over.
    fn checked(
        &mut self,
        id: u64,
        generation: u64,
        answer: Result<UpdateSnapshot, RequestFailure>,
        cx: &mut Context<'_, Self>,
    ) {
        let same_link = self.link_generation == generation;
        if matches!(answer, Err(RequestFailure::Disconnected)) && same_link {
            self.disconnect(cx);
            return;
        }
        let answer = answer.map_err(|error| {
            tracing::debug!(?error, "couldn't check for application updates");
        });
        if self.model.check_answer(id, answer) {
            Self::expire_check(id, cx);
        } else if self.model.check_running() && same_link {
            self.follow(None, cx);
        }
        cx.notify();
    }

    /// Takes the notice of check `id`'s result down after [`CHECKED_FOR`].
    fn expire_check(id: u64, cx: &mut Context<'_, Self>) {
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(CHECKED_FOR).await;
            let _gone = this.update(cx, |this, cx| this.dismiss(NoticeKey::Checked(id), cx));
        })
        .detach();
    }

    /// Requests `version` from a visible update surface with an approval of zero.
    pub fn restart(
        &mut self,
        version: String,
        window: AnyWindowHandle,
        cx: &mut Context<'_, Self>,
    ) {
        if self.available_restart() != Some(version.as_str()) {
            return;
        }
        if let Some(guard) = self.before_restart {
            cx.defer(move |cx| guard(version, window, cx));
        } else {
            self.request_restart(version, window, None, cx);
        }
    }

    /// Sends a restart if its `version` and optional approval still own the controls.
    pub fn request_restart(
        &mut self,
        version: String,
        window: AnyWindowHandle,
        approval: Option<Approval>,
        cx: &mut Context<'_, Self>,
    ) {
        let Some((client, io)) = self.link.clone() else {
            return;
        };
        let Some(id) = self
            .model
            .begin_restart(&version, approval.map(|approval| approval.id))
        else {
            return;
        };
        let requested = version.clone();
        let generation = self.link_generation;
        let approved = approval.map_or(0, |approval| {
            u32::try_from(approval.count()).unwrap_or(u32::MAX)
        });
        let answer = io.run(async move { client.restart(requested, approved).await });
        cx.spawn(async move |this, cx| {
            let answer = answer.await.unwrap_or_else(worker_unavailable);
            let _gone = this.update(cx, |this, cx| {
                this.restart_finished(id, generation, version, window, answer, cx);
            });
        })
        .detach();
        cx.notify();
    }

    /// Resolves this request's own result. Only that pin may open an approval.
    fn restart_finished(
        &mut self,
        id: u64,
        generation: u64,
        version: String,
        window: AnyWindowHandle,
        answer: Result<UpdateRestart, RequestFailure>,
        cx: &mut Context<'_, Self>,
    ) {
        if !self.model.owns(id) {
            return;
        }
        let same_link = self.link_generation == generation;
        match answer {
            Ok(UpdateRestart::Accepted) => self.release(cx),
            Err(RequestFailure::Disconnected) => {
                self.model.restart_unconfirmed(id);
                if same_link {
                    self.disconnect(cx);
                }
            }
            Err(RequestFailure::Unconfirmed) => {
                self.model.restart_unconfirmed(id);
                if same_link {
                    self.follow(None, cx);
                }
            }
            Ok(UpdateRestart::TurnsRunning { count }) if same_link => {
                self.model.restart_replied(id);
                self.follow(
                    Some(QuestionAfterRefresh {
                        id,
                        version,
                        count,
                        window,
                    }),
                    cx,
                );
            }
            answer => {
                let refused_offer = matches!(
                    answer,
                    Ok(UpdateRestart::Stale | UpdateRestart::Unavailable)
                );
                if same_link && matches!(answer, Ok(UpdateRestart::Failed { .. })) {
                    self.model.refresh_failed_install(&version);
                }
                let answer = match answer {
                    Ok(UpdateRestart::TurnsRunning { .. }) => Ok(UpdateRestart::Stale),
                    other => other.map_err(RequestFailure::message),
                };
                self.model.restart_answer(id, &version, answer);
                if same_link {
                    if refused_offer {
                        self.model.await_refresh();
                    }
                    self.follow(None, cx);
                }
            }
        }
        cx.notify();
    }

    /// Releases the old instance once for a restart it requested.
    fn release(&mut self, cx: &mut Context<'_, Self>) {
        if self.model.begin_quit() {
            cx.notify();
            cx.defer(self.exit);
        }
    }

    /// Drops the specified confirmation when its dialog is cancelled or its window is gone.
    pub fn cancel(this: &WeakEntity<Self>, approval: Approval, cx: &mut App) {
        let _gone = this.update(cx, |this, cx| {
            this.model.cancel(approval);
            cx.notify();
        });
    }

    /// For an explicit Quit, defers the ready update for at most half a second, then calls `exit`.
    pub fn quit(controls: Option<&Entity<Self>>, exit: fn(&mut App), cx: &mut App) {
        let Some(deferral) = Self::defer_for_quit(controls, cx) else {
            return;
        };
        cx.spawn(async move |cx| {
            deferral.await;
            cx.update(exit);
        })
        .detach();
    }

    /// Reserves Quit once and starts its bounded update deferral, if a local release is ready.
    pub fn defer_for_quit(
        controls: Option<&Entity<Self>>,
        cx: &mut App,
    ) -> Option<impl Future<Output = ()> + use<C>> {
        let ready = if let Some(controls) = controls {
            controls.update(cx, |this, cx| {
                if !this.model.begin_quit() {
                    return None;
                }
                cx.notify();
                let version = this
                    .model
                    .can_defer()
                    .then(|| this.model.ready().map(str::to_owned))
                    .flatten();
                Some(this.link.clone().zip(version))
            })?
        } else {
            None
        };
        let deferred = ready.map(|((client, io), version)| io.run(defer(client, version)));
        Some(async move {
            if let Some(deferred) = deferred {
                deferred.await;
            }
        })
    }
}

/// Sends the initial snapshot and subsequent changes until the receiver closes or a read fails.
async fn forward_snapshots<C: UpdateEndpoint>(
    client: C,
    send: UnboundedSender<Result<UpdateSnapshot, RequestFailure>>,
) {
    let mut feed = match client.subscribe().await {
        Ok(feed) => feed,
        Err(error) => {
            let _closed = send.send(Err(error));
            return;
        }
    };
    let mut snapshot = Ok(feed.snapshot().clone());
    loop {
        let stopping = snapshot.is_err();
        if send.send(snapshot).is_err() || stopping {
            return;
        }
        snapshot = feed.next().await;
    }
}

/// Logs a refusal or timeout without preventing the caller from quitting.
async fn defer<C: UpdateEndpoint>(client: C, version: String) {
    match tokio::time::timeout(DEFER_LIMIT, client.defer(version)).await {
        Ok(Ok(UpdateRestart::Accepted)) => {}
        Ok(answer) => tracing::debug!(?answer, "update deferral did not complete"),
        Err(_) => tracing::debug!("timed out deferring the application update"),
    }
}

/// Reports a closed application runtime as an unavailable request.
fn worker_unavailable<T>() -> Result<T, RequestFailure> {
    Err(RequestFailure::Failed(String::new()))
}
