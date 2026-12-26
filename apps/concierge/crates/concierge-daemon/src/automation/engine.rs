//! The trigger engine: one actor that owns every Trigger source and starts
//! a Run when one fires (ADR 0021).
//!
//! It reads every Automation that runs on this Machine, and again each
//! time one is saved or deleted. Then it waits on all of its sources at
//! once: the wall clock for schedules, inotify for watched Folders, the
//! webhook server, logind for wake, and the daemon's shutdown. Login is
//! checked once, concurrently with the rest, as logind may be slow to
//! answer. Each fire becomes a task that calls [`Registry::start_run`], so
//! a slow start never holds the others up. The sources are polled in a
//! fixed order, timers before file changes, so a flood of changes can't
//! hold a schedule or a settled Folder back.
//!
//! What it knows about each Trigger, it publishes on the
//! [`TriggerBoard`](super::state::TriggerBoard) for the list and the
//! editor.

mod folders;
mod triggers;
mod trust;

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use chrono::{DateTime, Local, TimeDelta, Utc};
use concierge_core::{Automation, AutomationId, ParsedSchedule, RunCause, Trigger, TriggerKind};
use concierge_protocol::FailureKind;
use subtle::ConstantTimeEq as _;
use tokio::sync::{broadcast, mpsc, oneshot, watch};
use tokio::task::{self, JoinError, JoinHandle, JoinSet};
use tokio::time::{Instant, sleep_until};

pub(crate) use self::trust::CLOCK_KEY;
use self::trust::Trust;
use super::busy::Busy;
use super::clock::{Clock, PowerEvent, to_millis};
use super::power;
use super::schedule;
use super::start::{RunStart, StartFailure};
use super::state::{Command, TriggerState, unreadable_schedule};
use super::watch::{Change, Setup, Watching};
use super::webhook::{self, Answer, Hit, WebhookListener};
use crate::config::{LoginSource, PowerSource, Triggers};
use crate::registry::Registry;

/// The store meta key that holds the token of the last login that fired.
const LOGIN_KEY: &str = "login-token";
/// The start of the store meta key of a schedule's checkpoint.
const CHECKPOINT_PREFIX: &str = "schedule-checked:";
/// How many file changes are taken in at once before the timers are looked
/// at again.
const CHANGE_BATCH: usize = 256;
/// The shortest gap between two wakes that both fire login-or-wake
/// Automations. A lid opened and shut again doesn't start twice.
const WAKE_GAP: TimeDelta = TimeDelta::seconds(30);
/// How many webhook calls wait for the engine at once.
const WAITING_HITS: usize = 16;
/// How far past a schedule's due time the engine wakes, so the wall clock
/// has surely reached it.
const SLACK: Duration = Duration::from_millis(10);
/// How many power events wait for the engine at once.
const WAITING_POWER: usize = 8;

/// The store meta key of `automation`'s schedule checkpoint.
fn checkpoint_key(automation: AutomationId) -> String {
    format!("{CHECKPOINT_PREFIX}{automation}")
}

/// The meta that removes `automation`'s schedule checkpoint, for an
/// Automation that is deleted or whose Trigger isn't a schedule.
pub(crate) fn forget_checkpoint(automation: AutomationId) -> (String, String) {
    (checkpoint_key(automation), String::new())
}

/// Whether writing `value` for `key` moves the key forward, given what is
/// `stored`. Only a schedule checkpoint can fail to: one older than the
/// stored one is a slow fire landing after a save, and is not written.
pub(super) fn is_newer_checkpoint(key: &str, value: &str, stored: Option<&str>) -> bool {
    if !key.starts_with(CHECKPOINT_PREFIX) {
        return true;
    }
    let Ok(candidate) = value.parse::<u64>() else {
        return true;
    };
    stored
        .and_then(|stored| stored.parse::<u64>().ok())
        .is_none_or(|stored| candidate > stored)
}

/// The meta that sets `automation`'s schedule checkpoint to `at`. Saving a
/// schedule writes it, so the schedule counts from the save.
pub(crate) fn checkpoint(automation: AutomationId, at: DateTime<Utc>) -> (String, String) {
    (checkpoint_key(automation), to_millis(at).to_string())
}

