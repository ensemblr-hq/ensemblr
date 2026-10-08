//! The trigger engine: one actor that owns every Trigger source and starts
//! a Run when one fires (ADR 0021).
//!
//! It reads every Automation whose Home machine is this one, and again each
//! time one is saved or deleted. Then it waits on all of its sources at
//! once: the wall clock for schedules, inotify for watched Folders, the
//! webhook server, logind for wake, and the daemon's shutdown. Login is
//! checked once, as it starts. Each fire becomes a task that calls
//! [`Registry::start_run`], so a slow start never holds the others up.
//!
//! What it knows about each Trigger, it publishes on the
//! [`TriggerBoard`](super::state::TriggerBoard) for the list and the
//! editor.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use chrono::{DateTime, Local, TimeDelta, Utc};
use concierge_core::{AutomationId, RunCause, TaskId, Trigger, TriggerKind};
use concierge_protocol::{FailureKind, TaskStatus};
use concierge_store::Reader;
use croner::Cron;
use subtle::ConstantTimeEq as _;
use tokio::sync::{broadcast, mpsc, watch};
use tokio::task::{self, JoinError, JoinHandle, JoinSet};
use tokio::time::{Instant, sleep_until};

use super::clock::{Clock, PowerEvent, from_millis, to_millis};
use super::power;
use super::schedule::{self, Step};
use super::start::RunStart;
use super::state::{Command, TriggerState, unreadable_schedule};
use super::watch::{Change, Watching};
use super::webhook::{self, Answer, Hit, WebhookListener};
use crate::config::{LoginSource, PowerSource, Triggers};
use crate::registry::{Registry, Shared};

/// The store meta key that holds the token of the last login that fired.
const LOGIN_KEY: &str = "login-token";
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
    format!("schedule-checked:{automation}")
}

/// The meta that sets `automation`'s schedule checkpoint to `at`. Saving a
/// schedule writes it, so the schedule counts from the save.
pub(crate) fn checkpoint(automation: AutomationId, at: DateTime<Utc>) -> (String, String) {
    (checkpoint_key(automation), to_millis(at).to_string())
}

/// A schedule as the engine follows it.
#[derive(Debug)]
struct Scheduled {
    cron: Result<Cron, String>,
    /// When the schedule was last checked: it fires for what matched after.
    checked: DateTime<Utc>,
}

/// What the engine waits on besides itself.
struct Sources {
    commands: mpsc::UnboundedReceiver<Command>,
    changes: mpsc::UnboundedReceiver<Change>,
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
    let watching = Watching::new(changes_sender, registry.shared.layout.clone());
    let (hits_sender, hits) = mpsc::channel(WAITING_HITS);
    let mut background = Vec::new();
    let webhook_problem = match webhook {
        WebhookListener::Listening(listener, port) => {
            tracing::info!(port, "webhooks listen on 127.0.0.1");
            background.push(tokio::spawn(webhook::serve(listener, port, hits_sender)));
            None
        }
        WebhookListener::Off => Some("Webhooks are turned off in this daemon.".to_owned()),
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
        clock: triggers.clock,
        tick: triggers.tick,
        next_tick: Instant::now() + triggers.tick,
        kinds: HashMap::new(),
        schedules: HashMap::new(),
        login_or_wake: Vec::new(),
        watching,
        fires: JoinSet::new(),
        firing: HashMap::new(),
        last_task: HashMap::new(),
        last_wake: None,
        webhook_problem,
        wake_problem: None,
        detecting_power: detecting,
        background,
    };
    let sources = Sources {
        commands,
        changes,
        hits,
        power,
        login: triggers.login,
        stopping,
    };
    tokio::spawn(engine.run(sources))
}

