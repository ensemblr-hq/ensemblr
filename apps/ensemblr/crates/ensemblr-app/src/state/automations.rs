//! One Project's automations in the app (ADR 0250), as the Machine that
//! would run them has them (ADR 0276): the list the daemon last gave, read
//! when the page opens and kept current by the summaries subscription's
//! pushes ([`AppState`]'s stores), the requests the page makes (turn on with the command as shown, turn
//! off, Run now, the latest run's log) and what they were refused for.
//! It decides nothing: the daemon owns the state, the fingerprint check and
//! every refusal, and the entity shows the reason it gives.

use std::future::Future;

use ensemblr_client::{
    AutomationFailure, AutomationList, AutomationView, Client, ClientError, Failure, RunOutcome,
};
use ensemblr_core::automation::declaration::Shown;
use ensemblr_core::{AutomationName, AutomationRunId, ProjectId};
use gpui::{App, Context, Entity, Subscription};

use crate::model::automation_machines::Runner;
use crate::model::automations::{LogState, OpenLog, with_view};
use crate::state::app::AppState;
use crate::strings::failures;

/// What the Automations section shows in a snapshot, which runs no daemon:
/// the log panel's state. The list itself comes from the store.
#[cfg(any(test, feature = "ui-snapshots"))]
#[derive(Debug, Clone, Default)]
pub(crate) struct Fixture {
    /// The open log panel, if the scene shows one.
    pub(crate) log: Option<OpenLog>,
}

#[cfg(any(test, feature = "ui-snapshots"))]
impl gpui::Global for Fixture {}

/// One Project's automations, while a section shows them.
pub(crate) struct Automations {
    app: Entity<AppState>,
    /// The Project the pane shows.
    pane: Option<ProjectId>,
    /// The Machine that would run its automations.
    runner: Option<Runner>,
    /// The Project whose automations are shown and asked about: the
    /// runner's clone while it can be read or was heard from, else the
    /// pane's own.
    project: Option<ProjectId>,
    list: Option<AutomationList>,
    /// The store's list as last adopted, so a later push is the only thing
    /// that replaces what a request's own answer put in `list`.
    adopted: Option<AutomationList>,
    /// The shown Project's active pickups on its Environment.
    at_work: usize,
    /// Requests on their way.
    pending: u32,
    /// What the last request was refused for, in words.
    failure: Option<String>,
    /// The automation whose command changed under the section: its row
    /// shows the new command and says so, until the user turns it on.
    changed: Option<AutomationName>,
    log: Option<OpenLog>,
    /// The run the panel asked for, by id, and how that run stood in the
    /// list when it asked.
    log_run: Option<(AutomationRunId, RunOutcome)>,
    /// Log requests made so far; an answer for any but the last is stale.
    log_requests: u64,
    /// The store's resubscription count as last seen.
    resubscriptions: u64,
    _store: Subscription,
}

impl Automations {
    /// `project`'s automations: the pushed list when the store has one,
    /// and the daemon's own answer to a refresh, asked at once.
    ///
    /// # Arguments
    ///
    /// * `app` - The app's state, whose store pushes arrive in.
    /// * `project` - The Project, or `None` when none is chosen.
    /// * `cx` - The entity's context.
    ///
    /// # Returns
    ///
    /// The entity's state.
    pub(crate) fn new(
        app: Entity<AppState>,
        project: Option<ProjectId>,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let store = cx.observe(&app, |this, _, cx| {
            this.follow_runner(cx);
            this.adopt_pushed(cx);
            this.count_pickups(cx);
        });
        let mut automations = Self {
            app,
            pane: project,
            runner: None,
            project,
            list: None,
            adopted: None,
            at_work: 0,
            pending: 0,
            failure: None,
            changed: None,
            log: None,
            log_run: None,
            log_requests: 0,
            resubscriptions: 0,
            _store: store,
        };
        automations.resubscriptions = automations.app.read(cx).store().resubscriptions();
        automations.aim(cx);
        automations.adopt_pushed(cx);
        automations.count_pickups(cx);
        #[cfg(any(test, feature = "ui-snapshots"))]
        if let Some(fixture) = cx.try_global::<Fixture>() {
            automations.log.clone_from(&fixture.log);
            return automations;
        }
        automations.open(cx);
        automations
    }

