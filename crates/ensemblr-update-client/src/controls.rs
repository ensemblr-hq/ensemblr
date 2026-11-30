//! GPUI ownership of the shared update controls and their in-flight actions.

use std::future::Future;
use std::time::Duration;

use ensemblr_base::update::{UpdateRestart, UpdateSnapshot};
use ensemblr_runtime::Io;
use gpui::{AnyWindowHandle, App, Context, Entity, Task, WeakEntity};
use tokio::sync::mpsc::UnboundedSender;

use super::model::{Approval, Model, NoticeKey};

const DEFER_LIMIT: Duration = Duration::from_millis(500);

/// The current snapshot and changes from a local update subscription.
pub trait UpdateSubscription: Send {
    /// Returns the initial snapshot received from the daemon.
    fn snapshot(&self) -> &UpdateSnapshot;
    /// Waits for the next snapshot or a terminal failure.
    fn next(&mut self) -> impl Future<Output = Result<UpdateSnapshot, String>> + Send;
}

/// Provides the local daemon's snapshots and operations to the update controls.
pub trait UpdateEndpoint: Clone + Send + 'static {
    /// Reads the initial snapshot and opens a subscription for changes.
    fn subscribe(&self) -> impl Future<Output = Result<impl UpdateSubscription, String>> + Send;
    /// Saves the chosen preference on this Machine.
    fn set_automatic(&self, enabled: bool) -> impl Future<Output = Result<(), String>> + Send;
    /// Requests an install of the shown version. Only the confirmed dialog sets `force`.
    fn restart(
        &self,
        version: String,
        force: bool,
    ) -> impl Future<Output = Result<UpdateRestart, String>> + Send;
    /// Requests that the daemon install `version` on its next start.
    fn defer(&self, version: String) -> impl Future<Output = Result<UpdateRestart, String>> + Send;
}

/// What this app's daemon includes in its interruption count.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunningWork {
    Turns,
    TurnsAndWaitingMessages,
}

enum AfterRefresh {
    Preference {
        id: u64,
        answer: Result<(), String>,
    },
    Restart {
        id: u64,
        version: String,
        answer: Result<UpdateRestart, String>,
        window: AnyWindowHandle,
    },
}

/// One update controller per app process, shared by all windows and entry points.
type Present<C> =
    fn(&WeakEntity<Updates<C>>, AnyWindowHandle, String, Approval, RunningWork, &mut App);

#[derive(Debug)]
pub struct Updates<C> {
    link: Option<(C, Io)>,
    watch: Option<Task<()>>,
    pub(super) model: Model,
    work: RunningWork,
    confirmation_window: Option<gpui::Subscription>,
    exit: fn(&mut App),
    present: Present<C>,
}

impl<C: UpdateEndpoint> Updates<C> {
    /// Creates an offline controller with the app's exit and question presenter.
    #[must_use]
    pub fn new(work: RunningWork, exit: fn(&mut App), present: Present<C>) -> Self {
        Self {
            link: None,
            watch: None,
            model: Model::default(),
            work,
            confirmation_window: None,
            exit,
            present,
        }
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
        self.disconnect(cx);
        self.link = Some((client, io));
        self.model.disconnected = false;
        self.follow(None, cx);
    }

    /// Drops the previous daemon's watcher, state and pending approvals.
    pub fn disconnect(&mut self, cx: &mut Context<'_, Self>) {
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
    fn follow(&mut self, mut after: Option<AfterRefresh>, cx: &mut Context<'_, Self>) {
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
        }));
        cx.notify();
    }

    /// Publishes the latest daemon answer, then resolves a request waiting for it.
    fn observed(
        &mut self,
        result: Result<UpdateSnapshot, String>,
        after: Option<AfterRefresh>,
        cx: &mut Context<'_, Self>,
    ) {
        match result {
            Ok(snapshot) => {
                self.model.replace(snapshot);
            }
            Err(error) => {
                tracing::debug!(%error, "couldn't watch application updates");
                self.model.disconnect();
            }
        }
        match after {
            Some(AfterRefresh::Preference { id, answer }) => self.model.set_answer(id, answer),
            Some(AfterRefresh::Restart {
                id,
                version,
                answer,
                window,
            }) => {
                if let Some(approval) = self.model.restart_answer(id, &version, answer) {
                    self.show_confirmation(window, version, approval, cx);
                }
            }
            None => {}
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
                if this.model.owns(id) {
                    this.follow(Some(AfterRefresh::Preference { id, answer }), cx);
                }
            });
        })
        .detach();
        cx.notify();
    }

    /// Requests `version` from a visible update surface without forcing it.
    pub fn restart(
        &mut self,
        version: String,
        window: AnyWindowHandle,
        cx: &mut Context<'_, Self>,
    ) {
        self.request_restart(version, window, None, cx);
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
        self.confirmation_window = None;
        let requested = version.clone();
        let answer = io.run(async move { client.restart(requested, approval.is_some()).await });
        cx.spawn(async move |this, cx| {
            let answer = answer.await.unwrap_or_else(worker_unavailable);
            let _gone = this.update(cx, |this, cx| {
                if answer == Ok(UpdateRestart::Accepted) {
                    if this.model.begin_quit() {
                        cx.defer(this.exit);
                    }
                } else if this.model.owns(id) {
                    this.follow(
                        Some(AfterRefresh::Restart {
                            id,
                            version,
                            answer,
                            window,
                        }),
                        cx,
                    );
                }
            });
        })
        .detach();
        cx.notify();
    }

    /// Drops the specified confirmation when its dialog is cancelled or its window is gone.
    pub fn cancel(this: &WeakEntity<Self>, approval: Approval, cx: &mut App) {
        let _gone = this.update(cx, |this, cx| {
            this.model.cancel(approval.id);
            cx.notify();
        });
    }

    /// For an explicit Quit, defers the ready update for at most half a second, then calls `exit`.
    pub fn quit(controls: Option<&Entity<Self>>, exit: fn(&mut App), cx: &mut App) {
        let Some(controls) = controls else {
            exit(cx);
            return;
        };
        let (start, ready) = controls.update(cx, |this, cx| {
            let start = this.model.begin_quit();
            let ready = this.link.clone().zip(this.model.ready().map(str::to_owned));
            cx.notify();
            (start, ready)
        });
        if !start {
            return;
        }
        let Some(((client, io), version)) = ready else {
            exit(cx);
            return;
        };
        let deferred = io.run(defer(client, version));
        cx.spawn(async move |cx| {
            deferred.await;
            cx.update(exit);
        })
        .detach();
    }
}

/// Sends the initial snapshot and subsequent changes until the receiver closes or a read fails.
async fn forward_snapshots<C: UpdateEndpoint>(
    client: C,
    send: UnboundedSender<Result<UpdateSnapshot, String>>,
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
fn worker_unavailable<T>() -> Result<T, String> {
    Err(String::new())
}
