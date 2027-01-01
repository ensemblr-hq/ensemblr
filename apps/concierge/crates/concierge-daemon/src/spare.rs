//! The warm spare: one `claude` started ahead of the next Chat, so its first
//! message skips the CLI's startup (ADR 0023).
//!
//! The daemon keeps one reservation for "the next Chat": a Task id and a
//! Scratch made in advance, and a `claude` running with exactly what a
//! plain new Chat with that id and Scratch starts with, in the Approval
//! mode, on the model and at the thinking level a new Chat starts with
//! (ADR 0032, ADR 0036, ADR 0040), and with the default Connectors
//! (ADR 0056). Nothing is written to the history until
//! a Chat adopts it, so an unused reservation never shows. A Chat that is
//! not plain, or whose settings differ, starts its own `claude` as it
//! always did.

use std::collections::HashSet;
use std::fmt;
use std::io;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use chrono::{DateTime, TimeDelta, Utc};
use concierge_core::{
    Access, AccessLevel, ApprovalMode, Model, SessionId, Task, TaskId, ThinkingLevel, WORK_FOLDER,
};
use ensemblr_claude::{Build, CliBackend, WarmSpare};
use ensemblr_harness::SpawnSettings;
use tokio::sync::Notify;
use tokio::task::JoinHandle;
use tokio::time::{Instant, sleep};
use uuid::Uuid;

use crate::agents;
use crate::config::WarmSpareSetup;
use crate::connectors::{self, Launched, Plan};
use crate::registry::Shared;
use crate::remembered;
use crate::task::{Warm, launch};
use ensemblr_base::describe;

/// How long to wait before trying again after a spare couldn't be started.
const RETRY_AFTER: Duration = Duration::from_secs(30);

/// How much more time the wall clock may show passing than the monotonic
/// clock before the machine counts as having slept: the monotonic clock
/// stops while it is suspended.
const SLEPT_GAP: Duration = Duration::from_mins(1);

/// A Chat created from a spare: the Task it is, and its `claude`.
#[derive(Debug)]
pub(crate) struct Adoption {
    /// The Task id the reservation held, which the Chat must use: its
    /// Scratch and its `claude`'s prompt name it.
    pub(crate) task: TaskId,
    /// The Scratch made for the reservation.
    pub(crate) scratch: PathBuf,
    /// The running `claude`, whose Claude Code session is the Chat's.
    pub(crate) warm: Warm,
}

/// The daemon's warm spare, or nothing when it is off.
pub(crate) struct Reserve {
    inner: Option<Arc<Inner>>,
    keeper: Mutex<Option<JoinHandle<()>>>,
}

impl fmt::Debug for Reserve {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Reserve")
            .field("on", &self.inner.is_some())
            .finish_non_exhaustive()
    }
}

/// What a new Chat starts with when its request names nothing, and so what
/// the spare is started with. Only a Chat that starts with the same can
/// take the spare: its `claude`'s prompt names the Approval mode
/// (ADR 0036), and its command line the model and the thinking level.
#[derive(Debug, Clone, PartialEq, Eq)]
struct ChatStart {
    approval_mode: ApprovalMode,
    model: Option<Model>,
    thinking_level: Option<ThinkingLevel>,
}

impl ChatStart {
    /// What `task` starts with.
    fn of(task: &Task) -> Self {
        Self {
            approval_mode: task.approval_mode(),
            model: task.model().cloned(),
            thinking_level: task.thinking_level(),
        }
    }
}

/// What the spare was started for.
#[derive(Debug, Clone)]
struct Reservation {
    task: TaskId,
    scratch: PathBuf,
    /// What a new Chat started with when the spare started.
    start: ChatStart,
    /// What it was started with for its Connectors.
    connectors: Plan,
    /// What it can start agents with (ADR 0326). Its token reaches the Chat
    /// that takes it.
    agents: agents::Launched,
    settings: SpawnSettings,
    /// The `claude` binary it was started from.
    build: Option<Build>,
    /// How many times the Concierge Skills had been written when it
    /// started: it loaded them as they were then (ADR 0090).
    skills: u64,
    /// When its `claude` was started, and with that listed its models
    /// (ADR 0327).
    started: Instant,
    /// When its `claude` was ready, by the monotonic clock.
    since: Instant,
    /// The same moment by the wall clock, which keeps counting while the
    /// machine sleeps.
    since_wall: DateTime<Utc>,
}

