//! The control layer's one subscription (phase 12, Builder B): the
//! confirmations agents' calls wait on, followed through the daemon for as
//! long as the app runs, and the focus requests agents broadcast, handed on
//! as [`Focus`] events for the window to act on. The user's answers go back
//! through the client. It decides nothing: which confirmation shows where
//! is `model::control`'s, what a focus request brings forward
//! `ui::control`'s.

use ensemblr_client::{Client, ClientError, ControlEvent, FocusTarget, PendingConfirmation};
use ensemblr_core::WorkspaceId;
use ensemblr_core::control::ConfirmationId;
use gpui::{App, AppContext as _, Context, Entity, EventEmitter, Global, Subscription, Task};
use tokio::sync::mpsc::UnboundedSender;

use crate::state::app::AppState;

/// An agent asked the app to bring something forward.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Focus {
    /// Its Workspace.
    pub(crate) workspace: WorkspaceId,
    /// What.
    pub(crate) target: FocusTarget,
}

/// The confirmations waiting and the user's answers on their way.
pub(crate) struct Confirmations {
    pending: Vec<PendingConfirmation>,
    /// The confirmation an answer is on its way for: one at a time, until
    /// the daemon says it no longer waits.
    answering: Option<ConfirmationId>,
    /// The last answer didn't reach the daemon.
    failed: bool,
    app: Option<Entity<AppState>>,
    follow: Option<Task<()>>,
    sending: Option<Task<()>>,
    /// Every answer given, for the tests.
    #[cfg(test)]
    sent: Vec<(ConfirmationId, bool)>,
    watch: Option<Subscription>,
}

impl EventEmitter<Focus> for Confirmations {}

/// The app's one [`Confirmations`].
struct Shared(Entity<Confirmations>);

impl Global for Shared {}

impl Confirmations {
    fn empty() -> Self {
        Self {
            pending: Vec::new(),
            answering: None,
            failed: false,
            app: None,
            follow: None,
            sending: None,
            #[cfg(test)]
            sent: Vec::new(),
            watch: None,
        }
    }

    /// The app's confirmations, following nothing until [`Self::start`]:
    /// the views read them through this, with or without a daemon.
    pub(crate) fn of(cx: &mut App) -> Entity<Self> {
        if let Some(Shared(confirmations)) = cx.try_global::<Shared>() {
            return confirmations.clone();
        }
        let confirmations = cx.new(|_| Self::empty());
        cx.set_global(Shared(confirmations.clone()));
        confirmations
    }

    /// The app's confirmations, if anything made them.
    pub(crate) fn get(cx: &App) -> Option<Entity<Self>> {
        cx.try_global::<Shared>()
            .map(|Shared(confirmations)| confirmations.clone())
    }

    /// Follows the control subscription once `app` has a client; the
    /// client's feed reconnects by itself after that.
    pub(crate) fn start(app: &Entity<AppState>, cx: &mut App) -> Entity<Self> {
        let confirmations = Self::of(cx);
        confirmations.update(cx, |this, cx| {
            this.app = Some(app.clone());
            this.watch = Some(cx.observe(app, |this: &mut Self, app, cx| this.follow(&app, cx)));
            this.follow(app, cx);
        });
        confirmations
    }