struct Engine {
    registry: Arc<Registry>,
    clock: Arc<dyn Clock>,
    tick: Duration,
    /// When the next regular check is due.
    next_tick: Instant,
    /// The Trigger kind of every Automation the engine follows.
    kinds: HashMap<AutomationId, TriggerKind>,
    schedules: HashMap<AutomationId, Scheduled>,
    login_or_wake: Vec<AutomationId>,
    watching: Watching,
    /// The Runs being started, each answering the Task it started.
    fires: JoinSet<Option<TaskId>>,
    /// Which Automation each of `fires` is for.
    firing: HashMap<task::Id, AutomationId>,
    /// The Task of the last Run the engine started for each Automation.
    last_task: HashMap<AutomationId, TaskId>,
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
        self.reload().await;
        let login = std::mem::replace(&mut sources.login, LoginSource::Detect);
        self.login(login).await;
        loop {
            let evaluation = self.next_evaluation();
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
                Some(change) = sources.changes.recv() => self.change(change),
                () = sleep_until(settling.unwrap_or(evaluation)), if settling.is_some() => {
                    self.settle();
                }
                () = sleep_until(evaluation) => self.tick().await,
            }
        }
        self.stop().await;
    }

    /// Stops listening, then waits for the Runs already starting, so none
    /// is left half made when the Tasks stop.
    async fn stop(mut self) {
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

    async fn command(&mut self, command: Command) {
        match command {
            Command::Reload(answer) => {
                self.reload().await;
                // The saver may have given up waiting.
                let _gone = answer.send(());
            }
        }
    }

    /// Reads every Automation this Machine runs and follows its Trigger.
    async fn reload(&mut self) {
        let shared = Arc::clone(&self.registry.shared);
        let automations = match shared.store.read(Reader::automations).await {
            Ok(automations) => automations,
            Err(error) => {
                tracing::error!(%error, "the trigger engine couldn't read the Automations");
                return;
            }
        };
        let machine = shared.store.machine();
        let now = self.clock.now();
        let mut kinds = HashMap::new();
        let mut schedules = HashMap::new();
        let mut login_or_wake = Vec::new();
        let mut folders = HashMap::new();
        for automation in automations.iter().filter(|found| found.runs_on(machine)) {
            let id = automation.id();
            kinds.insert(id, automation.trigger().kind());
            match automation.trigger() {
                Trigger::Schedule(cron) => {
                    let checked = self.checkpoint(id, now).await;
                    let cron = schedule::parse_cron(cron.cron());
                    schedules.insert(id, Scheduled { cron, checked });
                }
                Trigger::WatchedFolder(folder) => {
                    folders.insert(id, folder.path().to_owned());
                }
                Trigger::LoginOrWake => login_or_wake.push(id),
                Trigger::LocalWebhook(_) | Trigger::TerminalCommand => {}
            }
        }
        self.kinds = kinds;
        self.schedules = schedules;
        self.login_or_wake = login_or_wake;
        self.watching.set(folders);
        self.publish();
    }

    /// The checkpoint of `automation`'s schedule: the later of the one in
    /// memory, which a Run being started may not have written yet, and the
    /// stored one, which a save resets. A schedule without one starts
    /// counting `now`.
    async fn checkpoint(&self, automation: AutomationId, now: DateTime<Utc>) -> DateTime<Utc> {
        let store = &self.registry.shared.store;
        let stored = match store.meta(&checkpoint_key(automation)).await {
            Ok(value) => value
                .and_then(|value| value.parse::<u64>().ok())
                .and_then(from_millis),
            Err(error) => {
                tracing::warn!(%error, %automation, "couldn't read a schedule's checkpoint");
                None
            }
        };
        let remembered = self
            .schedules
            .get(&automation)
            .map(|scheduled| scheduled.checked);
        if let Some(checked) = stored.max(remembered) {
            return checked;
        }
        self.write(vec![checkpoint(automation, now)]).await;
        now
    }

    /// Fires every login-or-wake Automation if this is a new login.
    async fn login(&mut self, source: LoginSource) {
        let token = match source {
            LoginSource::Fixed(token) => Some(token),
            LoginSource::Detect => power::login_token().await,
        };
        let Some(token) = token else {
            tracing::warn!("couldn't tell which login this is, so login won't fire Automations");
            return;
        };
        match self.registry.shared.store.meta(LOGIN_KEY).await {
            Ok(Some(last)) if last == token => {
                tracing::debug!("the same login as before: the daemon restarted");
                return;
            }
            Ok(_) => {}
            Err(error) => {
                tracing::warn!(%error, "couldn't read the last login, so login won't fire Automations");
                return;
            }
        }
        tracing::info!(automations = self.login_or_wake.len(), "a new login");
        let meta = vec![(LOGIN_KEY.to_owned(), token)];
        if self.login_or_wake.is_empty() {
            self.write(meta).await;
            return;
        }
        for automation in self.login_or_wake.clone() {
            self.fire(automation, TriggerKind::LoginOrWake, meta.clone());
        }
    }

    async fn power(&mut self, event: Option<PowerEvent>) {
        match event {
            Some(PowerEvent::Woke) => {
                let now = self.clock.now();
                let recent = self
                    .last_wake
                    .is_some_and(|last| now >= last && now - last < WAKE_GAP);
                if recent {
                    tracing::debug!(
                        "woke again within moments; login-or-wake Automations don't fire twice"
                    );
                } else {
                    tracing::info!("the machine woke");
                    self.last_wake = Some(now);
                    for automation in self.login_or_wake.clone() {
                        self.fire(automation, TriggerKind::LoginOrWake, Vec::new());
                    }
                }
                self.evaluate(now).await;
            }
            Some(PowerEvent::Sleeping) => tracing::debug!("the machine is suspending"),
            None => {
                if self.detecting_power {
                    self.wake_problem = Some(
                        "Concierge can't hear the machine wake, so only login fires this. \
                         The daemon's log says why."
                            .to_owned(),
                    );
                    self.publish();
                }
            }
        }
    }

    /// The regular check: schedules against the wall clock, and Folders
    /// that couldn't be watched.
    async fn tick(&mut self) {
        let now = Instant::now();
        if now >= self.next_tick {
            self.next_tick = now + self.tick;
            if self.watching.retry() {
                self.publish();
            }
        }
        self.evaluate(self.clock.now()).await;
    }

    /// Fires every schedule that is due at `now`, once.
    async fn evaluate(&mut self, now: DateTime<Utc>) {
        let mut due = Vec::new();
        let mut rewound = Vec::new();
        for (automation, scheduled) in &mut self.schedules {
            let Ok(cron) = &scheduled.cron else {
                continue;
            };
            match schedule::evaluate(cron, scheduled.checked, now, &Local) {
                Step::Wait => {}
                Step::Fire => {
                    scheduled.checked = now;
                    due.push(*automation);
                }
                Step::Rewind => {
                    tracing::info!(automation = %automation, "the clock went back; the schedule counts from now");
                    scheduled.checked = now;
                    rewound.push(checkpoint(*automation, now));
                }
            }
        }
        if due.is_empty() && rewound.is_empty() {
            return;
        }
        self.write(rewound).await;
        for automation in due {
            self.fire(
                automation,
                TriggerKind::Schedule,
                vec![checkpoint(automation, now)],
            );
        }
        self.publish();
    }

    /// When the engine next has to look at the clock: the next tick, or
    /// the next schedule due before it.
    fn next_evaluation(&self) -> Instant {
        let now = self.clock.now();
        let due = self
            .schedules
            .values()
            .filter_map(|scheduled| {
                let cron = scheduled.cron.as_ref().ok()?;
                schedule::next_after(cron, scheduled.checked, &Local)
            })
            .min();
        due.map_or(self.next_tick, |due| {
            let wait = (due - now).to_std().unwrap_or(Duration::ZERO);
            self.next_tick.min(Instant::now() + wait + SLACK)
        })
    }

    fn change(&mut self, change: Change) {
        let (firing, last_task, shared) = (&self.firing, &self.last_task, &self.registry.shared);
        self.watching.observe(change, Instant::now(), |automation| {
            is_busy(firing, last_task, shared, automation)
        });
    }

    /// Fires every watched Folder whose changes have settled.
    fn settle(&mut self) {
        for automation in self.watching.debounce.settled(Instant::now()) {
            if is_busy(
                &self.firing,
                &self.last_task,
                &self.registry.shared,
                automation,
            ) {
                tracing::debug!(%automation, "a watched Folder changed while its Run works");
                continue;
            }
            self.fire(automation, TriggerKind::WatchedFolder, Vec::new());
        }
    }

    /// Starts a Run of `automation` for `kind`, recording `meta` with it.
    fn fire(&mut self, automation: AutomationId, kind: TriggerKind, meta: Vec<(String, String)>) {
        if self.registry.shared.is_stopping() {
            tracing::debug!(%automation, "a Trigger fired while the daemon stops");
            return;
        }
        let registry = Arc::clone(&self.registry);
        let handle = self.fires.spawn(async move {
            let (task, _answer) = start(&registry, automation, kind, meta).await;
            task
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
            let (task, answer) = called(&registry, hit.automation, hit.token).await;
            // The caller may have hung up.
            let _gone = hit.answer.send(answer);
            task
        });
        self.firing.insert(handle.id(), automation);
    }

    fn fired(&mut self, joined: Result<(task::Id, Option<TaskId>), JoinError>) {
        let (id, task) = match joined {
            Ok((id, task)) => (id, task),
            Err(error) => {
                tracing::error!(%error, "starting a Run failed");
                (error.id(), None)
            }
        };
        let Some(automation) = self.firing.remove(&id) else {
            return;
        };
        if let Some(task) = task {
            self.last_task.insert(automation, task);
        }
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
                }) => TriggerState {
                    armed: true,
                    problem: None,
                    next_run: schedule::next_after(cron, *checked, &Local).map(to_millis),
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

/// Whether `automation` has a Run starting or at work, so a change in its
/// watched Folder is its own doing.
fn is_busy(
    firing: &HashMap<task::Id, AutomationId>,
    last_task: &HashMap<AutomationId, TaskId>,
    shared: &Shared,
    automation: AutomationId,
) -> bool {
    firing.values().any(|starting| *starting == automation)
        || last_task.get(&automation).is_some_and(|task| {
            matches!(
                shared.status(*task),
                TaskStatus::Working | TaskStatus::AwaitingApproval
            )
        })
}

/// The next power event, or `None` once there will be no more. Without a
/// source it never answers.
async fn next_power(power: &mut Option<broadcast::Receiver<PowerEvent>>) -> Option<PowerEvent> {
    let Some(events) = power else {
        return std::future::pending().await;
    };
    match events.recv().await {
        Ok(event) => Some(event),
        Err(broadcast::error::RecvError::Lagged(missed)) => {
            // Something was missed; checking as if woken is always safe.
            tracing::warn!(missed, "missed power events");
            Some(PowerEvent::Woke)
        }
        Err(broadcast::error::RecvError::Closed) => {
            *power = None;
            None
        }
    }
}

/// Starts a Run of `automation` for `kind` with `meta`. A Run that doesn't
/// start still writes `meta`, so the Trigger doesn't fire again for the
/// same reason.
async fn start(
    registry: &Registry,
    automation: AutomationId,
    kind: TriggerKind,
    meta: Vec<(String, String)>,
) -> (Option<TaskId>, Answer) {
    match registry
        .start_run(automation, RunCause::Trigger(kind), meta.clone())
        .await
    {
        Ok(RunStart::Started(run)) => (Some(run.task), Answer::Started(run.id)),
        Ok(RunStart::Skipped) => {
            advance(registry, meta).await;
            (None, Answer::Busy)
        }
        Err(failure) => {
            tracing::warn!(%automation, %failure, "a Trigger fired but no Run started");
            advance(registry, meta).await;
            let answer = match failure.kind {
                FailureKind::UnknownAutomation | FailureKind::InvalidRequest => Answer::Unknown,
                _ => Answer::Failed,
            };
            (None, answer)
        }
    }
}

async fn advance(registry: &Registry, meta: Vec<(String, String)>) {
    if let Err(error) = registry
        .shared
        .store
        .append_with_meta(Vec::new(), meta)
        .await
    {
        tracing::error!(%error, "couldn't save a Trigger's checkpoint");
    }
}

/// Answers a webhook call for `automation` that carried `token`.
async fn called(
    registry: &Registry,
    automation: AutomationId,
    token: Option<String>,
) -> (Option<TaskId>, Answer) {
    let Ok(found) = registry.automation(automation).await else {
        return (None, Answer::Unknown);
    };
    let Trigger::LocalWebhook(secret) = found.trigger() else {
        return (None, Answer::Unknown);
    };
    if !found.runs_on(registry.shared.store.machine()) {
        return (None, Answer::Unknown);
    }
    let matches =
        token.is_some_and(|token| bool::from(token.as_bytes().ct_eq(secret.as_str().as_bytes())));
    if !matches {
        tracing::warn!(%automation, "refused a webhook call without the right secret");
        return (None, Answer::Refused);
    }
    start(registry, automation, TriggerKind::LocalWebhook, Vec::new()).await
}
