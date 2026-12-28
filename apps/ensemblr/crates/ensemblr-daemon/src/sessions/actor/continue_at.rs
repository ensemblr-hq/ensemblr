//! Continue at reset. The actor serializes an automatic delivery with
//! typed, queued and control-layer messages. Its ticket survives a Harness
//! restart during send preflight and exists only in this daemon's memory.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use ensemblr_core::SessionId;
use ensemblr_core::failure::{CONTINUE_MESSAGE, ContinueBy};
use ensemblr_core::message::Message;
use ensemblr_core::timeline::{EntryKind, TurnFailure};
use ensemblr_protocol::{ContinueAt, Failure, Response, SessionState};
use uuid::Uuid;

use super::{Actor, Command, Publisher};
use crate::hub::sessions::SessionFeed;
use crate::sessions::{command, open, open_feed, recorded, timeline};
use crate::shared::Shared;
use crate::state::lock;

/// The provider's clock can be behind this Machine's and reset times are rounded.
pub(crate) const CONTINUE_MARGIN: Duration = Duration::from_secs(30);

/// Longest interval before rechecking wall time, which can advance during Machine sleep.
const RESET_CLOCK_INTERVAL: Duration = Duration::from_mins(1);

/// The reset eligible for a Session's next prompt and the ticket, if armed.
#[derive(Debug, Default)]
pub(crate) struct Reset {
    waiting: Option<i64>,
    armed: Option<Armed>,
    timer: Option<tokio::sync::oneshot::Sender<()>>,
}

/// A timer's delivery ticket, unique even when two arms have the same deadline.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Armed {
    id: Uuid,
    pub(super) view: ContinueAt,
}

/// The daemon's in-memory reset state. An absent entry may have a
/// historical failure to look up, but never an automatic timer.
pub(crate) type Resets = Mutex<HashMap<SessionId, Reset>>;

/// Who may arm or disarm a Session's waiting reset.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Action {
    User(bool),
    Afk,
}

/// Changes the reset switch on `session` and returns its current summary.
pub(crate) async fn set(
    shared: &Arc<Shared>,
    session: SessionId,
    on: bool,
) -> Result<Response, Failure> {
    update(shared, session, Action::User(on)).await
}

/// Reconciles the timer when the daemon records an AFK transition.
pub(in crate::sessions) async fn afk_changed(shared: &Arc<Shared>, session: SessionId) {
    if let Err(error) = update(shared, session, Action::Afk).await {
        tracing::debug!(%session, %error, "couldn't update Continue at reset for AFK");
    }
}

/// Runs `action` on the actor if present, else applies it while holding
/// the lock that keeps a new actor from starting concurrently.
async fn update(
    shared: &Arc<Shared>,
    session: SessionId,
    action: Action,
) -> Result<Response, Failure> {
    let _one = shared.sessions.reopening(session).await;
    let feed = open_feed(shared, session)?;
    let unknown = !lock(&shared.sessions.resets).contains_key(&session);
    if unknown && !matches!(action, Action::User(false)) {
        let waiting = last_reset(shared, session).await?;
        lock(&shared.sessions.resets)
            .entry(session)
            .or_insert(Reset {
                waiting,
                ..Reset::default()
            });
    }
    if let Some(commands) = shared.sessions.commands(session) {
        match command(session, &commands, |done| Command::ContinueAt {
            action,
            done,
        })
        .await
        {
            Err(Failure::SessionNotRunning { .. }) => {}
            result => return result,
        }
    }
    if unknown && matches!(action, Action::User(false)) {
        return Ok(Response::Session {
            summary: feed.summary(),
        });
    }
    change(shared, session, &feed, action)
}

/// Finds the last main-thread failure still eligible in a dormant Session's
/// timeline, paging past notices that may have been recorded after it.
async fn last_reset(shared: &Arc<Shared>, session: SessionId) -> Result<Option<i64>, Failure> {
    let mut at = timeline::Page::Latest;
    let mut turn = None;
    loop {
        let Response::Timeline { page } = timeline::read(shared, session, at, 64).await? else {
            return Err(Failure::Internal);
        };
        if turn.is_none() {
            turn = page.entries.last().map(|entry| entry.turn);
        }
        for entry in page
            .entries
            .iter()
            .rev()
            .filter(|entry| entry.parent_call.is_none())
        {
            if turn != Some(entry.turn) {
                return Ok(None);
            }
            match entry.kind {
                EntryKind::Failure {
                    failure: TurnFailure::RateLimit { resets_at },
                    ..
                } => {
                    return Ok(resets_at);
                }
                EntryKind::UserPrompt { .. } | EntryKind::Failure { .. } => return Ok(None),
                _ => {}
            }
        }
        let Some(first) = page.entries.first().filter(|_| page.more) else {
            return Ok(None);
        };
        at = timeline::Page::Before(first.seq);
    }
}