/// A schedule as the engine follows it.
#[derive(Debug)]
struct Scheduled {
    cron: Result<ParsedSchedule, String>,
    /// When the schedule was last checked: it fires for what matched after.
    /// `None` while the store can't be read for it: it fires nothing until a
    /// tick reads it.
    checked: Option<DateTime<Utc>>,
    /// The cron expression as the Automation writes it.
    written: String,
}

/// What the engine waits on besides itself.
struct Sources {
    commands: mpsc::UnboundedReceiver<Command>,
    changes: mpsc::UnboundedReceiver<Change>,
    setups: mpsc::UnboundedReceiver<Setup>,
    hits: mpsc::Receiver<Hit>,
    power: Option<broadcast::Receiver<PowerEvent>>,
    login: LoginSource,
    stopping: watch::Receiver<bool>,
}

/// Starts the engine for `registry`. It runs until `stopping` turns true,
/// then stops its sources, waits for the Runs it is starting, and ends.
pub(crate) fn spawn(
    registry: Arc<Registry>,
    triggers: Triggers,
    webhook: WebhookListener,
    stopping: watch::Receiver<bool>,
) -> JoinHandle<()> {
    let (commands_sender, commands) = mpsc::unbounded_channel();
    registry.shared.triggers.connect(commands_sender);
    let (changes_sender, changes) = mpsc::unbounded_channel();
    let (setups_sender, setups) = mpsc::unbounded_channel();
    let watching = Watching::new(
        changes_sender,
        setups_sender,
        registry.shared.layout.clone(),
    );
    let (hits_sender, hits) = mpsc::channel(WAITING_HITS);
    let mut background = Vec::new();
    let webhook_problem = match webhook {
        WebhookListener::Listening(listener, port) => {
            tracing::info!(port, "webhooks listen on 127.0.0.1");
            background.push(tokio::spawn(webhook::serve(listener, port, hits_sender)));
            None
        }
        WebhookListener::Off => Some("Webhooks are off on this Machine.".to_owned()),
        WebhookListener::Failed(problem) => Some(problem),
    };
    let (power, detecting) = match triggers.power {
        PowerSource::Detect => {
            let (events, received) = broadcast::channel(WAITING_POWER);
            background.push(tokio::spawn(async move {
                if let Err(problem) = power::watch(events).await {
                    tracing::warn!(%problem, "wake won't fire login-or-wake Automations");
                }
            }));
            (Some(received), true)
        }
        PowerSource::Events(events) => (Some(events.subscribe()), false),
        PowerSource::Ignored => (None, false),
    };
    let engine = Engine {
        registry,
        stopping: stopping.clone(),
        clock: triggers.clock,
        tick: triggers.tick,
        next_tick: Instant::now() + triggers.tick,
        kinds: HashMap::new(),
        schedules: HashMap::new(),
        loaded: false,
        login_or_wake: Vec::new(),
        watching,
        fires: JoinSet::new(),
        firing: HashMap::new(),
        busy: Busy::default(),
        next_sample: Instant::now(),
        evaluation: Instant::now() + triggers.tick,
        trust: Trust::default(),
        waiting: Vec::new(),
        pending_login: None,
        last_wake: None,
        webhook_problem,
        wake_problem: None,
        detecting_power: detecting,
        background,
    };
    let sources = Sources {
        commands,
        changes,
        setups,
        hits,
        power,
        login: triggers.login,
        stopping,
    };
    tokio::spawn(engine.run(sources))
}

/// A save that answers once the Folders it set up are watched or have
/// failed.
struct Waiting {
    answer: oneshot::Sender<()>,
    folders: HashSet<PathBuf>,
}

/// What came of waiting on the machine's power events.
enum Power {
    Event(PowerEvent),
    /// Events were missed: the clock may have jumped.
    Missed,
    /// There will be no more.
    Gone,
}

