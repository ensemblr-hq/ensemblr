//! Automations: saving them, running them and keeping their Runs.
//!
//! An Automation is a saved Task definition with a Trigger. Starting one
//! of its Runs is [`Registry::start_run`]; what fires the Triggers is the
//! trigger engine's job (`engine`, ADR 0021), and it calls that. Everything
//! else here answers clients: the list, the editor and the Run history.
//! Each save tells the engine, and waits until it has taken the change in.
//!
//! A Run is a Task. Its actor knows it is one and records the Run's
//! outcome when the Task's first turn ends; [`recover_runs`] closes the
//! Runs a daemon that stopped left open.

mod busy;
mod clock;
mod engine;
mod power;
mod recovery;
mod runs;
mod schedule;
mod spec;
mod start;
mod state;
mod watch;
mod webhook;

use concierge_core::{
    AccountChoice, Automation, AutomationId, ConnectorChoices, RunMachines, Slug, TaskId, Trigger,
};
use concierge_event::{AutomationEvent, Event};
use concierge_protocol::{
    AutomationInfo, AutomationSpec, ConnectorChangeSpec, Failure, FailureKind, RunInfo,
};
use concierge_store::{MAX_PAGE, Reader, StoreError};
use uuid::Uuid;

pub use clock::{Clock, PowerEvent, SystemClock};
pub(crate) use engine::spawn as spawn_engine;
pub(crate) use recovery::recover_runs;
pub(crate) use start::StartLocks;
pub(crate) use state::TriggerBoard;
pub(crate) use webhook::WebhookListener;

use self::spec::{invalid, new_secret};
use crate::connectors;
use crate::registry::{Registry, internal};
use crate::remembered;

/// What "Run now" came to.
#[derive(Debug)]
pub(crate) enum RunNow {
    /// The Run started here.
    Started(RunInfo),
    /// This Machine isn't one of the Automation's Run machines, so each of
    /// them was asked to start a Run.
    Requested {
        /// The names of the Machines asked.
        machines: Vec<String>,
    },
}

impl Registry {
    /// Every Automation: the ones the user placed by rank, then the rest by
    /// name.
    pub(crate) async fn automations(&self) -> Result<Vec<AutomationInfo>, Failure> {
        let automations = self
            .shared
            .store
            .read(|reader| {
                reader
                    .automations()?
                    .into_iter()
                    .map(|automation| {
                        let last_run = last_run(reader, automation.id())?;
                        Ok((automation, last_run))
                    })
                    .collect::<Result<Vec<_>, StoreError>>()
            })
            .await
            .map_err(|error| internal(&error))?;
        Ok(automations
            .iter()
            .map(|(automation, last_run)| self.automation_info(automation, *last_run))
            .collect())
    }

    /// The Automation `automation`.
    pub(crate) async fn automation(&self, automation: AutomationId) -> Result<Automation, Failure> {
        self.shared
            .store
            .read(move |reader| {
                Ok(reader
                    .automations()?
                    .into_iter()
                    .find(|found| found.id() == automation))
            })
            .await
            .map_err(|error| internal(&error))?
            .ok_or_else(|| unknown_automation(automation))
    }

    /// Makes an Automation, running on this Machine unless `spec` picks its
    /// Run machines, saying
    /// what `connectors` say about Connectors, made to choices that say
    /// nothing, when given (ADR 0056). Both are written at once, before the
    /// trigger engine hears of it.
    pub(crate) async fn create_automation(
        &self,
        spec: AutomationSpec,
        connectors: Option<Vec<ConnectorChangeSpec>>,
        account: Option<AccountChoice>,
    ) -> Result<AutomationInfo, Failure> {
        let choices = connectors.map(connectors::choices_of).transpose()?;
        let id = AutomationId::from_uuid(Uuid::now_v7());
        // This Machine as the Account the Automation goes in knows it: its
        // Project's, or the one picked (ADR 0092, 0097).
        let home = match spec.project {
            Some(project) => {
                let home = self
                    .shared
                    .store
                    .home_now(&concierge_store::Thing::Project(project));
                remembered::account::refuse_other(
                    account,
                    home,
                    remembered::account::AUTOMATION_IN_PROJECT,
                )?;
                home
            }
            None => remembered::account::choose(&self.shared, account).await?,
        };
        let here = self
            .shared
            .store
            .stream_for(home)
            .unwrap_or_else(|| self.shared.store.machine());
        let automation = self
            .build_automation(id, RunMachines::one(here), spec, None)
            .await?;
        let _changing = self.automations.lock().await;
        let automation = self.with_free_slug(automation, None).await?;
        self.save_automation(&automation, choices, Some(home))
            .await?;
        tracing::info!(automation = %id, "created an Automation");
        Ok(self.automation_info(&automation, None))
    }