    /// The Project whose automations are shown.
    pub(crate) const fn project(&self) -> Option<ProjectId> {
        self.project
    }

    /// The Project the pane shows, a clone on its own Environment.
    pub(crate) const fn pane(&self) -> Option<ProjectId> {
        self.pane
    }

    /// The Machine that would run these automations.
    pub(crate) const fn runner(&self) -> Option<&Runner> {
        self.runner.as_ref()
    }

    /// Whether what is shown is the runner's own, not the pane's clone
    /// standing in for it.
    pub(crate) fn of_runner(&self, cx: &App) -> bool {
        self.project
            .zip(self.runner.as_ref())
            .is_some_and(|(shown, runner)| {
                runner.project == Some(shown)
                    || self.app.read(cx).project_key(shown).env == runner.env
            })
    }

    /// Finds the runner and the Project to show.
    fn aim(&mut self, cx: &mut Context<'_, Self>) {
        let app = self.app.read(cx);
        let runner = self.pane.map(|pane| app.automation_runner(pane));
        let there = runner.as_ref().and_then(|runner| {
            let project = runner.project?;
            let heard = app
                .store_for(runner.env)
                .is_some_and(|store| store.automations(project).is_some());
            (runner.off.is_none() || heard).then_some(project)
        });
        self.project = there.or(self.pane);
        self.runner = runner;
    }

    /// Follows the runner when the selection or a connection changes: another
    /// Project's list is shown from the start, and one that can be asked
    /// again is read.
    ///
    /// # Arguments
    ///
    /// * `cx` - The entity's context.
    fn follow_runner(&mut self, cx: &mut Context<'_, Self>) {
        let (project, runner) = (self.project, self.runner.clone());
        self.aim(cx);
        if self.project != project {
            self.list = None;
            self.adopted = None;
            self.failure = None;
            self.changed = None;
            self.close_log(cx);
            self.open(cx);
            cx.notify();
            return;
        }
        if self.runner != runner {
            let came_back = self
                .runner
                .as_ref()
                .is_some_and(|runner| runner.off.is_none())
                && runner.is_some_and(|runner| runner.off.is_some());
            if came_back {
                self.open(cx);
            }
            cx.notify();
        }
    }

    /// The automations as last heard.
    pub(crate) const fn list(&self) -> Option<&AutomationList> {
        self.list.as_ref()
    }

    /// How many of the shown Project's picked-up Sessions are at work, the
    /// count a pickup row shows.
    #[expect(dead_code, reason = "the Issue pickup rows, built next, show it")]
    pub(crate) const fn active_pickups(&self) -> usize {
        self.at_work
    }

    /// Takes the count from the Environment's Sessions, which change without
    /// a new list.
    fn count_pickups(&mut self, cx: &mut Context<'_, Self>) {
        let app = self.app.read(cx);
        let at_work = self.project.map_or(0, |project| {
            app.store_for(app.project_key(project).env)
                .map_or(0, |store| store.active_pickups(project))
        });
        if at_work != self.at_work {
            self.at_work = at_work;
            cx.notify();
        }
    }

    /// A request is on its way.
    pub(crate) const fn pending(&self) -> bool {
        self.pending > 0
    }

    /// Why the last request was refused.
    pub(crate) fn failure(&self) -> Option<&str> {
        self.failure.as_deref()
    }

    /// The automation whose command changed while the section was open.
    pub(crate) const fn changed(&self) -> Option<AutomationName> {
        self.changed
    }

    /// The open log panel.
    pub(crate) const fn log(&self) -> Option<&OpenLog> {
        self.log.as_ref()
    }