struct Engine {
    registry: Arc<Registry>,
    stopping: watch::Receiver<bool>,
    clock: Arc<dyn Clock>,
    tick: Duration,
    /// When the next regular check is due.
    next_tick: Instant,
    /// The Trigger kind of every Automation the engine follows.
    kinds: HashMap<AutomationId, TriggerKind>,
    schedules: HashMap<AutomationId, Scheduled>,
    /// Whether the Automations were read once since the daemon started.
    loaded: bool,
    login_or_wake: Vec<AutomationId>,
    watching: Watching,
    /// The Runs being started.
    fires: JoinSet<()>,
    /// Which Automation each of `fires` is for.
    firing: HashMap<task::Id, AutomationId>,
    /// Until when each Automation's changes are its own Run's.
    busy: Busy,
    /// When the Runs in `busy` are looked at next.
    next_sample: Instant,
    /// When the engine next has to look at the clock: the next tick, or the
    /// next schedule due before it. Worked out when the schedules or their
    /// checkpoints change, not on every file change.
    evaluation: Instant,
    /// Whether the wall clock can be trusted, from the latest time seen.
    trust: Trust,
    /// Saves waiting for Folders to be set up.
    waiting: Vec<Waiting>,
    /// The login token being worked out.
    pending_login: Option<JoinHandle<Option<String>>>,
    /// When the last wake fired login-or-wake Automations.
    last_wake: Option<DateTime<Utc>>,
    webhook_problem: Option<String>,
    wake_problem: Option<String>,
    /// Whether wake comes from logind, so losing it is worth a problem.
    detecting_power: bool,
    /// The webhook server and the logind listener.
    background: Vec<JoinHandle<()>>,
}

impl Engine {
    async fn run(mut self, mut sources: Sources) {
        self.trust = Trust::new(self.read_seen().await);
        self.reload(None).await;
        let login = std::mem::replace(&mut sources.login, LoginSource::Detect);
        self.pending_login = Some(tokio::spawn(async move {
            match login {
                LoginSource::Fixed(token) => Some(token),
                LoginSource::Detect => power::login_token().await,
            }
        }));
        loop {
            let settling = self.watching.debounce.next_deadline();
            tokio::select! {
                biased;
                changed = sources.stopping.changed() => {
                    if changed.is_err() || *sources.stopping.borrow() {
                        break;
                    }
                }
                Some(command) = sources.commands.recv() => self.command(command).await,
                Some(joined) = self.fires.join_next_with_id(), if !self.fires.is_empty() => {
                    self.fired(joined);
                }
                Some(hit) = sources.hits.recv() => self.hit(hit),
                event = next_power(&mut sources.power) => self.power(event).await,
                Some(setup) = sources.setups.recv() => self.setup(setup),
                token = next_login(&mut self.pending_login) => self.login(token).await,
                () = sleep_until(self.next_sample), if !self.busy.is_empty() => self.sample(),
                () = sleep_until(settling.unwrap_or(self.evaluation)), if settling.is_some() => {
                    self.settle();
                }
                () = sleep_until(self.evaluation) => self.tick().await,
                // Last: a flood of changes can't starve the timers above.
                Some(change) = sources.changes.recv() => {
                    self.change(change);
                    for _ in 0..CHANGE_BATCH {
                        let Ok(more) = sources.changes.try_recv() else {
                            break;
                        };
                        self.change(more);
                    }
                }
            }
        }
        self.stop().await;
    }

    /// Stops listening, then waits for the Runs already starting, so none
    /// is left half made when the Tasks stop.
    async fn stop(mut self) {
        if let Some(login) = self.pending_login.take() {
            login.abort();
        }
        for background in self.background.drain(..) {
            background.abort();
            // Aborted is the expected way for these to end.
            let _aborted = background.await;
        }
        while let Some(joined) = self.fires.join_next_with_id().await {
            self.fired(joined);
        }
        tracing::debug!("the trigger engine stopped");
    }

    /// Carries out `command`, from a client's change to the Automations or a
    /// Run that started. The Runs that finished starting have written their
    /// checkpoints, so they are taken out before a reload waits on them. A
    /// reload is answered once the Folders are watched, so what the editor
    /// shows as armed is armed; the saver may have given up waiting.
    async fn command(&mut self, command: Command) {
        match command {
            Command::Reload { saved, answer } => {
                while let Some(joined) = self.fires.try_join_next_with_id() {
                    self.fired(joined);
                }
                let seen = self.read_seen().await;
                self.trust.reloaded(saved.is_some(), seen);
                let settling = self.reload(saved).await;
                if settling.is_empty() {
                    let _gone = answer.send(());
                } else {
                    self.waiting.push(Waiting {
                        answer,
                        folders: settling,
                    });
                }
            }
            Command::Started(automation) => {
                if self.kinds.get(&automation) == Some(&TriggerKind::WatchedFolder) {
                    self.note_at_work(automation, Instant::now());
                }
            }
        }
    }

