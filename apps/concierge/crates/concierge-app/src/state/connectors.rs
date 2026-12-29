//! [`ConnectorsModel`]: the Connectors and what one scope says about them,
//! as the daemon reports them (ADR 0056), for Settings' Connectors section,
//! the Automation editor, a Project's list and a Task's header. It reads
//! them when it is made, when the daemon comes back and whenever the daemon
//! says they changed. Each change shows at once and stays until the
//! daemon's next report takes it in. Changes go out one request at a time,
//! so the daemon, which runs requests side by side, makes them in the order
//! they were made; the ones made while a request is out go together in the
//! next. A new Automation keeps its choices until it is saved with them.
//! The defaults' model also picks the Bridge Task (ADR 0124), the same
//! way: the pick shows at once and goes out one request at a time.

use std::collections::HashSet;

use concierge_client::{ConnectorChangeSpec, ConnectorScope, ConnectorsReport};
use concierge_core::{AutomationId, ConnectorSetting, ProjectId, TaskId};
use gpui::{App, Context, Entity, Subscription, Task};

use crate::model::connectors::ensemblr::{BRIDGE_REFUSED, without_hidden};
use crate::model::connectors::{all_said, change_subject, is_unsupported, unsaid, with_change};
use crate::model::grants::HELD_BACK;
use crate::model::status::Connection;
use crate::state::app::{AppState, NOT_CONNECTED, failed};
use crate::state::loading::Loading;
use crate::words::{tr, tr_with};

/// Whose say the model shows and changes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Target {
    /// A scope the daemon keeps.
    Scope(ConnectorScope),
    /// An Automation that isn't saved yet, in `project` if it has one: the
    /// Connectors as that Project's Tasks get them, or as the defaults give
    /// them, with choices kept here until [`ConnectorsModel::saved`].
    Unsaved { project: Option<ProjectId> },
}

impl Target {
    /// The scope whose report the model shows.
    const fn read_from(self) -> ConnectorScope {
        match self {
            Self::Scope(scope) => scope,
            Self::Unsaved {
                project: Some(project),
            } => ConnectorScope::Project { project },
            Self::Unsaved { project: None } => ConnectorScope::Defaults,
        }
    }
}

/// The Connectors and what one scope says about them.
pub(crate) struct ConnectorsModel {
    app: Entity<AppState>,
    target: Target,
    /// What the daemon last reported.
    report: Option<ConnectorsReport>,
    /// The changes the daemon's reports don't show yet, by when they were
    /// made, in order.
    asked: Vec<(u64, ConnectorChangeSpec)>,
    /// The number the next change gets.
    next_change: u64,
    /// Every change up to this one was answered.
    answered: u64,
    /// Every change up to this one went out, or was dropped.
    sent: u64,
    /// The Bridge Task last picked, with its number among the changes,
    /// until a report shows it.
    bridge_pick: Option<(u64, Option<TaskId>)>,
    /// Every pick up to this one was answered.
    bridge_answered: u64,
    /// Every pick up to this one went out.
    bridge_sent: u64,
    /// The request out with a pick, until the daemon answers it.
    bridge_sending: Option<Task<()>>,
    /// Why the Connectors couldn't be read.
    load_failed: Option<String>,
    /// The daemon doesn't know Connectors yet.
    unsupported: bool,
    /// Why the daemon refused the last change.
    refusal: Option<String>,
    /// The connection the report was read on.
    generation: u64,
    /// The daemon's count of changes to the Connectors, when they were read.
    revision: u64,
    /// The Connectors whose tools show, by name.
    expanded: HashSet<String>,
    /// The Connectors whose technical details show, by name: how they
    /// start and their tools' own names.
    technical: HashSet<String>,
    loading: Option<Task<()>>,
    /// The request out with changes, until the daemon answers it.
    sending: Option<Task<()>>,
    _subscriptions: Vec<Subscription>,
}

impl ConnectorsModel {
    /// Reads the Connectors now, and again whenever the daemon comes back or
    /// says they changed.
    pub(crate) fn new(app: Entity<AppState>, target: Target, cx: &mut Context<'_, Self>) -> Self {
        let subscriptions = vec![cx.observe(&app, |this, app, cx| {
            let app = app.read(cx);
            if app.generation() != this.generation || app.connectors_revision() != this.revision {
                this.load(cx);
            }
        })];
        let mut this = Self {
            app,
            target,
            report: None,
            asked: Vec::new(),
            next_change: 1,
            answered: 0,
            sent: 0,
            bridge_pick: None,
            bridge_answered: 0,
            bridge_sent: 0,
            bridge_sending: None,
            load_failed: None,
            unsupported: false,
            refusal: None,
            generation: 0,
            revision: 0,
            expanded: HashSet::new(),
            technical: HashSet::new(),
            loading: None,
            sending: None,
            _subscriptions: subscriptions,
        };
        this.load(cx);
        this
    }

