//! [`ConnectorsModel`]: the Connectors and what one scope says about them,
//! as the daemon reports them (ADR 0056), for Settings' Connectors section,
//! the Automation editor, a Project's list and a Task's header. It reads
//! them when it is made, when the daemon comes back and whenever the daemon
//! says they changed. Each change goes out at once and shows until the
//! daemon's next report takes it in; a new Automation keeps its choices
//! until it is saved, then sends them all.

use std::collections::HashSet;

use concierge_client::{ConnectorChangeSpec, ConnectorScope, ConnectorsReport};
use concierge_core::{AutomationId, ConnectorSetting};
use gpui::{Context, Entity, Subscription, Task};

use crate::model::connectors::{all_said, change_subject, is_unsupported, unsaid, with_change};
use crate::state::app::{AppState, NOT_CONNECTED};
use crate::state::loading::Loading;

/// Whose say the model shows and changes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Target {
    /// A scope the daemon keeps.
    Scope(ConnectorScope),
    /// An Automation that isn't saved yet: the defaults' Connectors, with
    /// choices kept here until [`ConnectorsModel::adopt`].
    Unsaved,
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
    loading: Option<Task<()>>,
    /// The changes on their way, until they are done.
    sending: Vec<Task<()>>,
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
            load_failed: None,
            unsupported: false,
            refusal: None,
            generation: 0,
            revision: 0,
            expanded: HashSet::new(),
            loading: None,
            sending: Vec::new(),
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
        let scope = match self.target {
            Target::Scope(scope) => scope,
            Target::Unsaved => ConnectorScope::Defaults,
        };
        let covers = self.answered;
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

    /// Takes in a report read once the changes up to `covers` were
    /// answered: those it shows now, the later ones it may not.
    fn loaded(&mut self, report: ConnectorsReport, covers: u64) {
        self.report = Some(match self.target {
            Target::Scope(_) => report,
            Target::Unsaved => unsaid(report),
        });
        if matches!(self.target, Target::Scope(_)) {
            self.asked.retain(|(number, _)| *number > covers);
        }
        self.load_failed = None;
        self.unsupported = false;
    }

    /// The report with the changes it doesn't show yet folded in, once the
    /// daemon has sent one.
    pub(crate) fn shown(&self) -> Option<ConnectorsReport> {
        let defaults = self.target == Target::Scope(ConnectorScope::Defaults);
        let report = self.report.as_ref()?;
        Some(
            self.asked
                .iter()
                .fold(report.clone(), |report, (_, change)| {
                    with_change(&report, change, defaults)
                }),
        )
    }

    /// Sets the Connector called `connector`, or every one the scope doesn't
    /// name for `None`, to `setting`, or back to the default for `None`.
    pub(crate) fn set(
        &mut self,
        connector: Option<String>,
        setting: Option<ConnectorSetting>,
        cx: &mut Context<'_, Self>,
    ) {
        let change = ConnectorChangeSpec { connector, setting };
        let number = self.next_change;
        self.next_change += 1;
        self.asked.push((number, change.clone()));
        self.refusal = None;
        if let Target::Scope(scope) = self.target {
            self.send(scope, false, vec![change], number, cx);
        }
        cx.notify();
    }

    /// Sends `changes` to `scope`; `last` is the newest change they carry.
    fn send(
        &mut self,
        scope: ConnectorScope,
        replace: bool,
        changes: Vec<ConnectorChangeSpec>,
        last: u64,
        cx: &mut Context<'_, Self>,
    ) {
        let app = self.app.read(cx);
        let Some(client) = app.client().cloned() else {
            self.asked.retain(|(number, _)| *number > last);
            self.refusal = Some(NOT_CONNECTED.to_owned());
            return;
        };
        let subject = match changes.as_slice() {
            [one] => change_subject(one),
            _ => "the Connectors".to_owned(),
        };
        let sent = app
            .io()
            .run(async move { client.set_connectors(scope, replace, changes).await });
        let task = cx.spawn(async move |this, cx| {
            let sent = sent.await;
            let _gone = this.update(cx, |this, cx| {
                match sent {
                    Some(Ok(())) => {
                        this.answered = this.answered.max(last);
                        this.load(cx);
                    }
                    Some(Err(error)) => {
                        tracing::warn!(%error, "couldn't change the Connectors");
                        this.forget(last, replace);
                        this.refusal = Some(format!("Couldn't change {subject}: {error}"));
                    }
                    // The runtime stopped, as it does when the app quits.
                    None => this.forget(last, replace),
                }
                cx.notify();
            });
        });
        self.sending.retain(|task| !task.is_ready());
        self.sending.push(task);
    }

    /// Drops the change numbered `last`, or every one up to it when they went
    /// out together.
    fn forget(&mut self, last: u64, together: bool) {
        self.asked.retain(|(number, _)| {
            if together {
                *number > last
            } else {
                *number != last
            }
        });
    }

    /// Makes the choices kept for a new Automation its own, now that it is
    /// saved as `automation`, and follows it from then on.
    pub(crate) fn adopt(&mut self, automation: AutomationId, cx: &mut Context<'_, Self>) {
        if self.target != Target::Unsaved {
            return;
        }
        let scope = ConnectorScope::Automation { automation };
        self.target = Target::Scope(scope);
        let said = self
            .shown()
            .map(|shown| all_said(&shown))
            .unwrap_or_default();
        let last = self.next_change - 1;
        if said.is_empty() {
            self.asked.clear();
            self.load(cx);
        } else {
            self.send(scope, true, said, last, cx);
        }
        // The editor that showed this one makes way for the saved
        // Automation's, so the change goes on without it.
        for task in self.sending.drain(..) {
            task.detach();
        }
        cx.notify();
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

    /// Takes in a report read elsewhere, as the snapshots do.
    #[cfg(test)]
    pub(crate) fn loaded_report(&mut self, report: ConnectorsReport, cx: &mut Context<'_, Self>) {
        self.loaded(report, 0);
        cx.notify();
    }

    /// Takes in a refusal to read them, as the snapshots do.
    #[cfg(test)]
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