    /// Takes the list the store holds for the Project, when it is newer
    /// than the one adopted last: a push of the daemon's. When the
    /// subscription started over, the list is read again, since a push may
    /// have been missed while it was down.
    ///
    /// # Arguments
    ///
    /// * `cx` - The entity's context.
    fn adopt_pushed(&mut self, cx: &mut Context<'_, Self>) {
        let Some(project) = self.project else {
            return;
        };
        let app = self.app.read(cx);
        let pushed = app
            .store_for(app.project_key(project).env)
            .and_then(|store| store.automations(project))
            .cloned();
        let resubscriptions = app.store().resubscriptions();
        if pushed.is_some() && pushed != self.adopted {
            self.list.clone_from(&pushed);
            self.adopted = pushed;
            cx.notify();
            self.follow_latest_run(cx);
        }
        if resubscriptions != self.resubscriptions {
            self.resubscriptions = resubscriptions;
            self.adopted = None;
            self.reread(cx);
        }
    }

    /// Keeps the open log true to the list: closes it when its automation
    /// is no longer declared, and reads it again when the latest run is
    /// another run than the one asked for, or that run's outcome changed
    /// (it finished).
    ///
    /// # Arguments
    ///
    /// * `cx` - The entity's context.
    fn follow_latest_run(&mut self, cx: &mut Context<'_, Self>) {
        let (Some(open), Some(list)) = (&self.log, &self.list) else {
            return;
        };
        let automation = open.automation;
        let Some(declared) = list.automations.iter().find(|view| view.name == automation) else {
            self.close_log(cx);
            return;
        };
        let latest = declared.latest.as_ref().map(|run| (run.id, run.outcome));
        if latest != self.log_run {
            self.show_log(automation, cx);
        }
    }

    /// Brings the Project's automation checkout up to date and reads the
    /// list. Another Machine that can't be asked is left alone: its last list
    /// is shown, and the page says where it stands. A run holding the Project makes the daemon refuse the fetch:
    /// the list is then read as it stands.
    ///
    /// # Arguments
    ///
    /// * `cx` - The entity's context.
    fn open(&mut self, cx: &mut Context<'_, Self>) {
        let Some(project) = self.project else {
            return;
        };
        if self.project != self.pane && self.client(cx).is_none() {
            return;
        }
        self.run(
            move |client| async move {
                match client.refresh_automations(project).await {
                    Err(ClientError::Daemon(Failure::Automation(AutomationFailure::Busy {
                        ..
                    }))) => client.list_automations(project).await,
                    answer => answer,
                }
            },
            |this, list| this.list = Some(list),
            cx,
        );
    }

    /// Turns `automation` on with `shown`, what the row shows of it. When the
    /// declaration has changed since, the daemon refuses and the list is read
    /// again: the row then shows the new one with a notice, and the user
    /// decides again.
    ///
    /// # Arguments
    ///
    /// * `automation` - The automation to turn on.
    /// * `shown` - Its command, or marker and prompt, as the row shows it.
    /// * `cx` - The entity's context.
    pub(crate) fn enable(
        &mut self,
        automation: AutomationName,
        shown: Shown,
        cx: &mut Context<'_, Self>,
    ) {
        let Some(project) = self.project else {
            return;
        };
        self.changed = None;
        self.run(
            move |client| async move {
                match client.enable_automation(project, automation, shown).await {
                    Err(ClientError::Daemon(Failure::Automation(
                        AutomationFailure::CommandChanged { .. },
                    ))) => Ok(match client.list_automations(project).await {
                        Ok(list) => Enabled::Changed(list),
                        Err(error) => Enabled::Unread(error),
                    }),
                    answer => answer.map(|view| Enabled::On(Box::new(view))),
                }
            },
            move |this, answer| match answer {
                Enabled::On(view) => this.put(&view),
                Enabled::Changed(list) => {
                    this.list = Some(list);
                    this.changed = Some(automation);
                }
                Enabled::Unread(error) => {
                    tracing::warn!(%error, "the automation list couldn't be read after a changed command");
                    this.failure = Some(failures::of(&error));
                }
            },
            cx,
        );
    }

