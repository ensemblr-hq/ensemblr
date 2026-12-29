//! One Project's automations in the app (ADR 0250), as the Machine that
//! would run them has them (ADR 0276): the list the daemon last gave, read
//! when the page opens and kept current by the summaries subscription's
//! pushes ([`AppState`]'s stores), the requests the page makes (turn on with the command as shown, turn
//! off, Run now, the latest run's log) and what they were refused for.
//! It decides nothing: the daemon owns the state, the fingerprint check and
//! every refusal, and the entity shows the reason it gives.

use std::collections::BTreeSet;

use ensemblr_client::{AutomationList, PickupRepository, RunOutcome, WorkspaceSummary};
use ensemblr_core::fleet::automations::Held;
use ensemblr_core::{AutomationName, AutomationRunId, ProjectId, WorkspaceId};
use gpui::{App, Context, Entity, Subscription};

use crate::model::automation_machines::Runner;
use crate::model::automations::OpenLog;
use crate::model::workspaces::Store;
use crate::state::app::AppState;

mod log;
mod requests;
mod runs;

pub(crate) use runs::{RunsList, RunsState};

/// What the Automations section shows in a snapshot, which runs no daemon:
/// the log panel's state. The list itself comes from the store.
#[cfg(any(test, feature = "ui-snapshots"))]
#[derive(Debug, Clone, Default)]
pub(crate) struct Fixture {
    /// The open log panel, if the scene shows one.
    pub(crate) log: Option<OpenLog>,
    /// The runs the dialog of a scene lists.
    pub(crate) runs: Option<RunsList>,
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
    /// The store's list as last seen, so a later push is the only thing
    /// that replaces what a request's own answer put in `list`.
    adopted: Option<AutomationList>,
    /// Pushed lists adopted so far; a request's answer is older than any
    /// adopted since it was sent.
    pushes: u64,
    /// The shown Project's active pickups on its Environment.
    at_work: usize,
    /// Which runner and Project the page shows, counted up each time either
    /// changes, so an answer asked of an earlier one is known and dropped.
    generation: u64,
    /// The generation of every request on its way.
    in_flight: Vec<u64>,
    /// What the last request was refused for, in words.
    failure: Option<String>,
    /// The automations whose command, or marker and prompt, changed under
    /// the section: their rows show the new text and the page says so, until
    /// the user turns that one on or off, or it is turned on elsewhere with
    /// that text.
    changed: BTreeSet<AutomationName>,
    log: Option<OpenLog>,
    /// The run the panel asked for, by id, and how that run stood in the
    /// list when it asked.
    log_run: Option<(AutomationRunId, RunOutcome)>,
    /// Log requests made so far; an answer for any but the last is stale.
    log_requests: u64,
    /// The earlier run the log panel shows; `None` while it shows the latest.
    log_of: Option<AutomationRunId>,
    /// The runs dialog's list, while it is open.
    runs: Option<RunsList>,
    /// The latest run as it stood when the list was read.
    runs_latest: Option<(AutomationRunId, RunOutcome)>,
    /// List requests made so far; an answer for any but the last is stale.
    run_requests: u64,
    /// The store's resubscription count as last seen.
    resubscriptions: u64,
    _store: Subscription,
}