    /// Replaces what the user edits in `automation`. Its Runs, its Run
    /// machines unless `spec` picks others and, unless the Trigger changed
    /// kind, its webhook secret stay.
    /// With `connectors`, what it says about Connectors is replaced too, in
    /// the same write; without, it stays (ADR 0056).
    pub(crate) async fn update_automation(
        &self,
        automation: AutomationId,
        spec: AutomationSpec,
        connectors: Option<Vec<ConnectorChangeSpec>>,
    ) -> Result<AutomationInfo, Failure> {
        let choices = connectors.map(connectors::choices_of).transpose()?;
        let _changing = self.automations.lock().await;
        let current = self.automation(automation).await?;
        let updated = self
            .build_automation(automation, current.machines().clone(), spec, Some(&current))
            .await?;
        let updated = self.with_free_slug(updated, Some(&current)).await?;
        self.save_automation(&updated, choices, None).await?;
        self.described(&updated).await
    }

    /// Turns `automation` on or off. Saving it resets a schedule's
    /// checkpoint, so turning one back on doesn't catch up on the matches
    /// it missed. Turning it to what it already is changes nothing.
    pub(crate) async fn set_automation_enabled(
        &self,
        automation: AutomationId,
        enabled: bool,
    ) -> Result<AutomationInfo, Failure> {
        let _changing = self.automations.lock().await;
        let current = self.automation(automation).await?;
        if current.enabled() == enabled {
            return self.described(&current).await;
        }
        let changed = current.with_enabled(enabled);
        self.save_automation(&changed, None, None).await?;
        tracing::info!(%automation, enabled, "turned an Automation on or off");
        self.described(&changed).await
    }

    /// Deletes `automation`. Its Runs, and the Tasks they are, stay.
    pub(crate) async fn delete_automation(&self, automation: AutomationId) -> Result<(), Failure> {
        let _changing = self.automations.lock().await;
        self.automation(automation).await?;
        {
            let _starting = self.starting.lock(automation).await;
            self.shared
                .store
                .append_with_meta(
                    vec![AutomationEvent::Deleted { automation }.into()],
                    vec![engine::forget_checkpoint(automation)],
                )
                .await
                .map_err(|error| internal(&error))?;
        }
        self.shared.triggers.reload(None).await;
        tracing::info!(%automation, "deleted an Automation");
        Ok(())
    }

    /// Makes up a new secret for `automation`'s webhook. The old one stops
    /// working.
    pub(crate) async fn rotate_webhook_secret(
        &self,
        automation: AutomationId,
    ) -> Result<AutomationInfo, Failure> {
        let _changing = self.automations.lock().await;
        let current = self.automation(automation).await?;
        if !matches!(current.trigger(), Trigger::LocalWebhook(_)) {
            return Err(invalid(format!(
                "“{}” has no webhook, so it has no secret to rotate.",
                current.name()
            )));
        }
        let rotated = Automation::new(
            current.id(),
            current.name().clone(),
            current.definition().clone(),
            Trigger::LocalWebhook(new_secret()?),
            current.machines().clone(),
        )
        .with_slug(current.slug().clone())
        .with_enabled(current.enabled());
        self.save_automation(&rotated, None, None).await?;
        self.described(&rotated).await
    }

    /// The latest `limit` Runs of `automation`, newest first, deleted
    /// Automations' too.
    pub(crate) async fn automation_runs(
        &self,
        automation: AutomationId,
        limit: u32,
    ) -> Result<Vec<RunInfo>, Failure> {
        let limit = usize::try_from(limit).unwrap_or(MAX_PAGE).min(MAX_PAGE);
        let summaries = self
            .shared
            .store
            .read(move |reader| reader.run_history(automation, limit))
            .await
            .map_err(|error| internal(&error))?;
        self.run_infos(summaries).await
    }

    /// The Run that `task` is, if an Automation started it. A deleted Task
    /// still has its Run.
    pub(crate) async fn run_of_task(&self, task: TaskId) -> Result<Option<RunInfo>, Failure> {
        let summary = self
            .shared
            .store
            .read(move |reader| reader.run_summary_of_task(task))
            .await
            .map_err(|error| internal(&error))?;
        let mut infos = self.run_infos(summary.into_iter().collect()).await?;
        Ok(infos.pop())
    }

    /// Starts a Run of `automation` by hand. On a Machine that isn't one of
    /// its Run machines, it asks each of them through the Sync server
    /// instead (ADR 0078, 0092).
    pub(crate) async fn run_automation_now(
        &self,
        automation: AutomationId,
    ) -> Result<RunNow, Failure> {
        let found = self.automation(automation).await?;
        if !self.shared.store.runs_here(&found) {
            let machines = crate::sync::request_run(&self.shared, &found).await?;
            return Ok(RunNow::Requested { machines });
        }
        self.run_now(automation).await.map(RunNow::Started)
    }

    /// Starts a Run of `automation` from the terminal command.
    pub(crate) async fn trigger_automation(
        &self,
        automation: AutomationId,
    ) -> Result<RunInfo, Failure> {
        self.run_from_terminal(automation).await
    }