struct Inner {
    shared: Arc<Shared>,
    setup: WarmSpareSetup,
    spare: WarmSpare<CliBackend>,
    reservation: Mutex<Option<Reservation>>,
    /// The Tasks of reservations a Chat took and hasn't recorded yet: their
    /// Scratch belongs to no Task the store knows meanwhile (ADR 0051).
    adopting: Mutex<HashSet<TaskId>>,
    /// Held while the reservation changes: while a spare starts, is taken
    /// or is replaced, never while the keeper only checks it. An adoption
    /// that finds it held starts its own `claude` rather than wait for one
    /// to start.
    gate: tokio::sync::Mutex<()>,
    /// Wakes the keeper: the spare was taken.
    wake: Notify,
}

/// Why a reservation is replaced.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Reason {
    TooOld,
    Slept,
    Exited,
    ClaudeChanged,
    DefaultsChanged,
    ConnectorsChanged,
    SkillsChanged,
    AgentsChanged,
}

impl fmt::Display for Reason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::TooOld => "it is too old",
            Self::Slept => "the machine slept since it started",
            Self::Exited => "it exited",
            Self::ClaudeChanged => "claude was updated",
            Self::DefaultsChanged => {
                "new Chats start in another Approval mode, on another model or at another thinking level now"
            }
            Self::ConnectorsChanged => "new Chats start with other Connectors now",
            Self::SkillsChanged => "the Concierge Skills changed since it started",
            Self::AgentsChanged => "how Tasks start agents changed since it started",
        })
    }
}

impl Reserve {
    /// No spare, ever.
    pub(crate) const fn off() -> Self {
        Self {
            inner: None,
            keeper: Mutex::new(None),
        }
    }

    /// Keeps a spare as `setup` says, from now on. Call it inside the
    /// runtime. Nothing is kept when `setup` is off or there is no
    /// `claude`.
    pub(crate) fn start(shared: Arc<Shared>, setup: WarmSpareSetup) -> Self {
        let Some(backend) = shared.backend.clone().filter(|_| setup.enabled) else {
            return Self::off();
        };
        let inner = Arc::new(Inner {
            shared,
            setup,
            spare: WarmSpare::new(Arc::new(backend)),
            reservation: Mutex::new(None),
            adopting: Mutex::default(),
            gate: tokio::sync::Mutex::new(()),
            wake: Notify::new(),
        });
        let keeper = tokio::spawn(keep(Arc::clone(&inner)));
        Self {
            inner: Some(inner),
            keeper: Mutex::new(Some(keeper)),
        }
    }

    /// Takes the spare for `request`, when it is a plain Chat that would
    /// start exactly as the spare did. A new spare is prepared afterwards.
    pub(crate) async fn adopt(&self, request: &Task) -> Option<Adoption> {
        self.inner.as_ref()?.adopt(request).await
    }

    /// The Tasks the spare holds a Scratch for: its reservation's, and
    /// those a Chat took and [`Reserve::adopted`] hasn't settled yet.
    pub(crate) fn reserved(&self) -> Vec<TaskId> {
        let Some(inner) = &self.inner else {
            return Vec::new();
        };
        let reserved = lock(&inner.reservation)
            .as_ref()
            .map(|reservation| reservation.task);
        lock(&inner.adopting)
            .iter()
            .copied()
            .chain(reserved)
            .collect()
    }

    /// Says the Chat that took the spare for `task` is recorded, or failed
    /// to be and its Scratch is gone.
    pub(crate) fn adopted(&self, task: TaskId) {
        if let Some(inner) = &self.inner {
            lock(&inner.adopting).remove(&task);
        }
    }

    /// Stops the spare's `claude` and removes its unused Scratch. Nothing
    /// is kept afterwards.
    pub(crate) async fn stop(&self) {
        let Some(inner) = &self.inner else {
            return;
        };
        let keeper = lock(&self.keeper).take();
        if let Some(keeper) = keeper {
            keeper.abort();
            // Waits for the keeper to let go of whatever it was starting.
            let _ended = keeper.await;
        }
        inner.forget().await;
        // A start that was cut short may have made a Scratch no one knows.
        inner.sweep().await;
    }
}

/// What the Chat that takes `reservation` knows of its `claude`'s Connectors.
fn launched(reservation: &Reservation) -> Launched {
    let launched = Launched::new(
        &reservation.connectors,
        reservation.settings.working_directory.clone(),
        Vec::new(),
    );
    if reservation.agents.registration.is_some() {
        launched.with_agents()
    } else {
        launched
    }
}