impl Automations {
    /// `project`'s automations: the pushed list when the store has one,
    /// and the daemon's own answer to a refresh, asked at once. It looks at
    /// the app again only when [`AppState::automations_stamp`] has moved, so
    /// a streamed line costs it nothing.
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
        let mut seen = app.read(cx).automations_stamp();
        let store = cx.observe(&app, move |this, app, cx| {
            let stamp = app.read(cx).automations_stamp();
            if stamp == seen {
                return;
            }
            seen = stamp;
            let read = this.follow_runner(cx);
            this.adopt_pushed(cx);
            if read {
                this.open(cx);
            }
            this.count_pickups(cx);
        });
        let mut automations = Self {
            app,
            pane: project,
            runner: None,
            project,
            list: None,
            adopted: None,
            pushes: 0,
            at_work: 0,
            generation: 0,
            in_flight: Vec::new(),
            failure: None,
            changed: BTreeSet::new(),
            log: None,
            log_run: None,
            log_requests: 0,
            log_of: None,
            runs: None,
            runs_latest: None,
            run_requests: 0,
            resubscriptions: 0,
            _store: store,
        };
        automations.aim(cx);
        automations.resubscriptions = automations.resubscriptions_now(cx);
        automations.adopt_pushed(cx);
        automations.count_pickups(cx);
        #[cfg(any(test, feature = "ui-snapshots"))]
        if let Some(fixture) = cx.try_global::<Fixture>() {
            automations.log.clone_from(&fixture.log);
            automations.runs.clone_from(&fixture.runs);
            return automations;
        }
        automations.open(cx);
        automations
    }

    /// The Project whose list is shown.
    pub(crate) const fn project(&self) -> Option<ProjectId> {
        self.project
    }

    /// The Workspace `id` as the Environment that holds the shown Project
    /// last heard of it, which it keeps while that Environment is away.
    ///
    /// # Arguments
    ///
    /// * `id` - The Workspace.
    /// * `cx` - The app's context.
    ///
    /// # Returns
    ///
    /// Its summary; `None` when that Environment has none.
    pub(crate) fn workspace<'a>(
        &self,
        id: WorkspaceId,
        cx: &'a App,
    ) -> Option<&'a WorkspaceSummary> {
        let app = self.app.read(cx);
        app.store_for(app.project_key(self.project?).env)?
            .workspace(id)
    }

    /// The Machine that would run these automations. A clone the pane's own
    /// Environment can't read looks like one without a remote, so when the list
    /// shown is that Environment's and says so, it is the one held and named.
    pub(crate) fn runner(&self, cx: &App) -> Option<Runner> {
        let told = self.runner.clone()?;
        let Some(list) = self
            .list
            .as_ref()
            .filter(|list| list.repository_unreadable && Some(list.project) == self.pane)
        else {
            return Some(told);
        };
        let app = self.app.read(cx);
        let env = app.project_key(list.project).env;
        let mut machines = app.automation_machines(Some(list.project)).into_iter();
        let name = machines.find(|machine| machine.env == env)?.name;
        Some(Runner {
            env,
            name,
            held: Some(Held::RepositoryUnreadable),
            ..told
        })
    }

    /// Whether what is shown is the runner's own, not the pane's clone
    /// standing in for it.
    pub(crate) fn of_runner(&self, cx: &App) -> bool {
        self.project
            .zip(self.runner(cx))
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

    /// Follows the runner when the selection or a connection changes. A new
    /// runner or Project starts a new generation. An open runs dialog keeps
    /// its automation: its list is read again for another Project, and when
    /// the runner is back.
    ///
    /// # Arguments
    ///
    /// * `cx` - The entity's context.
    ///
    /// # Returns
    ///
    /// Whether the list is to be read: another Project is shown, the runner
    /// can be asked again, or a new generation left no list behind.
    fn follow_runner(&mut self, cx: &mut Context<'_, Self>) -> bool {
        let (project, runner) = (self.project, self.runner.clone());
        self.aim(cx);
        let moved = self.project != project
            || self.runner.as_ref().map(|runner| runner.env)
                != runner.as_ref().map(|runner| runner.env);
        if moved {
            self.generation += 1;
        }
        if self.project != project {
            self.resubscriptions = self.resubscriptions_now(cx);
            self.list = None;
            self.adopted = None;
            self.failure = None;
            self.changed.clear();
            let asked = self.runs.as_ref().map(|open| open.automation);
            self.close_log(cx);
            self.close_runs(cx);
            if let Some(automation) = asked {
                self.show_runs(automation, cx);
            }
            cx.notify();
            return true;
        }
        if self.runner != runner {
            let came_back = self
                .runner
                .as_ref()
                .is_some_and(|runner| runner.off.is_none())
                && runner.is_some_and(|runner| runner.off.is_some());
            if came_back && let Some(automation) = self.runs.as_ref().map(|open| open.automation) {
                self.show_runs(automation, cx);
            }
            cx.notify();
            return came_back || (moved && self.list.is_none());
        }
        false
    }

    /// The automations as last heard.
    pub(crate) const fn list(&self) -> Option<&AutomationList> {
        self.list.as_ref()
    }

    /// How many of the shown Project's picked-up Sessions are at work, the
    /// count a pickup row shows.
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

    /// Whether every request made has had its answer, dropped or not.
    #[cfg(test)]
    pub(crate) fn settled(&self) -> bool {
        self.in_flight.is_empty()
    }

    /// A request of what the page shows now is on its way.
    pub(crate) fn pending(&self) -> bool {
        self.in_flight.contains(&self.generation)
    }

    /// Why the last request was refused.
    pub(crate) fn failure(&self) -> Option<&str> {
        self.failure.as_deref()
    }

    /// The automations whose command, or marker and prompt, changed while
    /// the section was open.
    pub(crate) fn changed(&self) -> impl Iterator<Item = AutomationName> + '_ {
        self.changed.iter().copied()
    }

    /// The open log panel.
    pub(crate) const fn log(&self) -> Option<&OpenLog> {
        self.log.as_ref()
    }

    /// How often the subscription that brings the shown Project's list has
    /// started over: its own Environment's, which another Environment coming,
    /// going or starting over leaves alone.
    ///
    /// # Arguments
    ///
    /// * `cx` - The app's context.
    ///
    /// # Returns
    ///
    /// That count, or the one last seen while the Environment has no Store.
    fn resubscriptions_now(&self, cx: &App) -> u64 {
        let app = self.app.read(cx);
        self.project
            .and_then(|project| app.store_for(app.project_key(project).env))
            .map_or(self.resubscriptions, Store::resubscriptions)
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
        let resubscriptions = self.resubscriptions_now(cx);
        if pushed != self.adopted {
            self.adopted.clone_from(&pushed);
            if let Some(list) = pushed {
                self.adopt(list);
                self.pushes += 1;
                cx.notify();
                self.follow_latest_run(cx);
                self.follow_runs(cx);
            }
        }
        if resubscriptions != self.resubscriptions {
            self.resubscriptions = resubscriptions;
            self.reread(cx);
        }
    }

    /// Shows `list`, a newer word on the same Project, notes each automation
    /// whose shown text it changes, or whose Issue links or repository while it
    /// is off, and drops the note of one it turns on. A repository has changed
    /// only when both lists read one, none included: one not worked out yet or
    /// unknown says nothing about it.
    ///
    /// # Arguments
    ///
    /// * `list` - The Project's automations as last heard.
    fn adopt(&mut self, list: AutomationList) {
        for view in &list.automations {
            let Some((was, before)) = self.list.as_ref().and_then(|was| {
                let mut views = was.automations.iter();
                let before = views.find(|before| before.name == view.name)?;
                Some((was, before))
            }) else {
                continue;
            };
            let shown = list.shown_of(&view.action);
            let other_text = list.shown_of(&before.action) != shown;
            let read = |list: &AutomationList| {
                matches!(list.repository, Some(PickupRepository::Read { .. }))
            };
            let then = if read(was) && read(&list) { was } else { &list };
            let was_shown = before.action.shown(was.links_shown, then.repository_name());
            let other_scope = was_shown != shown;
            if other_text || (other_scope && !view.state.runs()) {
                self.changed.insert(view.name);
            } else if !before.state.runs() && view.state.runs() {
                self.changed.remove(&view.name);
            }
        }
        self.changed
            .retain(|name| list.automations.iter().any(|view| view.name == *name));
        self.list = Some(list);
    }
}

#[cfg(test)]
mod tests;