    /// `automation` with the slug it is saved under: `current`'s while its
    /// name makes the same one and no other Automation has it, otherwise
    /// the first free one its name makes (ADR 0045). The caller holds
    /// `automations`, so two saves can't both take one slug.
    async fn with_free_slug(
        &self,
        automation: Automation,
        current: Option<&Automation>,
    ) -> Result<Automation, Failure> {
        let id = automation.id();
        let others = self
            .shared
            .store
            .read(Reader::automations)
            .await
            .map_err(|error| internal(&error))?;
        let slug = Slug::for_name(
            automation.name().as_str(),
            current.map(|current| (current.name().as_str(), current.slug())),
            |slug| {
                others
                    .iter()
                    .any(|other| other.id() != id && other.slug() == slug)
            },
        );
        Ok(automation.with_slug(slug))
    }

    /// Saves `automation` and tells the trigger engine. A new one goes in
    /// `new_in`, or the Default Account without it, unless it is in a
    /// Project (ADR 0097). A schedule starts
    /// counting from the save: the matches before it don't fire. Any other
    /// Trigger has no checkpoint, so a stale one is removed.
    ///
    /// It waits for a Run being started, which writes the checkpoint too,
    /// so that Run can't put an older one back on top of this one. The
    /// clock is read once it holds the lock: a Run whose checkpoint landed
    /// first was then fired before the save.
    async fn save_automation(
        &self,
        automation: &Automation,
        connectors: Option<ConnectorChoices>,
        new_in: Option<AccountChoice>,
    ) -> Result<(), Failure> {
        let says_connectors = connectors.is_some();
        // What it says about Connectors replaces what a `SetConnectors` on
        // it may be reading and changing right now; taken first, as `set`
        // takes it, so the two locks are always taken in the same order.
        let _writing = if says_connectors {
            Some(self.shared.connectors.lock().await)
        } else {
            None
        };
        {
            let _starting = self.starting.lock(automation.id()).await;
            // Its Project, checked again where no deletion can slip in.
            // Taken after `starting`, the order a Run's start takes them
            // in: the other order deadlocks with a Run that waits for it
            // behind a Project's deletion.
            let _alive = self.shared.project_deletions.read().await;
            if let Some(project) = automation.definition().project() {
                self.project(project).await?;
            }
            let now = self.shared.clock.now();
            let checkpoint = match automation.trigger() {
                Trigger::Schedule(_) => engine::checkpoint(automation.id(), now),
                _ => engine::forget_checkpoint(automation.id()),
            };
            // A save also makes now the latest time seen, so a time seen
            // after a one-off jump of the clock stops holding the schedules
            // back (ADR 0021).
            let seen = (
                engine::CLOCK_KEY.to_owned(),
                clock::to_millis(now).to_string(),
            );
            let meta = vec![checkpoint, seen];
            let mut events: Vec<Event> = vec![AutomationEvent::Saved(automation.clone()).into()];
            // In the same write, so no Run can start with the Automation
            // and without what it says about Connectors.
            if let Some(choices) = connectors {
                events.push(
                    AutomationEvent::ConnectorsChanged {
                        automation: automation.id(),
                        choices,
                    }
                    .into(),
                );
            }
            // A new one goes in `new_in`, or its Project's Account
            // (ADR 0097); a saved one stays where it is.
            let thing = concierge_store::Thing::Automation(automation.id());
            let saved = self
                .shared
                .store
                .read(move |reader| reader.home(&thing))
                .await
                .map_err(|error| internal(&error))?;
            let appended = if saved.is_some() {
                self.shared.store.append_with_meta(events, meta).await
            } else {
                let account = match new_in {
                    Some(account) => account,
                    None => remembered::account::default_account(&self.shared).await?,
                };
                self.shared.store.append_in(account, events, meta).await
            };
            appended.map_err(|error| internal(&error))?;
        }
        if says_connectors {
            self.shared.publish_connectors();
        }
        self.shared.triggers.reload(Some(automation.id())).await;
        Ok(())
    }

    /// `automation` as a client sees it, with its latest Run.
    async fn described(&self, automation: &Automation) -> Result<AutomationInfo, Failure> {
        let id = automation.id();
        let last = self
            .shared
            .store
            .read(move |reader| last_run(reader, id))
            .await
            .map_err(|error| internal(&error))?;
        Ok(self.automation_info(automation, last))
    }
}

/// When the latest Run of `automation` started, in milliseconds since the
/// Unix epoch.
fn last_run(reader: &Reader, automation: AutomationId) -> Result<Option<u64>, StoreError> {
    Ok(reader
        .run_history(automation, 1)?
        .first()
        .map(|summary| summary.started.wall_millis()))
}

pub(crate) fn unknown_automation(automation: AutomationId) -> Failure {
    Failure::new(
        FailureKind::UnknownAutomation,
        format!("There's no Automation {automation}."),
    )
}