/// Applies `action` to `session`'s waiting reset and returns its snapshot.
fn change(
    shared: &Arc<Shared>,
    session: SessionId,
    feed: &SessionFeed,
    action: Action,
) -> Result<Response, Failure> {
    let (_, record) = recorded(shared, session)?;
    if record.closed {
        return Err(Failure::SessionClosed { session });
    }
    let mut resets = lock(&shared.sessions.resets);
    let reset = resets.entry(session).or_default();
    match action {
        Action::User(true) => arm(shared, session, reset, ContinueBy::User)?,
        Action::User(false) => reset.disarm(),
        Action::Afk if record.modes.afk && reset.armed.is_none() && reset.waiting.is_some() => {
            arm(shared, session, reset, ContinueBy::Afk)?;
        }
        Action::Afk
            if !record.modes.afk && reset.armed.is_some_and(|a| a.view.by == ContinueBy::Afk) =>
        {
            reset.disarm();
        }
        Action::Afk => {}
    }
    publish(shared, feed, reset);
    Ok(Response::Session {
        summary: feed.summary(),
    })
}

/// Arms `reset` on `session` for `by`; an existing timer keeps its
/// deadline when the user takes it over from AFK.
fn arm(
    shared: &Arc<Shared>,
    session: SessionId,
    reset: &mut Reset,
    by: ContinueBy,
) -> Result<(), Failure> {
    let waiting = reset.waiting.ok_or(Failure::NoResetWaiting { session })?;
    if let Some(armed) = &mut reset.armed {
        armed.view.by = by;
        return Ok(());
    }
    let now = chrono::Utc::now().timestamp_millis();
    let at = fire_at(waiting, now, shared.config.continue_margin);
    let armed = Armed {
        id: Uuid::now_v7(),
        view: ContinueAt { at, by },
    };
    reset.armed = Some(armed);
    let (timer, cancelled) = tokio::sync::oneshot::channel();
    reset.timer = Some(timer);
    let daemon = Arc::downgrade(shared);
    shared.tasks.clone().spawn(async move {
        tokio::select! {
            () = wait_for_reset(at, || chrono::Utc::now().timestamp_millis()) => {
                if let Some(shared) = daemon.upgrade() {
                    fire(&shared, session, armed).await;
                }
            }
            _ = cancelled => {}
        }
    });
    Ok(())
}

/// Waits for the Unix millisecond deadline `at`, using `now` as the wall clock.
async fn wait_for_reset(at: i64, now: impl Fn() -> i64) {
    loop {
        let current = now();
        if current >= at {
            return;
        }
        let remaining = Duration::from_millis(at.abs_diff(current));
        tokio::time::sleep(remaining.min(RESET_CLOCK_INTERVAL)).await;
    }
}

/// Computes the fire time from `reset` or `now` if already past, plus `margin`.
fn fire_at(reset: i64, now: i64, margin: Duration) -> i64 {
    reset
        .max(now)
        .saturating_add(i64::try_from(margin.as_millis()).unwrap_or(i64::MAX))
}

/// Sends the scheduled prompt through the normal send path if `armed`
/// still owns `session`'s reset. Preflight refusals consume the ticket too.
/// Publishes the switch once the send is over: until its turn is open the
/// Session shows it as armed, so it never looks like one that stopped.
async fn fire(shared: &Arc<Shared>, session: SessionId, armed: Armed) {
    let result = open::send_reset(shared, session, Message::text(CONTINUE_MESSAGE), armed).await;
    if let Err(error) = &result
        && !matches!(
            error,
            Failure::NoResetWaiting { .. } | Failure::SessionClosed { .. }
        )
    {
        tracing::info!(%session, %error, "Continue at reset couldn't send its message");
    }
    let mut resets = lock(&shared.sessions.resets);
    if let Some(reset) = resets.get_mut(&session) {
        if reset.owns(armed) {
            *reset = Reset::default();
        }
        if let Some(feed) = shared.live.hub.session(session) {
            publish(shared, &feed, reset);
        }
    }
}

/// Checks `armed` before starting a Harness and at the actor's final
/// delivery point, returning the current owner of a valid ticket.
pub(in crate::sessions) fn ticket_owner(
    shared: &Shared,
    session: SessionId,
    armed: Armed,
    afk: bool,
) -> Result<ContinueBy, Failure> {
    lock(&shared.sessions.resets)
        .get(&session)
        .and_then(|reset| reset.owner(armed, afk))
        .ok_or(Failure::NoResetWaiting { session })
}

impl Reset {
    /// Cancels the timer while leaving the last failure eligible for another arm.
    fn disarm(&mut self) {
        self.armed = None;
        self.timer = None;
    }

