//! The compute queue's job card: which card is open, what the daemon said of
//! its job, and the timers that open and close it as the pointer moves.
//!
//! The queue panel calls [`JobCard::follow`] with its app. One subscription
//! starts and stops detail polling on [`CardEvent`] and routes every request
//! through the client for the open card's Workspace.
//!
//! Until the first answer the card holds room for what it expects
//! ([`Fetch::Pending`]); once [`PENDING_FOR`] passes with none it gives that
//! room up ([`Fetch::Missing`]), so a daemon without the op shows the card
//! with what the row knows.

use ensemblr_core::queue::JobId;
use gpui::{App, Context, Entity, EventEmitter, Subscription, Task, WeakEntity};

use crate::model::agent::job_card::{Detail, Fetch, Hover, PENDING_FOR, POLL, Step, Target};
use crate::state::app::AppState;

/// What the card tells whoever polls the daemon for its detail.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CardEvent {
    /// The card of this job opened: ask for its detail every
    /// [`POLL`](crate::model::agent::job_card::POLL).
    Opened(Target),
    /// The card of this job closed: stop asking.
    Closed(Target),
}

/// What a timer does when it runs out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Fire {
    /// Opens the card of this job.
    Open(Target),
    /// Closes the open card.
    Close,
    /// Gives up waiting for the detail of the open card.
    GiveUp(Target),
}

/// The job card of the compute queue: at most one is open, and the app has
/// one of these however many panels draw it.
pub(crate) struct JobCard {
    hover: Hover,
    fetch: Fetch,
    timer: Option<Task<()>>,
    waiting: Option<Task<()>>,
    polling: Option<Task<()>>,
    watch: Option<Task<()>>,
    drawn: bool,
    subscription: Option<Subscription>,
}

impl EventEmitter<CardEvent> for JobCard {}

impl JobCard {
    /// The app's job card, made the first time it is asked for.
    pub(crate) fn of(cx: &mut App) -> Entity<Self> {
        crate::state::shared::of(cx, Self::default)
    }

    /// Returns the shared card in `cx` and attaches its one detail subscription to `app`.
    pub(crate) fn follow(app: &Entity<AppState>, cx: &mut App) -> Entity<Self> {
        let card = Self::of(cx);
        if card.read(cx).subscription.is_none() && app.read(cx).io().is_some() {
            let app = app.downgrade();
            let subscription = cx.subscribe(&card, move |card, event: &CardEvent, cx| {
                card.update(cx, |card, cx| {
                    card.polling = match *event {
                        CardEvent::Opened(target) => Some(Self::poll(app.clone(), target, cx)),
                        CardEvent::Closed(_) => None,
                    };
                });
            });
            card.update(cx, |card, _| card.subscription = Some(subscription));
        }
        card
    }

    /// Clears any hover and closes the shared card in `cx` when its window closes.
    pub(crate) fn clear(cx: &mut App) {
        if let Some(card) = crate::state::shared::get::<Self>(cx) {
            card.update(cx, |card, cx| card.retain(|_| false, cx));
        }
    }

    /// Fetches detail for `target` via its Workspace's client in `app` and
    /// updates the card in `cx`. Each cycle waits for its answer and the poll
    /// interval. Dropping the task also drops any pending read.
    fn poll(app: WeakEntity<AppState>, target: Target, cx: &mut Context<'_, Self>) -> Task<()> {
        cx.spawn(async move |this, cx| {
            loop {
                let next_poll = cx.background_executor().timer(POLL);
                let connection = cx.update(|cx| {
                    let app = app.upgrade()?;
                    let app = app.read(cx);
                    Some((
                        app.io()?.clone(),
                        app.client_of_workspace(target.workspace)?.clone(),
                    ))
                });
                let answer = if let Some((io, client)) = connection {
                    let mut reply = io.forward(move |sender| async move {
                        let _closed = sender.send(client.job_detail(target.job).await);
                    });
                    reply
                        .recv()
                        .await
                        .and_then(Result::ok)
                        .filter(|detail| detail.job == target.job)
                } else {
                    None
                };
                let applied = this.update(cx, |card, cx| {
                    if card.open() != Some(target) {
                        return false;
                    }
                    if let Some(detail) = answer {
                        card.set_detail(target.job, detail.into(), cx);
                    } else {
                        card.detail_failed(target.job, cx);
                    }
                    true
                });
                if !matches!(applied, Ok(true)) {
                    break;
                }
                next_poll.await;
            }
        })
    }

    /// The card that is open.
    pub(crate) const fn open(&self) -> Option<Target> {
        self.hover.open()
    }

    /// What the daemon said of the open card's job, or that it is on its way.
    pub(crate) const fn fetch(&self) -> &Fetch {
        &self.fetch
    }

    /// The seam's setter: the daemon's answer for `job`, as the card keeps
    /// it from now on, replacing the one before. Dropped when `job`'s card
    /// isn't the open one, so a late answer never lands on another job.
    pub(crate) fn set_detail(&mut self, job: JobId, detail: Detail, cx: &mut Context<'_, Self>) {
        if self.open().is_none_or(|target| target.job != job) {
            return;
        }
        self.waiting = None;
        let next = Fetch::Ready(detail);
        if self.fetch != next {
            self.fetch = next;
            cx.notify();
        }
    }

    /// The seam's other end: the daemon refused or didn't answer for `job`.
    /// A card still waiting stops holding room; one that has an answer keeps
    /// it.
    pub(crate) fn detail_failed(&mut self, job: JobId, cx: &mut Context<'_, Self>) {
        let waiting = self.fetch == Fetch::Pending;
        if waiting && self.open().is_some_and(|target| target.job == job) {
            self.waiting = None;
            self.fetch = Fetch::Missing;
            cx.notify();
        }
    }