impl Inner {
    /// [`Reserve::adopt`] for `request`. A Chat that asked for another mode, or
    /// starts on another model or level, can't take this spare; the next Chat
    /// that matches it still can.
    async fn adopt(&self, request: &Task) -> Option<Adoption> {
        if self.shared.is_stopping() || !launch::is_plain_chat(request) {
            return None;
        }
        let _gate = self.gate.try_lock().ok()?;
        let reservation = {
            let mut reserved = lock(&self.reservation);
            if reserved.as_ref()?.start != ChatStart::of(request) {
                return None;
            }
            let taken = reserved.take()?;
            lock(&self.adopting).insert(taken.task);
            taken
        };
        let adopted = self.take(&reservation, request).await;
        if adopted.is_none() {
            self.remove_scratch(&reservation.scratch).await;
            lock(&self.adopting).remove(&reservation.task);
        }
        self.wake.notify_one();
        let session = adopted?;
        tracing::info!(task = %reservation.task, "a new Chat took the warm spare");
        let connectors = launched(&reservation);
        Some(Adoption {
            task: reservation.task,
            scratch: reservation.scratch,
            warm: Warm {
                session,
                connectors,
                agents: reservation.agents,
                working_directory: reservation.settings.working_directory,
                model: reservation.settings.model,
                effort: reservation.settings.effort,
                unused_after: self.setup.unused_after,
                started: reservation.started,
            },
        })
    }

    /// The spare's `claude`, if the Chat `request` would start as it did
    /// and it is still fit to use.
    async fn take(
        &self,
        reservation: &Reservation,
        request: &Task,
    ) -> Option<ensemblr_claude::CliSession> {
        let task = Task::new(
            reservation.task,
            request.session(),
            request.access(),
            request.approval_mode(),
        )
        .with_model(request.model().cloned())
        .with_thinking_level(request.thinking_level());
        let Some(connectors) = connectors::for_plain_chat(&self.shared).await else {
            self.discard_spare().await;
            return None;
        };
        let skills = crate::skills::prepared(&self.shared).await;
        let planned = launch::plain_chat_settings(
            &task,
            self.shared.layout.home(),
            &reservation.scratch,
            self.shared.terminal_client.as_deref(),
            skills.as_deref(),
            &connectors,
            &reservation.agents,
        );
        if planned.as_ref() != Some(&reservation.settings) {
            tracing::warn!("a plain Chat wouldn't start like the warm spare; starting its own");
            self.discard_spare().await;
            return None;
        }
        if crate::ensemblr::read_only_root(&self.shared, None)
            .await
            .is_some()
        {
            tracing::info!(
                "Ensemblr's root is read only, which a spare can't keep; starting a Chat of its own"
            );
            self.discard_spare().await;
            return None;
        }
        if let Some(reason) = self.stale(reservation).await {
            tracing::info!(%reason, "the warm spare is stale; starting a Chat of its own");
            self.discard_spare().await;
            return None;
        }
        self.spare.take(&reservation.settings)
    }

    /// Why `reservation` should not be used any more, if it should not.
    async fn stale(&self, reservation: &Reservation) -> Option<Reason> {
        let wall = self.shared.clock.now() - reservation.since_wall;
        if let Some(reason) = aged(wall, reservation.since.elapsed(), self.setup.max_age) {
            return Some(reason);
        }
        if !self.spare.is_ready_for(&reservation.settings) {
            return Some(Reason::Exited);
        }
        if self.shared.skills.generation() != reservation.skills {
            return Some(Reason::SkillsChanged);
        }
        if self.shared.agents.settings() != reservation.agents.settings {
            return Some(Reason::AgentsChanged);
        }
        let backend = self.shared.backend.as_ref()?;
        (backend.cli().build().await != reservation.build).then_some(Reason::ClaudeChanged)
    }

    /// Why the keeper should replace `reservation`, if it should, now that
    /// a new Chat starts with `start`. Checked here, not when a Chat takes
    /// the spare: a Chat that asked for the spare's mode outright can
    /// still take it.
    async fn check(&self, reservation: &Reservation, start: &ChatStart) -> Option<Reason> {
        if let Some(reason) = self.stale(reservation).await {
            return Some(reason);
        }
        if *start != reservation.start {
            return Some(Reason::DefaultsChanged);
        }
        let connectors = connectors::for_plain_chat(&self.shared).await;
        (connectors.as_ref() != Some(&reservation.connectors)).then_some(Reason::ConnectorsChanged)
    }