    /// Asks the daemon for the Connectors. What shows stays until they
    /// arrive.
    pub(crate) fn load(&mut self, cx: &mut Context<'_, Self>) {
        let app = self.app.read(cx);
        self.generation = app.generation();
        self.revision = app.connectors_revision();
        let Some(client) = app.client().cloned() else {
            return;
        };
        let scope = self.target.read_from();
        let covers = (self.answered, self.bridge_answered);
        let read = app.io().run(async move { client.connectors(scope).await });
        self.loading = Some(cx.spawn(async move |this, cx| {
            let Some(read) = read.await else {
                return;
            };
            let _gone = this.update(cx, |this, cx| {
                this.loading = None;
                match read {
                    Ok(report) => this.loaded(report, covers),
                    Err(error) => {
                        tracing::warn!(%error, "couldn't read the Connectors");
                        this.unsupported = is_unsupported(&error);
                        this.load_failed = Some(error.to_string());
                    }
                }
                cx.notify();
            });
        }));
    }

    /// Takes in a report read once the changes and the Bridge Task picks up
    /// to `covers` were answered: those it shows now, the later ones it may
    /// not.
    fn loaded(&mut self, report: ConnectorsReport, (covers, picks): (u64, u64)) {
        self.report = Some(match self.target {
            Target::Scope(_) => report,
            Target::Unsaved { .. } => unsaid(report),
        });
        if matches!(self.target, Target::Scope(_)) {
            self.asked.retain(|(number, _)| *number > covers);
        }
        if self.bridge_pick.is_some_and(|(number, _)| number <= picks) {
            self.bridge_pick = None;
        }
        self.load_failed = None;
        self.unsupported = false;
    }

    /// The report with the changes it doesn't show yet folded in, once the
    /// daemon has sent one.
    pub(crate) fn shown(&self) -> Option<ConnectorsReport> {
        let defaults = self.target == Target::Scope(ConnectorScope::Defaults);
        let report = self.report.as_ref()?;
        let mut shown = self
            .asked
            .iter()
            .fold(report.clone(), |report, (_, change)| {
                with_change(&report, change, defaults)
            });
        if let (Some((_, task)), Some(bridge)) = (self.bridge_pick, shown.ensemblr.as_mut()) {
            bridge.task_off = bridge.task_off && bridge.task == task;
            bridge.task = task;
        }
        Some(without_hidden(shown))
    }

    /// Makes `task` the Bridge Task, or sets none for `None`.
    pub(crate) fn set_bridge_task(&mut self, task: Option<TaskId>, cx: &mut Context<'_, Self>) {
        if self.is_held_back(cx) {
            self.refusal = Some(HELD_BACK.to_string());
            cx.notify();
            return;
        }
        let number = self.next_change;
        self.next_change += 1;
        self.bridge_pick = Some((number, task));
        self.refusal = None;
        self.send_pick(cx);
        cx.notify();
    }

    /// Sends the last pick, unless it went out already or another is out:
    /// that one's answer sends it.
    fn send_pick(&mut self, cx: &mut Context<'_, Self>) {
        let Some((number, task)) = self.bridge_pick else {
            return;
        };
        if self.bridge_sending.is_some() || number <= self.bridge_sent {
            return;
        }
        self.bridge_sent = number;
        let app = self.app.read(cx);
        let Some(client) = app.client().cloned() else {
            self.bridge_pick = None;
            self.refusal = Some(NOT_CONNECTED.to_string());
            return;
        };
        let sent = app
            .io()
            .run(async move { client.set_ensemblr_task(task).await });
        self.bridge_sending = Some(cx.spawn(async move |this, cx| {
            let sent = sent.await;
            let _gone = this.update(cx, |this, cx| {
                this.bridge_sending = None;
                match sent {
                    Some(Ok(())) => {
                        this.bridge_answered = number;
                        this.load(cx);
                    }
                    Some(Err(error)) => {
                        tracing::warn!(%error, "couldn't change the Bridge Task");
                        if this.drop_pick(number) {
                            this.refusal = Some(failed(&BRIDGE_REFUSED, &error));
                        }
                    }
                    // The runtime stopped, as it does when the app quits.
                    None => {
                        this.drop_pick(number);
                    }
                }
                this.send_pick(cx);
                cx.notify();
            });
        }));
    }

