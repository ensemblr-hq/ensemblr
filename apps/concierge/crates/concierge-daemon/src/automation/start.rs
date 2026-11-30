//! Starting a Run: the one place an Automation's Task comes from.
//!
//! The trigger engine calls [`Registry::start_run`] with
//! `RunCause::Trigger(kind)` when a Trigger fires; "Run now" and the
//! terminal command arrive through [`Registry::run_automation_now`] and
//! [`Registry::trigger_automation`].

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

use concierge_core::{
    AccountChoice, Automation, AutomationId, Run, RunCause, RunId, RunIds, RunOutcome, SessionId,
    TaskId, TriggerKind,
};
use concierge_event::AutomationEvent;
use concierge_protocol::{Failure, FailureKind, RunInfo};
use concierge_store::{RunSummary, Thing};
use uuid::Uuid;

use super::engine::is_newer_checkpoint;
use super::spec::invalid;
use crate::admission::Refusal;
use crate::registry::{Beginning, Registry, internal};
use crate::remembered;

/// One lock per Automation, held while a Run of it starts, a checkpoint of
/// it is written, or it is saved or deleted. Starting a Run takes seconds
/// (the Harness spawns), so one lock for all would make every other
/// Automation, and a webhook's answer, wait behind it.
#[derive(Debug, Default)]
pub(crate) struct StartLocks {
    locks: Mutex<HashMap<AutomationId, Arc<tokio::sync::Mutex<()>>>>,
}

impl StartLocks {
    /// Waits for `automation`'s lock. Entries are never removed: dropping
    /// one while a caller waits on it would let a second caller in.
    pub(crate) async fn lock(&self, automation: AutomationId) -> tokio::sync::OwnedMutexGuard<()> {
        let lock = {
            let mut locks = self.locks.lock().unwrap_or_else(PoisonError::into_inner);
            Arc::clone(locks.entry(automation).or_default())
        };
        lock.lock_owned().await
    }
}

/// What came of asking for a Run.
#[derive(Debug)]
pub(crate) enum RunStart {
    /// The Run started. Its Task has the prompt.
    Started(RunInfo),
    /// A Trigger fired while the Automation's previous Run was still at
    /// work, so no Run started.
    Skipped,
}

/// Whether a Run failed at admission or after work was admitted.
#[derive(Debug, thiserror::Error)]
pub(super) enum StartFailure {
    #[error("Run admission refused: {0:?}")]
    Admission(Refusal),
    #[error(transparent)]
    Run(#[from] Failure),
}

impl Registry {
    /// Starts a Run of `automation` for `cause`, with its Task set up from
    /// the Automation as it is now. `meta` is written in the same
    /// transaction that records the Run, so the trigger engine's
    /// checkpoint can never say a Trigger fired without a Run to show for
    /// it. A schedule checkpoint older than the stored one, such as a save
    /// made while the Run was starting, isn't written.
    ///
    /// A Trigger of the engine (a schedule, a watched Folder, the webhook,
    /// login or wake) that fires while the previous Run of the Automation
    /// is busy (working, or waiting for the user) is skipped and logged: the engine
    /// should still advance its checkpoint. "Run now" and the terminal
    /// command always start. No Trigger starts a Run of an Automation
    /// turned off; "Run now" does.
    ///
    /// The Access level isn't checked against the sandbox here: a Run that
    /// can't start shows it as its Task's status and in the Run's outcome.
    ///
    /// # Errors
    ///
    /// [`FailureKind::UnknownAutomation`] for an Automation that isn't
    /// there, [`FailureKind::InvalidRequest`] for a Trigger of an Automation
    /// turned off, a Trigger kind the Automation no longer has or an
    /// Automation that doesn't run on this Machine, and the store's or the
    /// Task's failure otherwise.
    pub(crate) async fn start_run(
        &self,
        automation: AutomationId,
        cause: RunCause,
        meta: Vec<(String, String)>,
    ) -> Result<RunStart, Failure> {
        self.try_start_run(automation, cause, meta)
            .await
            .map_err(|failure| match failure {
                StartFailure::Admission(refusal) => refusal.into(),
                StartFailure::Run(failure) => failure,
            })
    }