    /// Whether the reservation is still the one made for `task`: no Chat
    /// took it.
    fn is_reserved(&self, task: TaskId) -> bool {
        lock(&self.reservation)
            .as_ref()
            .is_some_and(|reservation| reservation.task == task)
    }

    /// Checks the reservation and starts a new one when there is none or
    /// it is stale. Returns how long to wait before checking again.
    ///
    /// The check runs without the gate, which a Chat that finds held
    /// starts its own `claude` rather than wait for: a Chat that comes
    /// while the keeper looks still takes a ready spare. Only the keeper
    /// starts a reservation, so all a Chat can do meanwhile is take it.
    async fn ensure(&self) -> Duration {
        let start = self.chat_start().await;
        let current = lock(&self.reservation).clone();
        let stale = match &current {
            None => None,
            Some(reservation) => match self.check(reservation, &start).await {
                None => {
                    return self
                        .setup
                        .max_age
                        .saturating_sub(reservation.since.elapsed())
                        .min(self.setup.check_every);
                }
                Some(reason) => Some((reservation.task, reason)),
            },
        };
        let _gate = self.gate.lock().await;
        // A Chat that took the spare during the check leaves nothing to
        // replace; a new one is started all the same.
        if let Some((task, reason)) = stale
            && self.is_reserved(task)
        {
            tracing::info!(%reason, "replacing the warm spare");
            self.forget().await;
        }
        match self.prepare(start).await {
            Ok(()) | Err(PrepareError::Ensemblr) => self.setup.check_every,
            Err(error) => {
                tracing::warn!(error = %describe(&error), "couldn't start a warm spare; trying again later");
                RETRY_AFTER
            }
        }
    }

    /// Makes a Scratch and starts a `claude` for the next plain Chat, which
    /// starts with `start`.
    ///
    /// None starts while Ensemblr is connected: its token would belong to no
    /// Task (ADR 0124), and a spare runs unsandboxed, where Ensemblr's root
    /// would be writable. The skills are read once they are written, since a
    /// later write makes the spare stale. The reservation is recorded before
    /// `claude` starts, so a stop that interrupts the start still finds the
    /// Scratch to remove. The handshake says what the next Chat's composer can
    /// offer, and is the listing of Claude Code's models that open Tasks follow
    /// (ADR 0327). One without models keeps the last list.
    async fn prepare(&self, start: ChatStart) -> Result<(), PrepareError> {
        let backend = self.shared.backend.as_ref().ok_or(PrepareError::NoClaude)?;
        let build = backend.cli().build().await;
        let connectors = connectors::for_plain_chat(&self.shared)
            .await
            .ok_or(PrepareError::Connectors)?;
        if connectors.ensemblr
            || crate::ensemblr::read_only_root(&self.shared, None)
                .await
                .is_some()
        {
            return Err(PrepareError::Ensemblr);
        }
        let task = TaskId::from_uuid(Uuid::now_v7());
        let scratch = self
            .shared
            .layout
            .prepare_scratch(task)
            .await
            .map_err(PrepareError::Scratch)?;
        let candidate = Task::new(
            task,
            SessionId::from_uuid(Uuid::new_v4()),
            Access::new(AccessLevel::FullAccess),
            start.approval_mode,
        )
        .with_model(start.model.clone())
        .with_thinking_level(start.thinking_level);
        let skills = crate::skills::prepared(&self.shared).await;
        let generation = self.shared.skills.generation();
        let agents = agents::Launched {
            settings: self.shared.agents.settings(),
            registration: connectors
                .agents
                .then(|| self.shared.agents.register())
                .flatten()
                .map(Arc::new),
            projects: Vec::new(),
        };
        let Some(settings) = launch::plain_chat_settings(
            &candidate,
            self.shared.layout.home(),
            &scratch,
            self.shared.terminal_client.as_deref(),
            skills.as_deref(),
            &connectors,
            &agents,
        ) else {
            self.remove_scratch(&scratch).await;
            return Err(PrepareError::NotPlain);
        };
        let started = Instant::now();
        *lock(&self.reservation) = Some(Reservation {
            task,
            scratch: scratch.clone(),
            start,
            connectors,
            agents,
            settings: settings.clone(),
            build,
            skills: generation,
            started,
            since: Instant::now(),
            since_wall: self.shared.clock.now(),
        });
        if let Err(error) = self.spare.prepare(settings).await {
            self.forget().await;
            return Err(PrepareError::Start(error));
        }
        let options = self.spare.options();
        if let Some(options) = options.filter(|options| !options.models.is_empty())
            && self.shared.offered.list(&options, started)
        {
            self.shared.publish_models();
        }
        if let Some(reservation) = lock(&self.reservation).as_mut() {
            reservation.since = Instant::now();
            reservation.since_wall = self.shared.clock.now();
        }
        tracing::info!(%task, started_in_ms = started.elapsed().as_millis(), "a warm spare is ready");
        Ok(())
    }