    /// The card's draw says it is on screen: the open card, with its
    /// pending hover, stays another [`POLL`]. Writes no notification, so
    /// drawing never asks for another frame.
    pub(crate) fn mark_drawn(&mut self) {
        self.drawn = true;
    }

    /// The card's draw says whether it sits bridged over the panel's header,
    /// so its corridor of rows keeps it open. Writes no notification.
    pub(crate) fn set_bridged(&mut self, bridged: bool) {
        self.hover.set_bridged(bridged);
    }

    /// Whether the open card is bridged to its row.
    pub(crate) const fn bridged(&self) -> bool {
        self.hover.bridged()
    }

    /// The pointer entered or left the row of `target`.
    pub(crate) fn row_hover(&mut self, target: Target, on: bool, cx: &mut Context<'_, Self>) {
        self.hover.row(target, on);
        self.settle(cx);
    }

    /// The pointer entered or left an action of `job`'s row.
    pub(crate) fn action_hover(&mut self, job: JobId, on: bool, cx: &mut Context<'_, Self>) {
        self.hover.action(job, on);
        self.settle(cx);
    }

    /// The pointer entered or left the card, or the bridge to it.
    pub(crate) fn card_hover(&mut self, on: bool, cx: &mut Context<'_, Self>) {
        self.hover.card(on);
        self.settle(cx);
    }

    /// Closes the card and forgets the pointer on every job `keep` refuses:
    /// one that left the queue or scrolled out of the panel.
    pub(crate) fn retain(&mut self, keep: impl Fn(JobId) -> bool, cx: &mut Context<'_, Self>) {
        let (was, before) = (self.hover.open(), self.hover);
        if self.hover.retain(keep) {
            self.closed(was, cx);
        }
        if self.hover != before {
            self.settle(cx);
        }
    }

    /// Does what the pointer's whereabouts call for: opens, or arms the
    /// timer that will, or closes. Any timer armed before is dropped.
    fn settle(&mut self, cx: &mut Context<'_, Self>) {
        self.timer = match self.hover.step() {
            Step::Keep => None,
            Step::OpenNow(target) => {
                self.show(target, cx);
                None
            }
            Step::OpenAfter(target, after) => Some(Self::later(after, Fire::Open(target), cx)),
            Step::CloseAfter(after) => Some(Self::later(after, Fire::Close, cx)),
        };
    }

    /// A timer that does `fire` after `after`.
    fn later(after: std::time::Duration, fire: Fire, cx: &mut Context<'_, Self>) -> Task<()> {
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(after).await;
            let _gone = this.update(cx, |card, cx| card.fire(fire, cx));
        })
    }

    /// A timer ran out.
    fn fire(&mut self, fire: Fire, cx: &mut Context<'_, Self>) {
        match fire {
            Fire::Open(target) => {
                self.timer = None;
                self.show(target, cx);
            }
            Fire::Close => {
                self.timer = None;
                self.hide(cx);
            }
            Fire::GiveUp(target) => self.detail_failed(target.job, cx),
        }
    }

    /// Watches the open card: each [`POLL`] it checks that the card was
    /// drawn since the last check, and when it wasn't (the sidebar hid, an
    /// overlay covers the window, the row scrolled out of the list) closes
    /// it and forgets the pointer, which can no longer tell that it left.
    fn watch(cx: &mut Context<'_, Self>) -> Task<()> {
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(POLL).await;
                let kept = this.update(cx, |card, cx| {
                    if card.hover.open().is_none() {
                        return false;
                    }
                    if std::mem::take(&mut card.drawn) {
                        return true;
                    }
                    card.dismiss(cx);
                    false
                });
                if !matches!(kept, Ok(true)) {
                    break;
                }
            }
        })
    }

    /// Closes the open card and forgets every hover, timers included.
    fn dismiss(&mut self, cx: &mut Context<'_, Self>) {
        let was = self.hover.open();
        self.hover.reset();
        self.timer = None;
        self.closed(was, cx);
    }

    /// Opens the card of `target`, closing the one that is open.
    fn show(&mut self, target: Target, cx: &mut Context<'_, Self>) {
        let was = self.hover.open();
        if was == Some(target) {
            return;
        }
        self.closed(was, cx);
        self.hover.set_open(Some(target));
        self.drawn = true;
        self.watch = Some(Self::watch(cx));
        self.fetch = Fetch::Pending;
        self.waiting = Some(Self::later(PENDING_FOR, Fire::GiveUp(target), cx));
        cx.emit(CardEvent::Opened(target));
        cx.notify();
    }

    /// Closes the open card.
    fn hide(&mut self, cx: &mut Context<'_, Self>) {
        let was = self.hover.open();
        self.hover.set_open(None);
        self.closed(was, cx);
    }

    /// Resets what belonged to the card of `was` and says that it closed.
    fn closed(&mut self, was: Option<Target>, cx: &mut Context<'_, Self>) {
        let Some(was) = was else {
            return;
        };
        self.fetch = Fetch::Pending;
        self.waiting = None;
        self.watch = None;
        cx.emit(CardEvent::Closed(was));
        cx.notify();
    }
}

impl Default for JobCard {
    /// A card with nothing open.
    fn default() -> Self {
        Self {
            hover: Hover::default(),
            fetch: Fetch::Pending,
            timer: None,
            waiting: None,
            polling: None,
            watch: None,
            drawn: false,
            subscription: None,
        }
    }
}

#[cfg(test)]
mod tests;