    /// The app's confirmations holding `pending` and following nothing: the
    /// snapshots' way to show them with no daemon.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) fn showing(pending: Vec<PendingConfirmation>, cx: &mut App) -> Entity<Self> {
        let confirmations = Self::of(cx);
        confirmations.update(cx, |this, cx| {
            this.pending = pending;
            cx.notify();
        });
        confirmations
    }

    /// Every confirmation waiting, oldest first.
    pub(crate) fn pending(&self) -> &[PendingConfirmation] {
        &self.pending
    }

    /// Whether an answer is on its way.
    pub(crate) const fn answering(&self) -> bool {
        self.answering.is_some()
    }

    /// Whether the last answer didn't reach the daemon.
    pub(crate) const fn failed(&self) -> bool {
        self.failed
    }

    /// Every answer given, for the tests.
    #[cfg(test)]
    pub(crate) fn sent(&self) -> &[(ConfirmationId, bool)] {
        &self.sent
    }

    fn follow(&mut self, app: &Entity<AppState>, cx: &mut Context<'_, Self>) {
        if self.follow.is_some() {
            return;
        }
        let app = app.read(cx);
        let (Some(client), Some(io)) = (app.client(), app.io()) else {
            return;
        };
        let client = client.clone();
        let mut feed = io.forward(move |sender| follow_control(client, sender));
        self.follow = Some(cx.spawn(async move |this, cx| {
            while let Some(event) = feed.recv().await {
                if this.update(cx, |this, cx| this.receive(event, cx)).is_err() {
                    return;
                }
            }
        }));
    }

    /// Takes one event of the feed: the one entry point every change goes
    /// through, so the views, the tests and the snapshots see the same.
    pub(crate) fn receive(&mut self, event: ControlEvent, cx: &mut Context<'_, Self>) {
        match event {
            ControlEvent::Confirmations(pending) | ControlEvent::Resubscribed(pending) => {
                if self
                    .answering
                    .is_some_and(|id| !pending.iter().any(|held| held.id == id))
                {
                    self.answering = None;
                    self.failed = false;
                }
                if pending != self.pending {
                    self.pending = pending;
                    cx.notify();
                }
            }
            // The daemon has gone, and the calls that waited with it.
            ControlEvent::Disconnected => {
                if !self.pending.is_empty() || self.answering.is_some() {
                    self.pending.clear();
                    self.answering = None;
                    self.failed = false;
                    cx.notify();
                }
            }
            ControlEvent::Focus { workspace, target } => cx.emit(Focus { workspace, target }),
        }
    }

    /// Answers `confirmation`, unless an answer is already on its way.
    pub(crate) fn answer(
        &mut self,
        confirmation: ConfirmationId,
        approve: bool,
        cx: &mut Context<'_, Self>,
    ) {
        if self.answering.is_some() {
            return;
        }
        self.answering = Some(confirmation);
        self.failed = false;
        #[cfg(test)]
        self.sent.push((confirmation, approve));
        let ready = self.app.as_ref().map(|app| {
            let app = app.read(cx);
            (app.client().cloned(), app.io().cloned())
        });
        if let Some((Some(client), Some(io))) = ready {
            let running =
                io.run(async move { client.answer_confirmation(confirmation, approve).await });
            self.sending = Some(cx.spawn(async move |this, cx| {
                let outcome = running.await;
                let _gone = this.update(cx, |this, cx| {
                    this.answered(outcome.as_ref(), cx);
                });
            }));
        }
        cx.notify();
    }

    /// The answer's outcome: on a failure the confirmation still waits, and
    /// the card offers it again.
    fn answered(&mut self, outcome: Option<&Result<(), ClientError>>, cx: &mut Context<'_, Self>) {
        self.sending = None;
        if !matches!(outcome, Some(Ok(()))) {
            if let Some(Err(error)) = outcome {
                tracing::warn!(%error, "the daemon refused the confirmation's answer");
            }
            self.answering = None;
            self.failed = true;
        }
        cx.notify();
    }
}

/// Follows the control subscription until nobody listens; dropping the
/// feed then ends it at the daemon too.
async fn follow_control(client: Client, sender: UnboundedSender<ControlEvent>) {
    tokio::select! {
        () = sender.closed() => {}
        () = pump(&client, &sender) => {}
    }
}

/// Hands on every event: the confirmations waiting at the start, then each
/// change and focus request.
async fn pump(client: &Client, sender: &UnboundedSender<ControlEvent>) {
    let mut feed = match client.subscribe_control().await {
        Ok(feed) => feed,
        Err(error) => {
            tracing::warn!(%error, "the control layer can't be followed");
            return;
        }
    };
    if sender
        .send(ControlEvent::Confirmations(feed.pending().to_vec()))
        .is_err()
    {
        return;
    }
    loop {
        let event = match feed.next().await {
            Ok(event) => event,
            Err(error) => {
                tracing::warn!(%error, "the control layer stopped");
                return;
            }
        };
        if sender.send(event).is_err() {
            return;
        }
    }
}