    /// Turns `automation` off.
    ///
    /// # Arguments
    ///
    /// * `automation` - The automation to turn off.
    /// * `cx` - The entity's context.
    pub(crate) fn disable(&mut self, automation: AutomationName, cx: &mut Context<'_, Self>) {
        if let Some(project) = self.project {
            self.changed = None;
            self.run(
                move |client| async move { client.disable_automation(project, automation).await },
                |this, view| this.put(&view),
                cx,
            );
        }
    }

    /// Runs `automation` now, then reads the list, which then shows the
    /// run. The daemon refuses an automation that is off or changed, or
    /// whose Project has a run going, and the section says why; the list
    /// is read again after a refusal too, so it shows what is true now.
    ///
    /// # Arguments
    ///
    /// * `automation` - The automation to run.
    /// * `cx` - The entity's context.
    pub(crate) fn run_now(&mut self, automation: AutomationName, cx: &mut Context<'_, Self>) {
        let Some(project) = self.project else {
            return;
        };
        self.run(
            move |client| async move {
                client.run_automation_now(project, automation).await?;
                client.list_automations(project).await
            },
            |this, list| this.list = Some(list),
            cx,
        );
    }

    /// Reads the list again.
    ///
    /// A failed read is shown and not retried: only requests the user made
    /// are followed by a read.
    ///
    /// # Arguments
    ///
    /// * `cx` - The entity's context.
    fn reread(&mut self, cx: &mut Context<'_, Self>) {
        let Some(project) = self.project else {
            return;
        };
        let failure = self.failure.take();
        self.send(
            move |client| async move { client.list_automations(project).await },
            |this, list| this.list = Some(list),
            false,
            cx,
        );
        if self.failure.is_none() {
            self.failure = failure;
        }
    }

    /// Opens the panel on `automation`'s latest run, asked for by its id,
    /// and reads its log. The reply is dropped when another request was
    /// made since.
    ///
    /// # Arguments
    ///
    /// * `automation` - The automation whose log to show.
    /// * `cx` - The entity's context.
    pub(crate) fn show_log(&mut self, automation: AutomationName, cx: &mut Context<'_, Self>) {
        let (Some(project), Some(client)) = (self.project, self.client(cx)) else {
            return;
        };
        let Some(io) = self.app.read(cx).io().cloned() else {
            return;
        };
        let latest = self
            .list
            .as_ref()
            .and_then(|list| list.automations.iter().find(|view| view.name == automation))
            .and_then(|view| view.latest.as_ref());
        let asked = latest.map(|run| run.id);
        self.log_run = latest.map(|run| (run.id, run.outcome));
        self.log = Some(OpenLog {
            automation,
            state: LogState::Loading,
        });
        self.log_requests += 1;
        let request = self.log_requests;
        cx.notify();
        let reading =
            io.run(async move { client.automation_log(project, automation, asked).await });
        cx.spawn(async move |this, cx| {
            let answer = reading.await.unwrap_or(Err(ClientError::Disconnected));
            let _gone = this.update(cx, |this, cx| {
                if this.log_requests != request {
                    return;
                }
                let state = match answer {
                    Ok(log) => LogState::Shown {
                        text: log.text,
                        truncated: log.truncated,
                    },
                    Err(error) => LogState::Failed(failures::of(&error)),
                };
                this.log = Some(OpenLog { automation, state });
                cx.notify();
            });
        })
        .detach();
    }

    /// Closes the log panel, and drops any reply still on its way.
    ///
    /// # Arguments
    ///
    /// * `cx` - The entity's context.
    pub(crate) fn close_log(&mut self, cx: &mut Context<'_, Self>) {
        self.log_requests += 1;
        self.log_run = None;
        if self.log.take().is_some() {
            cx.notify();
        }
    }