    /// Starts a Run of `automation` for `cause`, writing `meta` with the Run.
    /// Holds admission until the Task has its prompt and works (ADR 0025).
    /// Returns the Run or `Skipped` if a save has already advanced the
    /// schedule (ADR 0021). Admission refusals leave checkpoints untouched.
    pub(super) async fn try_start_run(
        &self,
        automation: AutomationId,
        cause: RunCause,
        meta: Vec<(String, String)>,
    ) -> Result<RunStart, StartFailure> {
        let _starting = self.starting.lock(automation).await;
        let _admitted = self.shared.try_admit().map_err(StartFailure::Admission)?;
        let automation = self.automation(automation).await?;
        if let RunCause::Trigger(kind) = cause {
            if !automation.enabled() {
                return Err(StartFailure::Run(invalid(format!(
                    "“{}” is disabled, so its Trigger starts no Runs until it is enabled \
                     again.",
                    automation.name()
                ))));
            }
            if automation.trigger().kind() != kind {
                return Err(StartFailure::Run(invalid(format!(
                    "“{}” no longer starts from {}.",
                    automation.name(),
                    trigger_words(kind)
                ))));
            }
            if kind != TriggerKind::TerminalCommand
                && let Some(running) = self.running_task(automation.id()).await?
            {
                tracing::info!(
                    automation = %automation.id(),
                    task = %running,
                    "skipped a Trigger: the previous Run is still at work"
                );
                return Ok(RunStart::Skipped);
            }
        }
        let offered = meta.len();
        let meta = self.newer_than_stored(meta).await?;
        if cause == RunCause::Trigger(TriggerKind::Schedule) && meta.len() < offered {
            tracing::info!(
                automation = %automation.id(),
                "a save overtook a schedule's fire, so it starts no Run"
            );
            return Ok(RunStart::Skipped);
        }
        self.begin_run(&automation, cause, meta, None)
            .await
            .map(RunStart::Started)
            .map_err(StartFailure::Run)
    }

    /// Starts the Run another Machine asked for through `account`'s Sync
    /// server, as "Run now" does, once: `receipt` is written with the Run,
    /// and a request whose receipt is stored already starts nothing and
    /// answers `None`. The receipt and the Automation's Account are both
    /// checked holding the Automation's `starting` lock, so a second delivery of the request, or
    /// a move of the Automation to another Account, can't come between the
    /// check and the Run (ADR 0078, 0097).
    ///
    /// # Errors
    ///
    /// As [`Registry::start_run`] for "Run now", and
    /// [`FailureKind::InvalidRequest`] when the Automation no longer lives in
    /// `account`.
    pub(crate) async fn start_requested_run(
        &self,
        automation: AutomationId,
        receipt: String,
        account: AccountChoice,
    ) -> Result<Option<RunInfo>, Failure> {
        let _starting = self.starting.lock(automation).await;
        let stored = self
            .shared
            .store
            .meta(&receipt)
            .await
            .map_err(|error| internal(&error))?;
        if stored.is_some() {
            return Ok(None);
        }
        let _admitted = self.shared.admit()?;
        let automation = self.automation(automation).await?;
        self.begin_run(
            &automation,
            RunCause::RunNow,
            vec![(receipt, "1".to_owned())],
            Some(account),
        )
        .await
        .map(Some)
    }

    /// Sets `meta` in the store on its own, for a checkpoint with no Run.
    /// With `only_newer`, a schedule checkpoint older than the stored one is
    /// dropped. It waits for a Run of that Automation being started and a save of it, which write
    /// checkpoints too, so none of them lands on top of a newer one. The
    /// wait is on `automation`'s lock only.
    pub(super) async fn record_checkpoints(
        &self,
        automation: AutomationId,
        meta: Vec<(String, String)>,
        only_newer: bool,
    ) -> Result<(), Failure> {
        let _starting = self.starting.lock(automation).await;
        let meta = if only_newer {
            self.newer_than_stored(meta).await?
        } else {
            meta
        };
        self.shared
            .store
            .append_with_meta(Vec::new(), meta)
            .await
            .map(drop)
            .map_err(|error| internal(&error))
    }