    /// Drops the pick numbered `number`, which didn't take, unless a later
    /// one replaced it.
    fn drop_pick(&mut self, number: u64) -> bool {
        let dropped = self.bridge_pick.is_some_and(|(pick, _)| pick == number);
        if dropped {
            self.bridge_pick = None;
        }
        dropped
    }

    /// Sets the Connector called `connector`, or every one the scope doesn't
    /// name for `None`, to `setting`, or back to the default for `None`.
    pub(crate) fn set(
        &mut self,
        connector: Option<String>,
        setting: Option<ConnectorSetting>,
        cx: &mut Context<'_, Self>,
    ) {
        if self.restart_pauses_automation(cx) {
            return;
        }
        if self.is_held_back(cx) {
            self.refusal = Some(HELD_BACK.to_string());
            cx.notify();
            return;
        }
        let number = self.next_change;
        self.next_change += 1;
        self.asked
            .push((number, ConnectorChangeSpec { connector, setting }));
        self.refusal = None;
        self.send_next(cx);
        cx.notify();
    }

    /// Sends every change that hasn't gone out, in one request, unless one
    /// is out already: its answer sends the rest.
    fn send_next(&mut self, cx: &mut Context<'_, Self>) {
        let Target::Scope(scope) = self.target else {
            return;
        };
        if self.sending.is_some() {
            return;
        }
        let after = self.sent;
        let changes: Vec<ConnectorChangeSpec> = self
            .asked
            .iter()
            .filter(|(number, _)| *number > after)
            .map(|(_, change)| change.clone())
            .collect();
        let Some(last) = self.asked.last().map(|(number, _)| *number) else {
            return;
        };
        if changes.is_empty() {
            return;
        }
        self.sent = last;
        let app = self.app.read(cx);
        let Some(client) = app.client().cloned() else {
            self.drop_changes(after, last);
            self.refusal = Some(NOT_CONNECTED.to_string());
            return;
        };
        let subject = match changes.as_slice() {
            [one] => change_subject(one),
            _ => tr("app-the-connectors").to_owned(),
        };
        let sent = app
            .io()
            .run(async move { client.set_connectors(scope, false, changes).await });
        self.sending = Some(cx.spawn(async move |this, cx| {
            let sent = sent.await;
            let _gone = this.update(cx, |this, cx| {
                this.sending = None;
                match sent {
                    Some(Ok(())) => {
                        this.answered = last;
                        this.load(cx);
                    }
                    Some(Err(error)) => {
                        tracing::warn!(%error, "couldn't change the Connectors");
                        this.drop_changes(after, last);
                        this.refusal = Some(tr_with(
                            "app-couldnt-change-connectors",
                            &[
                                ("subject", subject.into()),
                                ("error", error.to_string().into()),
                            ],
                        ));
                    }
                    // The runtime stopped, as it does when the app quits.
                    None => this.drop_changes(after, last),
                }
                this.send_next(cx);
                cx.notify();
            });
        }));
    }

    /// Drops the changes numbered after `after` up to `last`, which went out
    /// together and didn't take.
    fn drop_changes(&mut self, after: u64, last: u64) {
        self.asked
            .retain(|(number, _)| *number <= after || *number > last);
    }

    /// What a new Automation is saved with: everything its list says, as
    /// changes to choices that say nothing, and the number of the last
    /// change they carry. `None` while the Connectors couldn't be read, so
    /// the list says nothing the user chose.
    pub(crate) fn choices(&self) -> Option<(Vec<ConnectorChangeSpec>, u64)> {
        let shown = self.shown()?;
        Some((all_said(&shown), self.next_change - 1))
    }

    /// Follows the new Automation now that it is saved as `automation` with
    /// the changes up to `through`. The ones made since go out to it, and
    /// those saved keep showing until a report read from here takes them in.
    /// `cx` sends and redraws.
    pub(crate) fn saved(
        &mut self,
        automation: AutomationId,
        through: u64,
        cx: &mut Context<'_, Self>,
    ) {
        if !matches!(self.target, Target::Unsaved { .. }) {
            return;
        }
        self.target = Target::Scope(ConnectorScope::Automation { automation });
        self.answered = through;
        self.sent = through;
        self.load(cx);
        self.send_next(cx);
        cx.notify();
    }