    /// Returns the ticket's current owner if `armed` is still active and
    /// the owner still authorizes automatic delivery under the current `afk` mode.
    fn owner(&self, armed: Armed, afk: bool) -> Option<ContinueBy> {
        let by = self.armed.filter(|_| self.owns(armed))?.view.by;
        (by == ContinueBy::User || afk).then_some(by)
    }

    /// Whether `armed` still owns this reset.
    fn owns(&self, armed: Armed) -> bool {
        self.armed.is_some_and(|current| current.id == armed.id)
    }
}

/// Publishes the reset switch for clients watching `feed`.
fn publish(shared: &Shared, feed: &SessionFeed, reset: &Reset) {
    feed.update_summary(&shared.live.hub, |summary| {
        summary.continue_at = reset.armed.map(|a| a.view);
    });
}

/// Disarms `session` and forgets its eligibility when it closes.
pub(in crate::sessions) fn forget_reset(shared: &Shared, session: SessionId) {
    let mut resets = lock(&shared.sessions.resets);
    let reset = resets.entry(session).or_default();
    *reset = Reset::default();
    if let Some(feed) = shared.live.hub.session(session) {
        publish(shared, &feed, reset);
    }
}

/// Cancels `session`'s arm on Restart without changing which turn last failed.
pub(super) fn cancel_reset(shared: &Shared, session: SessionId) {
    let mut resets = lock(&shared.sessions.resets);
    if let Some(reset) = resets.get_mut(&session) {
        reset.disarm();
        if let Some(feed) = shared.live.hub.session(session) {
            publish(shared, &feed, reset);
        }
    }
}

impl Actor {
    /// Rechecks automatic delivery before claiming its ticket and sending
    /// `message` as the next normal turn.
    pub(super) async fn continue_message(
        &mut self,
        message: Message,
        armed: Armed,
    ) -> Result<ensemblr_core::followup::Disposition, Failure> {
        if self.turn_running() {
            return Err(Failure::TurnRunning);
        }
        open::send_checks(
            &self.out.shared,
            self.out.workspace,
            self.out.id,
            self.out.harness,
            &message,
        )?;
        let by = self.out.claim_continue(armed)?;
        let how = ensemblr_core::followup::SendHow::Auto;
        let result = self.message(message, how, None, Some(by)).await;
        self.say_undelivered(&result).await;
        result
    }

    /// Applies a reset switch or AFK transition after earlier actor messages.
    pub(super) fn change_reset(&self, action: Action) -> Result<Response, Failure> {
        if self.gate.closing {
            return Err(Failure::SessionClosed {
                session: self.out.id,
            });
        }
        change(&self.out.shared, self.out.id, &self.out.feed, action)
    }
}

impl Publisher {
    /// Records the latest reset eligibility after a turn and applies any
    /// standing AFK instruction. An idle successful turn clears eligibility.
    /// Call it before the turn's last state is published, so that a Session
    /// about to continue by itself is never seen as only failed.
    pub(super) fn reset_after_turn(&self) {
        let waiting = match self.state {
            SessionState::Failed {
                failure: TurnFailure::RateLimit { resets_at },
            } => resets_at,
            _ => None,
        };
        let reset = Reset {
            waiting,
            ..Reset::default()
        };
        {
            let mut resets = lock(&self.shared.sessions.resets);
            publish(&self.shared, &self.feed, &reset);
            resets.insert(self.id, reset);
        }
        if waiting.is_some()
            && let Err(error) = change(&self.shared, self.id, &self.feed, Action::Afk)
        {
            tracing::debug!(session = %self.id, %error, "couldn't arm Continue at reset");
        }
    }

    /// Claims an automatic delivery once, returning who armed the timer.
    /// A previous message or AFK turning off can invalidate the ticket. The
    /// switch stays published until the turn is open, or [`fire`] is through.
    pub(super) fn claim_continue(&self, armed: Armed) -> Result<ContinueBy, Failure> {
        let (_, record) = recorded(&self.shared, self.id)?;
        let mut resets = lock(&self.shared.sessions.resets);
        let reset = resets.entry(self.id).or_default();
        if record.closed {
            return Err(Failure::SessionClosed { session: self.id });
        }
        let by = reset
            .owner(armed, record.modes.afk)
            .ok_or(Failure::NoResetWaiting { session: self.id })?;
        *reset = Reset::default();
        Ok(by)
    }