    /// Starts a Run of `automation` for `kind`, recording `meta` with it.
    fn fire(&mut self, automation: AutomationId, kind: TriggerKind, meta: Vec<(String, String)>) {
        if self.registry.shared.is_stopping() {
            tracing::debug!(%automation, "a Trigger fired while the daemon stops");
            return;
        }
        let registry = Arc::clone(&self.registry);
        let stopping = self.stopping.clone();
        let handle = self.fires.spawn(async move {
            start_when_admitted(&registry, automation, kind, meta, stopping).await;
        });
        self.firing.insert(handle.id(), automation);
    }

    /// Checks a webhook call's secret and starts its Run.
    fn hit(&mut self, hit: Hit) {
        if self.registry.shared.is_stopping() {
            // The caller may have hung up.
            let _gone = hit.answer.send(Answer::Stopping);
            return;
        }
        let registry = Arc::clone(&self.registry);
        let automation = hit.automation;
        let handle = self.fires.spawn(async move {
            let answer = called(&registry, hit.automation, hit.token).await;
            // The caller may have hung up.
            let _gone = hit.answer.send(answer);
        });
        self.firing.insert(handle.id(), automation);
    }

    fn fired(&mut self, joined: Result<(task::Id, ()), JoinError>) {
        let id = match joined {
            Ok((id, ())) => id,
            Err(error) => {
                tracing::error!(%error, "starting a Run failed");
                error.id()
            }
        };
        self.firing.remove(&id);
    }

    /// Tells the board what the engine knows about every Trigger.
    fn publish(&self) {
        let states = self
            .kinds
            .iter()
            .map(|(automation, kind)| (*automation, self.state(*automation, *kind)))
            .collect();
        self.registry.shared.triggers.publish(states);
    }

    /// What the board says about the `kind` Trigger of `automation`: whether
    /// it is armed, what is wrong with it, and when a schedule runs next.
    fn state(&self, automation: AutomationId, kind: TriggerKind) -> TriggerState {
        let armed = |problem: Option<String>| TriggerState {
            armed: problem.is_none(),
            problem,
            next_run: None,
        };
        match kind {
            TriggerKind::Schedule => match self.schedules.get(&automation) {
                Some(Scheduled {
                    cron: Ok(cron),
                    checked,
                    ..
                }) => TriggerState {
                    armed: true,
                    problem: self.trust.is_unsynced().then(|| {
                        "The computer's clock is far behind, so schedules wait until it is \
                         right again."
                            .to_owned()
                    }),
                    next_run: checked
                        .and_then(|checked| schedule::next_after(cron, checked, &Local))
                        .map(to_millis),
                },
                Some(Scheduled {
                    cron: Err(error), ..
                }) => unreadable_schedule(error),
                None => armed(Some("The schedule isn't loaded yet.".to_owned())),
            },
            TriggerKind::WatchedFolder => armed(self.watching.problem(automation)),
            TriggerKind::LocalWebhook => armed(self.webhook_problem.clone()),
            // Login still fires when wake can't be heard.
            TriggerKind::LoginOrWake => TriggerState {
                armed: true,
                problem: self.wake_problem.clone(),
                next_run: None,
            },
            TriggerKind::TerminalCommand => armed(None),
        }
    }

    /// Sets `meta` in the store on its own, for a checkpoint with no Run.
    async fn write(&self, meta: Vec<(String, String)>) {
        if let Err(error) = self
            .registry
            .shared
            .store
            .append_with_meta(Vec::new(), meta)
            .await
        {
            tracing::error!(%error, "couldn't save a Trigger's checkpoint");
        }
    }
}

/// The next power event. Without a source it never answers.
async fn next_power(power: &mut Option<broadcast::Receiver<PowerEvent>>) -> Power {
    let Some(events) = power else {
        return std::future::pending().await;
    };
    match events.recv().await {
        Ok(event) => Power::Event(event),
        Err(broadcast::error::RecvError::Lagged(missed)) => {
            tracing::warn!(missed, "missed power events");
            Power::Missed
        }
        Err(broadcast::error::RecvError::Closed) => {
            *power = None;
            Power::Gone
        }
    }
}

/// The login token once it is worked out; never, if it already was.
async fn next_login(pending: &mut Option<JoinHandle<Option<String>>>) -> Option<String> {
    let Some(handle) = pending else {
        return std::future::pending().await;
    };
    let joined = handle.await;
    *pending = None;
    joined.unwrap_or_else(|error| {
        tracing::warn!(%error, "couldn't work out which login this is");
        None
    })
}