    /// What a new Chat starts with when its request names nothing
    /// (ADR 0032, ADR 0040), which the spare is started with: the remembered
    /// Approval mode, and the default model and thinking level fitted to
    /// what the latest `claude` offers, as `Registry::create` fits them. A
    /// store that can't be read gives Ask on Claude Code's default model
    /// and level, what a Chat starts with when nothing is stored.
    async fn chat_start(&self) -> ChatStart {
        let store = &self.shared.store;
        let remembered = async {
            let (_, approval_mode) =
                remembered::access_and_mode(store, Some(AccessLevel::FullAccess), None).await?;
            let (model, thinking_level) =
                remembered::model::for_new_task(store, &self.shared.offered).await?;
            Ok::<_, concierge_protocol::Failure>(ChatStart {
                approval_mode,
                model,
                thinking_level,
            })
        };
        match remembered.await {
            Ok(start) => start,
            Err(failure) => {
                tracing::warn!(%failure, "couldn't read what new Chats start with; starting the spare for Ask on Claude Code's defaults");
                ChatStart {
                    approval_mode: ApprovalMode::Ask,
                    model: None,
                    thinking_level: None,
                }
            }
        }
    }

    /// Stops the spare and removes the Scratch made for it.
    async fn forget(&self) {
        let reservation = lock(&self.reservation).take();
        self.discard_spare().await;
        if let Some(reservation) = reservation {
            self.remove_scratch(&reservation.scratch).await;
        }
    }

    async fn discard_spare(&self) {
        if let Err(error) = self.spare.discard().await {
            tracing::warn!(%error, "couldn't stop the warm spare cleanly");
        }
    }

    async fn remove_scratch(&self, scratch: &std::path::Path) {
        match tokio::fs::remove_dir_all(scratch).await {
            Ok(()) => {}
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => {
                tracing::warn!(%error, scratch = %scratch.display(), "couldn't remove an unused Scratch");
            }
        }
    }

    /// Removes the unused Scratch directories no Task owns: what a daemon
    /// that died with a spare running left behind.
    async fn sweep(&self) {
        let root = self.shared.layout.scratches();
        let Ok(mut entries) = tokio::fs::read_dir(&root).await else {
            return;
        };
        while let Ok(Some(entry)) = entries.next_entry().await {
            let path = entry.path();
            let Some(task) = entry
                .file_name()
                .to_str()
                .and_then(|name| name.parse::<TaskId>().ok())
            else {
                continue;
            };
            if !is_unused(&path).await {
                continue;
            }
            let known = self
                .shared
                .store
                .read(move |reader| reader.task(task).map(|summary| summary.is_some()))
                .await;
            // A history that can't be read says nothing about the Scratch.
            if matches!(known, Ok(false)) {
                tracing::info!(%task, "removing the Scratch of a warm spare that never became a Chat");
                self.remove_scratch(&path).await;
            }
        }
    }
}

/// Why a spare whose `claude` started `wall` ago by the wall clock and
/// `monotonic` ago by the monotonic clock should be replaced, if it should.
///
/// A wall clock far ahead of the monotonic one means the machine slept:
/// whatever the spare's `claude` held open across the suspend (connections,
/// MCP servers) is better started again. Otherwise the older of the two
/// ages counts, so neither a suspend nor a clock set back keeps an old
/// spare.
fn aged(wall: TimeDelta, monotonic: Duration, max_age: Duration) -> Option<Reason> {
    let wall = wall.to_std().unwrap_or(Duration::ZERO);
    if wall > monotonic + SLEPT_GAP {
        return Some(Reason::Slept);
    }
    (wall.max(monotonic) >= max_age).then_some(Reason::TooOld)
}

