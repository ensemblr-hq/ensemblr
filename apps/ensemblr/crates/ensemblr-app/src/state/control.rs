//! The control layer's subscriptions (phase 12, Builder B): the
//! confirmations agents' calls wait on, followed through this computer's
//! daemon for as long as the app runs and through every other Ready
//! Environment's while it is Ready (phase 19), and the focus requests agents
//! broadcast, handed on as [`Focus`] events for the window to act on. Each
//! answer goes back through the daemon that asked. It decides nothing: which confirmation shows where
//! is `model::control`'s, what a focus request brings forward
//! `ui::control`'s.

use std::collections::BTreeMap;

use ensemblr_client::{Client, ClientError, ControlEvent, FocusTarget, PendingConfirmation};
use ensemblr_core::control::ConfirmationId;
use ensemblr_core::{EnvironmentId, WorkspaceId};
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

/// Where a feed comes from: `None` is this computer's daemon, which is
/// followed for as long as the app runs; another Environment is followed
/// while it is Ready.
type Source = Option<EnvironmentId>;

/// The confirmations waiting and the user's answers on their way.
pub(crate) struct Confirmations {
    /// Every source's confirmations, joined, for the views.
    pending: Vec<PendingConfirmation>,
    /// Each source's own, as its feed last said.
    by_source: BTreeMap<Source, Vec<PendingConfirmation>>,
    /// The confirmation an answer is on its way for: one at a time, until
    /// the daemon says it no longer waits.
    answering: Option<ConfirmationId>,
    /// The last answer didn't reach the daemon.
    failed: bool,
    app: Option<Entity<AppState>>,
    /// The feed followed for each source.
    follows: BTreeMap<Source, Task<()>>,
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
            by_source: BTreeMap::new(),
            answering: None,
            failed: false,
            app: None,
            follows: BTreeMap::new(),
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

    /// Follows this computer's daemon once it has a client, and every other
    /// Ready Environment's; an Environment that stopped being Ready takes its
    /// feed and its confirmations with it, and a new feed starts on its next
    /// client.
    fn follow(&mut self, app: &Entity<AppState>, cx: &mut Context<'_, Self>) {
        let (sources, io) = {
            let app = app.read(cx);
            let own = app.environments.own_key();
            let others = app
                .ready_clients()
                .into_iter()
                .filter(|(env, _)| *env != own)
                .map(|(env, client)| (Some(env), client));
            let sources: Vec<(Source, Client)> = app
                .client()
                .map(|client| (None, client.clone()))
                .into_iter()
                .chain(others)
                .collect();
            (sources, app.io().cloned())
        };
        let gone: Vec<Source> = self
            .follows
            .keys()
            .filter(|source| source.is_some() && !sources.iter().any(|(s, _)| s == *source))
            .copied()
            .collect();
        for source in gone {
            self.follows.remove(&source);
            self.receive_from(source, ControlEvent::Disconnected, cx);
        }
        let Some(io) = io else {
            return;
        };
        for (source, client) in sources {
            if self.follows.contains_key(&source) {
                continue;
            }
            let mut feed = io.forward(move |sender| follow_control(client, sender));
            let task = cx.spawn(async move |this, cx| {
                while let Some(event) = feed.recv().await {
                    let taken = this.update(cx, |this, cx| this.receive_from(source, event, cx));
                    if taken.is_err() {
                        return;
                    }
                }
                // The feed ended: what it held no longer waits here.
                let _gone = this.update(cx, |this, cx| {
                    this.receive_from(source, ControlEvent::Disconnected, cx);
                });
            });
            self.follows.insert(source, task);
        }
    }

    /// Takes one event of this computer's feed, as the tests hand them in.
    #[cfg(test)]
    pub(crate) fn receive(&mut self, event: ControlEvent, cx: &mut Context<'_, Self>) {
        self.receive_from(None, event, cx);
    }

    /// Takes one event of `source`'s feed: the one entry point every change
    /// goes through, so the views, the tests and the snapshots see the same.
    fn receive_from(&mut self, source: Source, event: ControlEvent, cx: &mut Context<'_, Self>) {
        let held = match event {
            ControlEvent::Confirmations(pending) | ControlEvent::Resubscribed(pending) => pending,
            // The daemon has gone, and the calls that waited with it.
            ControlEvent::Disconnected => Vec::new(),
            ControlEvent::Focus { workspace, target } => {
                cx.emit(Focus { workspace, target });
                return;
            }
        };
        if held.is_empty() {
            self.by_source.remove(&source);
        } else {
            self.by_source.insert(source, held);
        }
        let pending: Vec<PendingConfirmation> =
            self.by_source.values().flatten().cloned().collect();
        if self
            .answering
            .is_some_and(|id| !pending.iter().any(|held| held.id == id))
        {
            self.answering = None;
            self.failed = false;
            cx.notify();
        }
        if pending != self.pending {
            self.pending = pending;
            cx.notify();
        }
    }

    /// The client of the daemon that holds `confirmation`.
    fn client_holding(&self, confirmation: ConfirmationId, cx: &App) -> Option<Client> {
        let app = self.app.as_ref()?.read(cx);
        let source = self
            .by_source
            .iter()
            .find(|(_, held)| held.iter().any(|held| held.id == confirmation))
            .and_then(|(source, _)| *source);
        match source {
            None => app.client().cloned(),
            Some(env) => app.client_for(env).cloned(),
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
        let io = self.app.as_ref().and_then(|app| app.read(cx).io().cloned());
        if let (Some(client), Some(io)) = (self.client_holding(confirmation, cx), io) {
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

#[cfg(test)]
mod tests {
    use ensemblr_client::{ConfirmationKind, ControlEvent, PendingConfirmation};
    use ensemblr_core::control::ConfirmationId;
    use ensemblr_core::{EnvironmentId, WorkspaceId};
    use gpui::{AppContext as _, TestAppContext};

    use super::Confirmations;

    fn pending(n: u128) -> PendingConfirmation {
        PendingConfirmation {
            id: ConfirmationId::from_uuid(uuid::Uuid::from_u128(n)),
            workspace: WorkspaceId::from_uuid(uuid::Uuid::from_u128(n)),
            session: None,
            kind: ConfirmationKind::ControlWrite {
                op: "setWorkspaceStatus".to_owned(),
            },
        }
    }

    #[gpui::test]
    fn another_environments_confirmations_wait_beside_this_computers(cx: &mut TestAppContext) {
        let studio = Some(EnvironmentId::from_uuid(uuid::Uuid::from_u128(2)));
        let confirmations = cx.new(|_| Confirmations::empty());
        let held = |cx: &mut TestAppContext| {
            confirmations.read_with(cx, |held, _| {
                held.pending()
                    .iter()
                    .map(|held| held.id)
                    .collect::<Vec<_>>()
            })
        };

        confirmations.update(cx, |held, cx| {
            held.receive_from(studio, ControlEvent::Confirmations(vec![pending(7)]), cx);
            held.receive(ControlEvent::Confirmations(vec![pending(1)]), cx);
        });
        assert_eq!(held(cx), [pending(1).id, pending(7).id]);

        confirmations.update(cx, |held, cx| {
            held.receive_from(studio, ControlEvent::Disconnected, cx);
        });
        assert_eq!(held(cx), [pending(1).id], "studio's left with its daemon");
    }
}