/// Retries an engine Trigger with the same checkpoint once an install fails, unless shutdown wins.
pub(super) async fn start_when_admitted(
    registry: &Registry,
    automation: AutomationId,
    kind: TriggerKind,
    meta: Vec<(String, String)>,
    mut stopping: watch::Receiver<bool>,
) {
    let mut updates = registry.shared.updates.worker.subscribe();
    while !*stopping.borrow() {
        if start(registry, automation, kind, &meta).await != Answer::Updating {
            return;
        }
        tokio::select! {
            _ = stopping.changed() => return,
            update = updates.changed() => {
                if update.is_err() {
                    return;
                }
            }
        }
    }
}

/// Starts a Run of `automation` for `kind` and advances `meta` only when
/// the Trigger has been consumed. Returns a retryable answer during an install.
async fn start(
    registry: &Registry,
    automation: AutomationId,
    kind: TriggerKind,
    meta: &[(String, String)],
) -> Answer {
    match registry
        .try_start_run(automation, RunCause::Trigger(kind), meta.to_vec())
        .await
    {
        Ok(RunStart::Started(run)) => Answer::Started(run.id),
        Ok(RunStart::Skipped) => {
            advance(registry, automation, meta.to_vec()).await;
            Answer::Busy
        }
        Err(_) if registry.shared.is_stopping() => Answer::Stopping,
        Err(StartFailure::Refused(_)) => Answer::Updating,
        Err(StartFailure::Run(failure)) => {
            tracing::warn!(%automation, %failure, "a Trigger fired but no Run started");
            match failure.kind {
                FailureKind::UnknownAutomation | FailureKind::InvalidRequest => Answer::Unknown,
                _ => {
                    advance(registry, automation, meta.to_vec()).await;
                    Answer::Failed
                }
            }
        }
    }
}

/// Moves the checkpoints in `meta` forward without a Run.
async fn advance(registry: &Registry, automation: AutomationId, meta: Vec<(String, String)>) {
    if let Err(failure) = registry.record_checkpoints(automation, meta, true).await {
        tracing::error!(%failure, "couldn't save a Trigger's checkpoint");
    }
}

/// Answers a webhook call for `automation` that carried `token`.
///
/// An id that names no Automation, one without a webhook here, or one
/// turned off is refused exactly like a wrong secret, so a caller without
/// the secret can't tell which ids exist.
async fn called(registry: &Registry, automation: AutomationId, token: Option<String>) -> Answer {
    let secret = registry
        .automation(automation)
        .await
        .ok()
        .filter(|found| registry.shared.store.runs_here(found) && found.enabled())
        .and_then(|found| match found.trigger() {
            Trigger::LocalWebhook(secret) => Some(secret.clone()),
            _ => None,
        });
    let Some(secret) = secret else {
        tracing::warn!(%automation, "refused a webhook call to an Automation without a webhook here");
        return Answer::Refused;
    };
    let matches =
        token.is_some_and(|token| bool::from(token.as_bytes().ct_eq(secret.as_str().as_bytes())));
    if !matches {
        tracing::warn!(%automation, "refused a webhook call without the right secret");
        return Answer::Refused;
    }
    start(registry, automation, TriggerKind::LocalWebhook, &[]).await
}

/// The schedules whose checkpoints this Machine forgets: the ones it stops
/// following now, and on the first read since the daemon started, every
/// Automation it doesn't follow. A schedule it follows again, because it is
/// turned on or this Machine is picked again, then counts from then, even
/// when the change came in while the daemon was stopped (ADR 0034, 0092).
fn unfollowed(
    loaded: bool,
    before: &HashMap<AutomationId, Scheduled>,
    after: &HashMap<AutomationId, Scheduled>,
    automations: &[Automation],
) -> Vec<AutomationId> {
    let candidates: Vec<AutomationId> = if loaded {
        before.keys().copied().collect()
    } else {
        automations.iter().map(Automation::id).collect()
    };
    candidates
        .into_iter()
        .filter(|id| !after.contains_key(id))
        .collect()
}

/// Where a schedule's checkpoint counts from.
#[derive(Debug, PartialEq, Eq)]
enum Resumed {
    /// From a time it was checked before.
    At(DateTime<Utc>),
    /// It was never checked: it starts counting now.
    New,
    /// The store couldn't be read and memory holds nothing: it waits, so
    /// that nothing overwrites the stored checkpoint.
    Unread,
}