    /// Whether the user chose something for an Automation that isn't saved
    /// yet, which goes out with its first Save. A saved scope's choices go
    /// out at once, so there is nothing to save.
    pub(crate) fn has_unsaved_choices(&self) -> bool {
        matches!(self.target, Target::Unsaved { .. }) && !self.asked.is_empty()
    }

    /// Bases an unsaved Automation's list on `project`'s Connectors, or the
    /// defaults' for `None`. What the user chose stays.
    pub(crate) fn set_unsaved_project(
        &mut self,
        project: Option<ProjectId>,
        cx: &mut Context<'_, Self>,
    ) {
        match self.target {
            Target::Unsaved { project: shown } if shown != project => {
                self.target = Target::Unsaved { project };
                self.load(cx);
                cx.notify();
            }
            Target::Unsaved { .. } | Target::Scope(_) => {}
        }
    }

    /// Shows or hides the tools of the Connector called `name`.
    pub(crate) fn toggle(&mut self, name: &str, cx: &mut Context<'_, Self>) {
        if !self.expanded.remove(name) {
            self.expanded.insert(name.to_owned());
        }
        cx.notify();
    }

    /// Whether the tools of the Connector called `name` show.
    pub(crate) fn is_expanded(&self, name: &str) -> bool {
        self.expanded.contains(name)
    }

    /// Shows or hides the technical details of the Connector called
    /// `name`.
    pub(crate) fn toggle_technical(&mut self, name: &str, cx: &mut Context<'_, Self>) {
        if !self.technical.remove(name) {
            self.technical.insert(name.to_owned());
        }
        cx.notify();
    }

    /// Whether the technical details of the Connector called `name` show.
    pub(crate) fn shows_technical(&self, name: &str) -> bool {
        self.technical.contains(name)
    }

    /// Takes in a report read elsewhere, as the snapshots do.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) fn loaded_report(&mut self, report: ConnectorsReport, cx: &mut Context<'_, Self>) {
        self.loaded(report, (0, 0));
        cx.notify();
    }

    /// Takes in a refusal to read them, as the snapshots do.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) fn load_refused(
        &mut self,
        error: &concierge_client::ClientError,
        cx: &mut Context<'_, Self>,
    ) {
        self.unsupported = is_unsupported(error);
        self.load_failed = Some(error.to_string());
        cx.notify();
    }

    pub(crate) const fn app(&self) -> &Entity<AppState> {
        &self.app
    }

    #[cfg(test)]
    pub(crate) const fn target(&self) -> Target {
        self.target
    }

    pub(crate) fn refusal(&self) -> Option<&str> {
        self.refusal.as_deref()
    }

    /// Whether the daemon doesn't know Connectors yet.
    pub(crate) const fn is_unsupported(&self) -> bool {
        self.unsupported
    }

    /// Whether a Computer use session holds every change back (ADR 0056).
    pub(crate) fn is_held_back(&self, cx: &App) -> bool {
        self.app.read(cx).new_work_held_back()
    }

    /// Whether the list takes no changes now: a Computer use session holds
    /// them back, or the daemon a saved scope's change would go to isn't
    /// there.
    pub(crate) fn is_locked(&self, cx: &App) -> bool {
        let offline = matches!(self.target, Target::Scope(_))
            && *self.app.read(cx).connection() != Connection::Ready;
        offline || self.is_held_back(cx) || self.restart_pauses_automation(cx)
    }

    /// Whether these choices belong to an Automation paused for restart.
    fn restart_pauses_automation(&self, cx: &App) -> bool {
        matches!(
            self.target,
            Target::Unsaved { .. } | Target::Scope(ConnectorScope::Automation { .. })
        ) && self.app.read(cx).update_restart_locked(cx)
    }

    /// Whether a read of the Connectors is on its way.
    #[cfg(test)]
    pub(crate) const fn is_loading(&self) -> bool {
        self.loading.is_some()
    }

    /// Whether a change waits for the daemon.
    #[cfg(test)]
    pub(crate) fn is_saving(&self) -> bool {
        matches!(self.target, Target::Scope(_)) && !self.asked.is_empty()
    }
}

impl Loading for ConnectorsModel {
    fn app(&self) -> &Entity<AppState> {
        &self.app
    }

    fn load_failed(&self) -> Option<&str> {
        self.load_failed.as_deref()
    }

    fn load(&mut self, cx: &mut Context<'_, Self>) {
        Self::load(self, cx);
    }
}

#[cfg(test)]
mod tests;