    /// `meta` without the schedule checkpoints the store has a newer one
    /// of. Call it holding the Automation's `starting` lock, which every
    /// writer of its checkpoint holds.
    async fn newer_than_stored(
        &self,
        meta: Vec<(String, String)>,
    ) -> Result<Vec<(String, String)>, Failure> {
        let mut kept = Vec::with_capacity(meta.len());
        for (key, value) in meta {
            let stored = self
                .shared
                .store
                .meta(&key)
                .await
                .map_err(|error| internal(&error))?;
            if is_newer_checkpoint(&key, &value, stored.as_deref()) {
                kept.push((key, value));
            } else {
                tracing::debug!(%key, "left a schedule checkpoint alone: the stored one is newer");
            }
        }
        Ok(kept)
    }

    /// "Run now": starts a Run whatever the Trigger is.
    pub(super) async fn run_now(&self, automation: AutomationId) -> Result<RunInfo, Failure> {
        match self
            .start_run(automation, RunCause::RunNow, Vec::new())
            .await?
        {
            RunStart::Started(run) => Ok(run),
            RunStart::Skipped => Err(Failure::new(
                FailureKind::Internal,
                "A Run started by hand was skipped.",
            )),
        }
    }

    /// The terminal command, `concierge run`: starts a Run of an Automation
    /// whose Trigger is the terminal command, and refuses any other.
    pub(super) async fn run_from_terminal(
        &self,
        automation: AutomationId,
    ) -> Result<RunInfo, Failure> {
        let found = self.automation(automation).await?;
        let kind = found.trigger().kind();
        if kind != TriggerKind::TerminalCommand {
            return Err(invalid(format!(
                "“{}” starts from {}, not from a terminal command. Use Run now \
                 (`concierge automation run-now`) to start it by hand.",
                found.name(),
                trigger_words(kind)
            )));
        }
        match self
            .start_run(automation, RunCause::Trigger(kind), Vec::new())
            .await?
        {
            RunStart::Started(run) => Ok(run),
            RunStart::Skipped => Err(Failure::new(
                FailureKind::Internal,
                "A Run started from the terminal was skipped.",
            )),
        }
    }

    /// The Task of the newest Run of the Automation that this Machine
    /// started, if it is still at work. Another Run machine's Runs don't
    /// hold this one's Trigger: each fires on its own (ADR 0092).
    async fn running_task(&self, automation: AutomationId) -> Result<Option<TaskId>, Failure> {
        let machine = self.shared.store.stream_of(&Thing::Automation(automation));
        let newest = self
            .shared
            .store
            .read(move |reader| reader.newest_run_on(automation, machine))
            .await
            .map_err(|error| internal(&error))?;
        Ok(newest
            .map(Run::task)
            .filter(|task| self.shared.status(*task).is_busy()))
    }