    /// Puts `view`, an automation as the daemon says it is now, in the list.
    ///
    /// # Arguments
    ///
    /// * `view` - The automation as the daemon says it is.
    fn put(&mut self, view: &AutomationView) {
        if let Some(list) = &self.list {
            self.list = Some(with_view(list, view));
        }
    }

    /// The client of the Environment that holds the Project, the one
    /// Settings edits (ADR 0189).
    ///
    /// # Arguments
    ///
    /// * `cx` - The entity's context.
    ///
    /// # Returns
    ///
    /// The client, or `None` when there is none to ask.
    fn client(&self, cx: &Context<'_, Self>) -> Option<Client> {
        let app = self.app.read(cx);
        match self.project {
            Some(project) => app.client_of_project(project),
            None => app.client(),
        }
        .cloned()
    }

    /// Runs `work` on the client on the I/O runtime; on its answer, `done`.
    /// A refusal is kept, in words, for the section to say. Nothing runs
    /// while disconnected, and the section says so.
    ///
    /// # Arguments
    ///
    /// * `work` - Builds the request from the client.
    /// * `done` - Folds the answer into the entity.
    /// * `cx` - The entity's context.
    fn run<T, F>(
        &mut self,
        work: impl FnOnce(Client) -> F,
        done: impl FnOnce(&mut Self, T) + 'static,
        cx: &mut Context<'_, Self>,
    ) where
        T: Send + 'static,
        F: Future<Output = Result<T, ClientError>> + Send + 'static,
    {
        self.send(work, done, true, cx);
    }

    /// [`Self::run`], with `recover` saying whether a refusal is followed by
    /// one read of the list.
    ///
    /// # Arguments
    ///
    /// * `work` - Builds the request from the client.
    /// * `done` - Folds the answer into the entity.
    /// * `recover` - Whether a refusal is followed by a read of the list.
    /// * `cx` - The entity's context.
    fn send<T, F>(
        &mut self,
        work: impl FnOnce(Client) -> F,
        done: impl FnOnce(&mut Self, T) + 'static,
        recover: bool,
        cx: &mut Context<'_, Self>,
    ) where
        T: Send + 'static,
        F: Future<Output = Result<T, ClientError>> + Send + 'static,
    {
        let (Some(client), Some(io)) = (self.client(cx), self.app.read(cx).io().cloned()) else {
            self.failure = Some(failures::of(&ClientError::Disconnected));
            cx.notify();
            return;
        };
        let running = io.run(work(client));
        self.pending += 1;
        self.failure = None;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let outcome = running.await.unwrap_or(Err(ClientError::Disconnected));
            let _gone = this.update(cx, |this, cx| {
                this.pending = this.pending.saturating_sub(1);
                match outcome {
                    Ok(answer) => done(this, answer),
                    Err(error) => {
                        tracing::warn!(%error, "the daemon refused an automation request");
                        this.failure = Some(failures::of(&error));
                        if recover {
                            this.reread_after_refusal(&error, cx);
                        }
                    }
                }
                cx.notify();
                this.follow_latest_run(cx);
            });
        })
        .detach();
    }

    /// Reads the list again after the daemon refused something about one
    /// of its automations, so the row shows the state the refusal was
    /// about, not the one it was pressed in.
    ///
    /// # Arguments
    ///
    /// * `error` - What the request failed with.
    /// * `cx` - The entity's context.
    fn reread_after_refusal(&mut self, error: &ClientError, cx: &mut Context<'_, Self>) {
        if matches!(error, ClientError::Daemon(Failure::Automation(_))) {
            self.reread(cx);
        }
    }
}

/// What turning an automation on came to.
enum Enabled {
    /// It is on: the automation as the daemon has it.
    On(Box<AutomationView>),
    /// The declared command changed first: the list as it stands.
    Changed(AutomationList),
    /// The declared command changed first, and reading the list failed: the
    /// failure, shown and not retried.
    Unread(ClientError),
}

#[cfg(test)]
mod tests;
