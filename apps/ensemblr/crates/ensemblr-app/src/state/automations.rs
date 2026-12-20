//! One Project's automations in the app (ADR 0250): the list the daemon
//! last gave, read when the Automations section opens and kept current by
//! the summaries subscription's pushes ([`AppState`]'s store), the
//! requests the section makes (turn on with the command as shown, turn
//! off, Run now, the latest run's log) and what they were refused for.
//! It decides nothing: the daemon owns the state, the fingerprint check and
//! every refusal, and the entity shows the reason it gives.

use std::future::Future;

use ensemblr_client::{
    AutomationFailure, AutomationList, AutomationView, Client, ClientError, Failure,
};
use ensemblr_core::{AutomationName, AutomationRunId, ProjectId};
use gpui::{Context, Entity, Subscription};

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
    project: Option<ProjectId>,
    list: Option<AutomationList>,
    /// The store's list as last adopted, so a later push is the only thing
    /// that replaces what a request's own answer put in `list`.
    adopted: Option<AutomationList>,
    /// Requests on their way.
    pending: u32,
    /// What the last request was refused for, in words.
    failure: Option<String>,
    /// The automation whose command changed under the section: its row
    /// shows the new command and says so, until the user turns it on.
    changed: Option<AutomationName>,
    log: Option<OpenLog>,
    /// The run whose log the panel shows, once it has answered.
    log_run: Option<AutomationRunId>,
    /// Log requests made so far; an answer for any but the last is stale.
    log_requests: u64,
    /// The store's resubscription count as last seen.
    resubscriptions: u64,
    _store: Subscription,
}

impl Automations {
    /// `project`'s automations: the pushed list when the store has one,
    /// and the daemon's own answer to a refresh, asked at once.
    pub(crate) fn new(
        app: Entity<AppState>,
        project: Option<ProjectId>,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let store = cx.observe(&app, |this, _, cx| this.adopt_pushed(cx));
        let mut automations = Self {
            app,
            project,
            list: None,
            adopted: None,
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
        automations.adopt_pushed(cx);
        #[cfg(any(test, feature = "ui-snapshots"))]
        if let Some(fixture) = cx.try_global::<Fixture>() {
            automations.log.clone_from(&fixture.log);
            return automations;
        }
        automations.open(cx);
        automations
    }

    /// The Project.
    pub(crate) const fn project(&self) -> Option<ProjectId> {
        self.project
    }

    /// The automations as last heard.
    pub(crate) const fn list(&self) -> Option<&AutomationList> {
        self.list.as_ref()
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
        let store = self.app.read(cx).store();
        let pushed = store.automations(project).cloned();
        let resubscriptions = store.resubscriptions();
        if pushed.is_some() && pushed != self.adopted {
            self.list.clone_from(&pushed);
            self.adopted = pushed;
            cx.notify();
            self.follow_latest_run(cx);
        }
        if resubscriptions != self.resubscriptions {
            self.resubscriptions = resubscriptions;
            self.reread(cx);
        }
    }

    /// Reloads the open log when its automation's latest run is another run
    /// than the one the panel shows.
    ///
    /// # Arguments
    ///
    /// * `cx` - The entity's context.
    fn follow_latest_run(&mut self, cx: &mut Context<'_, Self>) {
        let (Some(open), Some(shown)) = (&self.log, self.log_run) else {
            return;
        };
        let automation = open.automation;
        let latest = self
            .list
            .as_ref()
            .and_then(|list| list.automations.iter().find(|view| view.name == automation))
            .and_then(|view| view.latest.as_ref())
            .map(|run| run.id);
        if latest.is_some_and(|id| id != shown) {
            self.show_log(automation, cx);
        }
    }

    /// Brings the Project's automation checkout up to date and reads the
    /// list. A run holding the Project makes the daemon refuse the fetch:
    /// the list is then read as it stands.
    fn open(&mut self, cx: &mut Context<'_, Self>) {
        let Some(project) = self.project else {
            return;
        };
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

    /// Turns `automation` on with `command`, the command as the row shows
    /// it. When the declared command has changed since, the daemon refuses
    /// and the list is read again: the row then shows the new command with
    /// a notice, and the user decides again.
    pub(crate) fn enable(
        &mut self,
        automation: AutomationName,
        command: String,
        cx: &mut Context<'_, Self>,
    ) {
        let Some(project) = self.project else {
            return;
        };
        self.changed = None;
        self.run(
            move |client| async move {
                match client.enable_automation(project, automation, command).await {
                    Err(ClientError::Daemon(Failure::Automation(
                        AutomationFailure::CommandChanged { .. },
                    ))) => client.list_automations(project).await.map(Enabled::Changed),
                    answer => answer.map(|view| Enabled::On(Box::new(view))),
                }
            },
            move |this, answer| match answer {
                Enabled::On(view) => this.put(&view),
                Enabled::Changed(list) => {
                    this.list = Some(list);
                    this.changed = Some(automation);
                }
            },
            cx,
        );
    }

    /// Turns `automation` off.
    pub(crate) fn disable(&mut self, automation: AutomationName, cx: &mut Context<'_, Self>) {
        let Some(project) = self.project else {
            return;
        };
        self.changed = None;
        self.run(
            move |client| async move { client.disable_automation(project, automation).await },
            |this, view| this.put(&view),
            cx,
        );
    }

    /// Runs `automation` now, then reads the list, which then shows the
    /// run. The daemon refuses an automation that is off or changed, or
    /// whose Project has a run going, and the section says why; the list
    /// is read again after a refusal too, so it shows what is true now.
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

    /// Opens the panel on `automation`'s latest run and reads its log.
    pub(crate) fn show_log(&mut self, automation: AutomationName, cx: &mut Context<'_, Self>) {
        let (Some(project), Some(client)) = (self.project, self.client(cx)) else {
            return;
        };
        let Some(io) = self.app.read(cx).io().cloned() else {
            return;
        };
        self.log = Some(OpenLog {
            automation,
            state: LogState::Loading,
        });
        self.log_run = None;
        self.log_requests += 1;
        let request = self.log_requests;
        cx.notify();
        let reading = io.run(async move { client.automation_log(project, automation, None).await });
        cx.spawn(async move |this, cx| {
            let answer = reading.await.unwrap_or(Err(ClientError::Disconnected));
            let _gone = this.update(cx, |this, cx| {
                if this.log_requests != request {
                    return;
                }
                let state = match answer {
                    Ok(log) => {
                        this.log_run = Some(log.run.id);
                        LogState::Shown {
                            text: log.text,
                            truncated: log.truncated,
                        }
                    }
                    Err(error) => LogState::Failed(failures::of(&error)),
                };
                this.log = Some(OpenLog { automation, state });
                cx.notify();
                this.follow_latest_run(cx);
            });
        })
        .detach();
    }

    /// Closes the log panel.
    pub(crate) fn close_log(&mut self, cx: &mut Context<'_, Self>) {
        self.log_requests += 1;
        self.log_run = None;
        if self.log.take().is_some() {
            cx.notify();
        }
    }

    /// Puts `view`, an automation as the daemon says it is now, in the list.
    fn put(&mut self, view: &AutomationView) {
        if let Some(list) = &self.list {
            self.list = Some(with_view(list, view));
        }
    }

    /// The client of the Environment that holds the Project, the one
    /// Settings edits (ADR 0189).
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
}

#[cfg(test)]
mod tests;