/// Whether a Scratch holds nothing a Task made: it is empty, or holds only
/// the empty work folder every Scratch is made with (ADR 0057).
async fn is_unused(scratch: &std::path::Path) -> bool {
    let Ok(mut entries) = tokio::fs::read_dir(scratch).await else {
        return false;
    };
    let mut work_folder = None;
    loop {
        match entries.next_entry().await {
            Ok(None) => break,
            Ok(Some(entry)) if entry.file_name() == WORK_FOLDER && work_folder.is_none() => {
                work_folder = Some(entry);
            }
            Ok(Some(_)) | Err(_) => return false,
        }
    }
    match work_folder {
        None => true,
        Some(entry) => {
            matches!(entry.file_type().await, Ok(kind) if kind.is_dir())
                && is_empty(&entry.path()).await
        }
    }
}

async fn is_empty(directory: &std::path::Path) -> bool {
    match tokio::fs::read_dir(directory).await {
        Ok(mut entries) => matches!(entries.next_entry().await, Ok(None)),
        Err(_) => false,
    }
}

/// Why a spare couldn't be prepared.
#[derive(Debug, thiserror::Error)]
enum PrepareError {
    #[error("there is no claude")]
    NoClaude,
    #[error("couldn't make its Scratch")]
    Scratch(#[source] io::Error),
    #[error("a plain Chat has no settings")]
    NotPlain,
    #[error("couldn't read the Connectors a new Chat starts with")]
    Connectors,
    #[error(
        "new Chats start with the Ensemblr Connector, whose token no spare can hold, or \
         Ensemblr's root is read only, which no spare keeps"
    )]
    Ensemblr,
    #[error("claude didn't start")]
    Start(#[source] ensemblr_harness::StartError),
}

/// Keeps the spare ready until the daemon stops.
async fn keep(inner: Arc<Inner>) {
    inner.sweep().await;
    loop {
        let pause = inner.ensure().await;
        tokio::select! {
            () = inner.wake.notified() => {}
            () = sleep(pause) => {}
        }
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(test)]
mod tests {
    use super::*;

    const MAX_AGE: Duration = Duration::from_hours(4);

    fn minutes(count: i64) -> TimeDelta {
        TimeDelta::minutes(count)
    }

    #[test]
    fn a_spare_past_its_age_by_either_clock_is_too_old() {
        let four_hours = Duration::from_hours(4);

        assert_eq!(
            aged(minutes(4 * 60), four_hours, MAX_AGE),
            Some(Reason::TooOld)
        );
        // The wall clock was set back; the monotonic one still counts.
        assert_eq!(
            aged(minutes(-30), four_hours, MAX_AGE),
            Some(Reason::TooOld)
        );
    }

    #[tokio::test]
    async fn a_scratch_holding_only_an_empty_work_folder_is_unused() {
        let scratch = tempfile::tempdir().unwrap();
        assert!(is_unused(scratch.path()).await);

        std::fs::create_dir(scratch.path().join(WORK_FOLDER)).unwrap();
        assert!(is_unused(scratch.path()).await);
    }

    #[tokio::test]
    async fn a_scratch_with_anything_a_task_made_is_kept() {
        let with_file = tempfile::tempdir().unwrap();
        std::fs::create_dir(with_file.path().join(WORK_FOLDER)).unwrap();
        std::fs::write(with_file.path().join("notes.md"), "kept").unwrap();
        assert!(!is_unused(with_file.path()).await);

        let with_work = tempfile::tempdir().unwrap();
        std::fs::create_dir(with_work.path().join(WORK_FOLDER)).unwrap();
        std::fs::write(with_work.path().join(WORK_FOLDER).join("log.txt"), "").unwrap();
        assert!(!is_unused(with_work.path()).await);

        let with_other_folder = tempfile::tempdir().unwrap();
        std::fs::create_dir(with_other_folder.path().join(".cache")).unwrap();
        assert!(!is_unused(with_other_folder.path()).await);

        // A file the Task named like the work folder is the Task's.
        let with_work_file = tempfile::tempdir().unwrap();
        std::fs::write(with_work_file.path().join(WORK_FOLDER), "").unwrap();
        assert!(!is_unused(with_work_file.path()).await);
    }

    #[tokio::test]
    async fn a_missing_scratch_is_not_unused() {
        let root = tempfile::tempdir().unwrap();
        assert!(!is_unused(&root.path().join("gone")).await);
    }

    #[test]
    fn a_spare_the_machine_slept_through_is_replaced() {
        assert_eq!(
            aged(minutes(20), Duration::from_mins(5), MAX_AGE),
            Some(Reason::Slept)
        );
        assert_eq!(aged(minutes(5), Duration::from_mins(5), MAX_AGE), None);
    }
}