    /// Records the Run and its Task, starts the Task's actor and gives it
    /// the prompt. With `expected`, only while the Automation lives in that
    /// Account, read where the Run takes its Account from.
    async fn begin_run(
        &self,
        automation: &Automation,
        cause: RunCause,
        meta: Vec<(String, String)>,
        expected: Option<AccountChoice>,
    ) -> Result<RunInfo, Failure> {
        let ids = RunIds {
            run: RunId::from_uuid(Uuid::now_v7()),
            task: TaskId::from_uuid(Uuid::now_v7()),
            session: SessionId::from_uuid(Uuid::new_v4()),
            harness: remembered::default_harness(&self.shared).await?,
        };
        // The Automation's Run machines name the stream of its Account
        // (ADR 0092, 0097).
        let thing = Thing::Automation(automation.id());
        let home = self.shared.store.home_now(&thing);
        if expected.is_some_and(|expected| expected != home) {
            return Err(invalid(format!(
                "“{}” has moved to another Account since the Run was asked for.",
                automation.name()
            )));
        }
        let machine = self.shared.store.stream_of(&thing);
        let started = match cause {
            RunCause::RunNow => automation.run_now(machine, ids),
            RunCause::Trigger(_) => automation.fire(machine, ids),
        };
        let (run, task) = started.map_err(|_| {
            invalid(format!(
                "“{}” doesn't run on this Machine.",
                automation.name()
            ))
        })?;
        let beginning = Beginning {
            events: vec![AutomationEvent::RunStarted(run).into()],
            meta,
            run: Some(run.id()),
            account: Some(home),
        };
        let (_info, handle, recorded) = self.start_task(task, beginning).await?;
        self.shared
            .triggers
            .run_started(automation.id(), run.task());
        let at = recorded
            .iter()
            .find(|recorded| {
                matches!(
                    recorded.event,
                    concierge_event::Event::Automation(AutomationEvent::RunStarted(_))
                )
            })
            .map(|recorded| recorded.at)
            .ok_or_else(|| Failure::new(FailureKind::Internal, "The new Run wasn't saved."))?;
        if let Err(failure) = handle
            .send(
                automation.definition().prompt().to_owned(),
                Vec::new(),
                true,
            )
            .reply()
            .await
        {
            tracing::error!(run = %run.id(), %failure, "a Run's Task didn't take its prompt");
            self.shared
                .store
                .append(vec![
                    AutomationEvent::RunEnded {
                        run: run.id(),
                        outcome: RunOutcome::Failed,
                    }
                    .into(),
                ])
                .await
                .map_err(|error| internal(&error))?;
            return Err(failure);
        }
        tracing::info!(run = %run.id(), task = %run.task(), automation = %automation.id(), ?cause, "started a Run");
        let summary = RunSummary {
            run,
            started: at,
            outcome: None,
            task_deleted: false,
        };
        let mut infos = self.run_infos(vec![summary]).await?;
        infos
            .pop()
            .ok_or_else(|| Failure::new(FailureKind::Internal, "The new Run went missing."))
    }
}

/// What a kind of Trigger is called in a sentence.
const fn trigger_words(kind: TriggerKind) -> &'static str {
    match kind {
        TriggerKind::Schedule => "a schedule",
        TriggerKind::WatchedFolder => "a watched Folder",
        TriggerKind::LocalWebhook => "a webhook",
        TriggerKind::LoginOrWake => "login or wake",
        TriggerKind::TerminalCommand => "a terminal command",
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use concierge_core::{AccessLevel, ApprovalMode, TriggerKind};
    use concierge_protocol::{AutomationSpec, TaskInfo, TaskStatus, TriggerSpec};
    use tempfile::TempDir;

    use super::*;
    use crate::automation::RunNow;
    use crate::layout::Layout;
    use crate::notify::SilentNotifier;
    use crate::registry::Shared;
    use crate::store::StoreHandle;
    use crate::task::Sandboxing;

    /// A registry with no `claude`: every Run's Task fails to start, so
    /// the tests say what its status is.
    struct Fixture {
        _directory: TempDir,
        registry: Registry,
        _store: std::thread::JoinHandle<()>,
    }

    fn fixture() -> Fixture {
        let directory = tempfile::tempdir().unwrap();
        let (store, thread) = StoreHandle::open(&directory.path().join("concierge.db")).unwrap();
        let sandboxing = Sandboxing {
            sandbox: Err(ensemblr_sandbox::Unavailable {
                reason: "none in this test".to_owned(),
                fix: String::new(),
            }),
            settings: None,
            socket_directory: directory.path().to_owned(),
        };
        let shared = Shared::new(
            store,
            None,
            Layout::new(directory.path().to_owned(), directory.path().to_owned()),
            Arc::new(SilentNotifier),
            sandboxing,
            47831,
            Arc::new(crate::automation::SystemClock),
        );
        Fixture {
            _directory: directory,
            registry: Registry::new(shared),
            _store: thread,
        }
    }

    async fn automation(registry: &Registry, trigger: TriggerSpec) -> AutomationId {
        let spec = AutomationSpec {
            name: "Receipts".to_owned(),
            prompt: "Sort the new receipts".to_owned(),
            project: None,
            folders: Vec::new(),
            read_only: Vec::new(),
            access: AccessLevel::FullAccess,
            grants: Vec::new(),
            approval_mode: ApprovalMode::Auto,
            trigger,
            machines: None,
        };
        registry
            .create_automation(spec, None, None)
            .await
            .unwrap()
            .id
    }

    fn started(start: RunStart) -> RunInfo {
        match start {
            RunStart::Started(run) => run,
            RunStart::Skipped => panic!("expected the Run to start"),
        }
    }

    /// Makes the registry believe the Task is at work.
    fn work_on(registry: &Registry, run: &RunInfo, status: TaskStatus) {
        registry.shared.publish(&TaskInfo {
            id: run.task,
            title: None,
            archived: false,
            pinned: None,
            place: 0,
            project: None,
            folders: Vec::new(),
            read_only: Vec::new(),
            places: Vec::new(),
            access: AccessLevel::FullAccess,
            grants: Vec::new(),
            approval_mode: ApprovalMode::Auto,
            model: None,
            thinking_level: None,
            harness: concierge_core::Harness::ClaudeCode,
            harness_missing: false,
            can_change_harness: false,
            status,
            created: 0,
            last_activity: 0,
            account: AccountChoice::ThisMachineOnly,
            can_change_account: false,
            ensemblr_projects: Vec::new(),
        });
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_trigger_firing_while_the_previous_run_works_is_skipped() {
        let fixture = fixture();
        let registry = &fixture.registry;
        let id = automation(registry, TriggerSpec::LoginOrWake).await;
        let first = started(
            registry
                .start_run(id, RunCause::Trigger(TriggerKind::LoginOrWake), Vec::new())
                .await
                .unwrap(),
        );

        for busy in [
            TaskStatus::Working,
            TaskStatus::AwaitingApproval,
            TaskStatus::AwaitingAnswer,
        ] {
            work_on(registry, &first, busy);
            let again = registry
                .start_run(id, RunCause::Trigger(TriggerKind::LoginOrWake), Vec::new())
                .await
                .unwrap();
            assert!(matches!(again, RunStart::Skipped));
        }

        assert_eq!(registry.automation_runs(id, 10).await.unwrap().len(), 1);
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_trigger_fires_again_once_the_previous_run_is_no_longer_at_work() {
        let fixture = fixture();
        let registry = &fixture.registry;
        let id = automation(registry, TriggerSpec::LoginOrWake).await;
        let cause = RunCause::Trigger(TriggerKind::LoginOrWake);
        let first = started(registry.start_run(id, cause, Vec::new()).await.unwrap());
        work_on(registry, &first, TaskStatus::Idle);

        let second = started(registry.start_run(id, cause, Vec::new()).await.unwrap());

        assert_ne!(first.id, second.id);
        assert_eq!(registry.automation_runs(id, 10).await.unwrap().len(), 2);
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn run_now_and_the_terminal_command_start_while_the_previous_run_works() {
        let fixture = fixture();
        let registry = &fixture.registry;
        let id = automation(registry, TriggerSpec::TerminalCommand).await;
        let first = started(
            registry
                .start_run(id, RunCause::RunNow, Vec::new())
                .await
                .unwrap(),
        );
        work_on(registry, &first, TaskStatus::Working);

        let RunNow::Started(now) = registry.run_automation_now(id).await.unwrap() else {
            panic!("this Machine is its Run machine, so the Run starts here");
        };
        work_on(registry, &now, TaskStatus::Working);
        let typed = registry.trigger_automation(id).await.unwrap();

        assert_eq!(registry.automation_runs(id, 10).await.unwrap().len(), 3);
        assert_ne!(now.task, typed.task);
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_schedule_checkpoint_waits_for_update_admission() {
        let fixture = fixture();
        let registry = &fixture.registry;
        let id = automation(
            registry,
            TriggerSpec::Schedule {
                cron: "0 9 * * *".to_owned(),
            },
        )
        .await;
        let fired = chrono::Utc::now() + chrono::Duration::hours(1);
        let (key, value) = super::super::engine::checkpoint(id, fired);
        let before = registry.shared.store.meta(&key).await.unwrap();
        let meta = vec![(key.clone(), value.clone())];
        let cause = RunCause::Trigger(TriggerKind::Schedule);
        let reservation = registry
            .shared
            .admissions
            .reserve_update(false, || 0, || false)
            .unwrap();

        assert!(matches!(
            registry.try_start_run(id, cause, meta.clone()).await,
            Err(StartFailure::Admission(Refusal::Updating))
        ));
        assert_eq!(registry.shared.store.meta(&key).await.unwrap(), before);
        assert_eq!(
            registry.automation_runs(id, 10).await.unwrap(),
            Vec::<RunInfo>::new()
        );

        let (_stop, stopping) = tokio::sync::watch::channel(false);
        let worker = &registry.shared.updates.worker;
        let enabled = worker.snapshot().automatic_updates;
        let retry = super::super::engine::start_when_admitted(
            registry,
            id,
            TriggerKind::Schedule,
            meta,
            stopping,
        );
        let reopen = async {
            assert_eq!(registry.shared.store.meta(&key).await.unwrap(), before);
            reservation.finish(false);
            worker.set_enabled(!enabled);
        };
        tokio::time::timeout(std::time::Duration::from_secs(5), async {
            tokio::join!(biased; retry, reopen);
        })
        .await
        .unwrap();
        assert_eq!(registry.shared.store.meta(&key).await.unwrap(), Some(value));
        assert_eq!(registry.automation_runs(id, 10).await.unwrap().len(), 1);
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_schedule_fire_a_save_overtook_starts_no_run() {
        let fixture = fixture();
        let registry = &fixture.registry;
        let id = automation(
            registry,
            TriggerSpec::Schedule {
                cron: "0 9 * * *".to_owned(),
            },
        )
        .await;
        let fired = chrono::Utc::now();
        let saved = fired + chrono::Duration::hours(1);
        registry
            .shared
            .store
            .append_with_meta(
                Vec::new(),
                vec![super::super::engine::checkpoint(id, saved)],
            )
            .await
            .unwrap();

        let start = registry
            .start_run(
                id,
                RunCause::Trigger(TriggerKind::Schedule),
                vec![super::super::engine::checkpoint(id, fired)],
            )
            .await
            .unwrap();

        assert!(matches!(start, RunStart::Skipped));
        assert_eq!(registry.automation_runs(id, 10).await.unwrap(), []);
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_trigger_the_automation_no_longer_has_is_refused() {
        let fixture = fixture();
        let registry = &fixture.registry;
        let id = automation(registry, TriggerSpec::LoginOrWake).await;

        let error = registry
            .start_run(id, RunCause::Trigger(TriggerKind::Schedule), Vec::new())
            .await
            .unwrap_err();

        assert_eq!(error.kind, FailureKind::InvalidRequest);
        assert_eq!(registry.automation_runs(id, 10).await.unwrap(), []);
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_run_request_delivered_again_after_its_run_started_starts_no_second_run() {
        let fixture = fixture();
        let registry = &fixture.registry;
        let id = automation(registry, TriggerSpec::LoginOrWake).await;
        let here = AccountChoice::ThisMachineOnly;
        let receipt = || "run-request:1".to_owned();

        let first = registry
            .start_requested_run(id, receipt(), here)
            .await
            .unwrap();
        let again = registry
            .start_requested_run(id, receipt(), here)
            .await
            .unwrap();

        assert!(first.is_some());
        assert!(again.is_none());
        assert_eq!(registry.automation_runs(id, 10).await.unwrap().len(), 1);
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_run_request_for_an_automation_now_in_another_account_is_refused() {
        let fixture = fixture();
        let registry = &fixture.registry;
        let id = automation(registry, TriggerSpec::LoginOrWake).await;
        let elsewhere =
            AccountChoice::Account(concierge_core::AccountId::from_uuid(Uuid::from_u128(7)));

        let error = registry
            .start_requested_run(id, "run-request:2".to_owned(), elsewhere)
            .await
            .unwrap_err();

        assert_eq!(error.kind, FailureKind::InvalidRequest);
        assert_eq!(registry.automation_runs(id, 10).await.unwrap(), []);
        assert_eq!(
            registry.shared.store.meta("run-request:2").await.unwrap(),
            None
        );
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_checkpoint_is_written_with_the_run_and_with_a_skipped_trigger() {
        let fixture = fixture();
        let registry = &fixture.registry;
        let id = automation(registry, TriggerSpec::LoginOrWake).await;
        let cause = RunCause::Trigger(TriggerKind::LoginOrWake);
        let checkpoint = |slot: &str| vec![("checkpoint".to_owned(), slot.to_owned())];

        let first = started(
            registry
                .start_run(id, cause, checkpoint("slot-1"))
                .await
                .unwrap(),
        );
        assert_eq!(
            registry
                .shared
                .store
                .meta("checkpoint")
                .await
                .unwrap()
                .as_deref(),
            Some("slot-1")
        );
        work_on(registry, &first, TaskStatus::Working);
        let skipped = registry
            .start_run(id, cause, checkpoint("slot-2"))
            .await
            .unwrap();

        assert!(matches!(skipped, RunStart::Skipped));
        // A skipped Trigger writes nothing itself: the engine advances its
        // own checkpoint, and says so with `append_with_meta`.
        assert_eq!(
            registry
                .shared
                .store
                .meta("checkpoint")
                .await
                .unwrap()
                .as_deref(),
            Some("slot-1")
        );
    }
}