/// Picks a schedule's checkpoint from the `stored` one, `None` when the store
/// couldn't be read, and the `remembered` one. The later wins, unless
/// `prefer_stored` says the stored one does.
fn resumed(
    stored: Option<Option<DateTime<Utc>>>,
    remembered: Option<DateTime<Utc>>,
    prefer_stored: bool,
) -> Resumed {
    let checked = match stored {
        Some(stored) if prefer_stored => stored.or(remembered),
        Some(stored) => stored.max(remembered),
        None => remembered,
    };
    match checked {
        Some(checked) => Resumed::At(checked),
        None if stored.is_some() => Resumed::New,
        None => Resumed::Unread,
    }
}

/// Whether another Machine's change just gave this one a schedule, as
/// `written`, to follow: turned it on, picked this Machine for it, or
/// rewrote it. `known` is how this Machine followed it until now. Like a
/// save here, that counts the schedule from now, so it doesn't catch up on
/// what it matched meanwhile (ADR 0034, 0092). Not on the first read since
/// the daemon started, which catches up on what was missed while it was
/// stopped, and not for a save here, which wrote its own checkpoint.
fn taken_up_elsewhere(
    known: Option<&Scheduled>,
    written: &str,
    loaded: bool,
    saved_here: bool,
) -> bool {
    loaded && !saved_here && known.is_none_or(|known| known.written != written)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_newer_schedule_checkpoint_moves_one_forward() {
        let key = checkpoint_key(AutomationId::from_uuid(uuid::Uuid::now_v7()));

        assert!(is_newer_checkpoint(&key, "200", None));
        assert!(is_newer_checkpoint(&key, "200", Some("100")));
        assert!(!is_newer_checkpoint(&key, "100", Some("200")));
        assert!(!is_newer_checkpoint(&key, "200", Some("200")));
    }

    #[test]
    fn a_schedule_another_machine_hands_this_one_counts_from_now() {
        let followed = Scheduled {
            cron: Err(String::new()),
            checked: Some(Utc::now()),
            written: "0 9 * * *".to_owned(),
        };

        // Turned on, or this Machine picked, elsewhere.
        assert!(taken_up_elsewhere(None, "0 9 * * *", true, false));
        // Rewritten elsewhere.
        assert!(taken_up_elsewhere(
            Some(&followed),
            "0 10 * * *",
            true,
            false
        ));
        // Unchanged, saved here, or read as the daemon starts.
        assert!(!taken_up_elsewhere(
            Some(&followed),
            "0 9 * * *",
            true,
            false
        ));
        assert!(!taken_up_elsewhere(None, "0 9 * * *", true, true));
        assert!(!taken_up_elsewhere(None, "0 9 * * *", false, false));
    }

    #[test]
    fn a_schedule_whose_checkpoint_cannot_be_read_waits_instead_of_starting_over() {
        let now = Utc::now();

        assert_eq!(resumed(None, None, false), Resumed::Unread);
        assert_eq!(resumed(None, Some(now), true), Resumed::At(now));
        assert_eq!(resumed(Some(None), None, false), Resumed::New);
        assert_eq!(resumed(Some(Some(now)), None, false), Resumed::At(now));
    }

    #[test]
    fn a_schedule_no_longer_followed_forgets_its_checkpoint() {
        let scheduled = || Scheduled {
            cron: Err(String::new()),
            checked: Some(Utc::now()),
            written: "0 9 * * *".to_owned(),
        };
        let (kept, dropped) = (
            AutomationId::from_uuid(uuid::Uuid::from_u128(1)),
            AutomationId::from_uuid(uuid::Uuid::from_u128(2)),
        );
        let before = HashMap::from([(kept, scheduled()), (dropped, scheduled())]);
        let after = HashMap::from([(kept, scheduled())]);

        assert_eq!(unfollowed(true, &before, &after, &[]), [dropped]);
        assert_eq!(unfollowed(true, &after, &after, &[]), []);
    }

    #[test]
    fn meta_that_is_not_a_checkpoint_is_always_written() {
        assert!(is_newer_checkpoint(
            "login-token",
            "boot-1/1",
            Some("boot-9/9")
        ));
        let key = checkpoint_key(AutomationId::from_uuid(uuid::Uuid::now_v7()));
        // Forgetting a checkpoint writes an empty value.
        assert!(is_newer_checkpoint(&key, "", Some("200")));
    }
}
