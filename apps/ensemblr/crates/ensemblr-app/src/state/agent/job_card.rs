//! The compute queue's job card: which card is open, what the daemon said of
//! its job, and the timers that open and close it as the pointer moves.
//!
//! # The seam for the polling
//!
//! The card shows what the daemon's `job_detail` answers (typical duration,
//! last run, working directory, CPU and memory). This module never calls the
//! daemon: it tells whoever does when to start and stop, and takes the
//! answers.
//!
//! 1. Subscribe to the app's one [`JobCard`] (`JobCard::of(cx)`) for its
//!    [`CardEvent`]s.
//! 2. On [`CardEvent::Opened`], start asking `job_detail(target.job)` every
//!    [`POLL`](crate::model::agent::job_card::POLL), through the client of `target.workspace`
//!    (`state::agent::modes::cancel_job` reaches it with `At::Workspace`).
//!    Fold each answer into a [`Detail`] and hand it to
//!    [`JobCard::set_detail`]; hand a refusal to [`JobCard::detail_failed`].
//! 3. On [`CardEvent::Closed`], stop. An answer that comes after is dropped.
//!
//! Until the first answer the card holds room for what it expects
//! ([`Fetch::Pending`]); once [`PENDING_FOR`] passes with none it gives that
//! room up ([`Fetch::Missing`]), so a daemon without the op shows the card
//! with what the row knows.

use ensemblr_core::queue::JobId;
use gpui::{App, AppContext as _, Context, Entity, EventEmitter, Global, Task};

use crate::model::agent::job_card::{Detail, Fetch, Hover, PENDING_FOR, Step, Target};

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
}

impl EventEmitter<CardEvent> for JobCard {}

/// The app's one [`JobCard`].
struct Shared(Entity<JobCard>);

impl Global for Shared {}

impl JobCard {
    /// The app's job card, made the first time it is asked for.
    pub(crate) fn of(cx: &mut App) -> Entity<Self> {
        if let Some(Shared(card)) = cx.try_global::<Shared>() {
            return card.clone();
        }
        let card = cx.new(|_| Self::default());
        cx.set_global(Shared(card.clone()));
        card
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
    #[cfg_attr(
        not(any(test, feature = "ui-snapshots")),
        expect(
            dead_code,
            reason = "the polling that fills the card's detail is wired once the daemon's `job_detail` op has merged"
        )
    )]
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

    /// Opens the card of `target`, closing the one that is open.
    fn show(&mut self, target: Target, cx: &mut Context<'_, Self>) {
        let was = self.hover.open();
        if was == Some(target) {
            return;
        }
        self.closed(was, cx);
        self.hover.set_open(Some(target));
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
        }
    }
}

#[cfg(test)]
mod tests;