    /// A message reached the Session, so an earlier reset can no longer send.
    pub(super) fn disarm_reset(&self) {
        let mut resets = lock(&self.shared.sessions.resets);
        let reset = resets.entry(self.id).or_default();
        *reset = Reset::default();
        publish(&self.shared, &self.feed, reset);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A sleeping Machine advances wall time while its monotonic clock barely moves.
    #[tokio::test(start_paused = true)]
    async fn a_reset_elapsed_during_sleep_fires_within_one_poll_interval() {
        let wall = std::cell::Cell::new(1_000);
        let at = fire_at(7_201_000, wall.get(), CONTINUE_MARGIN);
        let waiting = wait_for_reset(at, || wall.get());
        tokio::pin!(waiting);

        assert!(
            tokio::time::timeout(Duration::from_secs(1), &mut waiting)
                .await
                .is_err()
        );
        wall.set(at + 1);
        assert!(
            tokio::time::timeout(Duration::from_secs(60), waiting)
                .await
                .is_ok()
        );
    }

    /// A Workspace Move refuses automatic Continue at preflight. That
    /// failure cannot arm another automatic send once the Move is over.
    #[tokio::test]
    async fn a_refused_automatic_send_cannot_rearm_the_same_failure() {
        use ensemblr_core::control::Lineage;
        use ensemblr_core::modes::{ModeChange, SessionModes};
        use ensemblr_core::{EnvironmentId, MoveId};
        use ensemblr_protocol::WorkState;

        use crate::control::ops::workspace::tests::fixture::Fixture;
        use crate::sessions::modes;
        use crate::state::Held;

        let fixture = Fixture::new().await;
        let shared = &fixture.shared;
        let session = fixture.session(
            Lineage::ROOT,
            SessionModes {
                afk: true,
                plan: false,
            },
        );
        let (_, record) = recorded(shared, session).unwrap();
        let waiting = chrono::Utc::now().timestamp_millis() + 60_000;
        let state = SessionState::Failed {
            failure: TurnFailure::RateLimit {
                resets_at: Some(waiting),
            },
        };
        let feed = Arc::new(SessionFeed::new(
            session,
            fixture.workspace,
            record,
            state,
            false,
        ));
        shared.live.hub.put_session(Arc::clone(&feed));
        lock(&shared.sessions.resets).insert(
            session,
            Reset {
                waiting: Some(waiting),
                ..Reset::default()
            },
        );
        afk_changed(shared, session).await;
        let armed = lock(&shared.sessions.resets)
            .get(&session)
            .unwrap()
            .armed
            .unwrap();
        shared.state.holds().insert(
            fixture.workspace,
            Held {
                mv: MoveId::from_uuid(Uuid::now_v7()),
                to: EnvironmentId::from_uuid(Uuid::now_v7()),
                before: WorkState::Ready,
                package: None,
                touched: tokio::time::Instant::now(),
            },
        );

        fire(shared, session, armed).await;
        assert_eq!(feed.summary().continue_at, None);
        shared.state.holds().remove(&fixture.workspace);
        modes::set(shared, session, ModeChange::Afk(false))
            .await
            .unwrap();
        modes::set(shared, session, ModeChange::Afk(true))
            .await
            .unwrap();
        assert_eq!(feed.summary().continue_at, None);
        assert!(matches!(
            set(shared, session, true).await,
            Err(Failure::NoResetWaiting { .. })
        ));
    }

    #[test]
    fn a_future_reset_waits_for_the_provider_and_the_margin() {
        assert_eq!(fire_at(62_000, 60_000, CONTINUE_MARGIN), 92_000);
    }

    #[test]
    fn a_past_reset_waits_the_full_margin_from_now() {
        assert_eq!(fire_at(20_000, 60_000, CONTINUE_MARGIN), 90_000);
    }

    #[test]
    fn switching_off_afk_invalidates_only_an_afk_owned_ticket() {
        let armed = Armed {
            id: Uuid::now_v7(),
            view: ContinueAt {
                at: 90_000,
                by: ContinueBy::Afk,
            },
        };
        let mut reset = Reset {
            waiting: Some(60_000),
            armed: Some(armed),
            ..Reset::default()
        };
        assert_eq!(reset.owner(armed, true), Some(ContinueBy::Afk));
        assert_eq!(reset.owner(armed, false), None);
        reset.armed = Some(Armed {
            view: ContinueAt {
                by: ContinueBy::User,
                ..armed.view
            },
            ..armed
        });
        assert_eq!(reset.owner(armed, false), Some(ContinueBy::User));
        reset.disarm();
        assert_eq!(reset.owner(armed, true), None);
        assert_eq!(reset.waiting, Some(60_000));
    }

    #[test]
    fn a_new_arm_at_the_same_deadline_invalidates_the_old_ticket() {
        let view = ContinueAt {
            at: 90_000,
            by: ContinueBy::Afk,
        };
        let old = Armed {
            id: Uuid::now_v7(),
            view,
        };
        let new = Armed {
            id: Uuid::now_v7(),
            view,
        };
        let reset = Reset {
            waiting: Some(60_000),
            armed: Some(new),
            ..Reset::default()
        };
        assert!(!reset.owns(old));
        assert!(reset.owns(new));
    }
}
