//! [`EnsemblrLinksModel`]: the Ensemblr Projects a Concierge Project or Task
//! links, for the Project screen's section and the Task's Connectors panel.
//! The links come from the app's lists; Ensemblr's own Projects are read
//! from the daemon while the Ensemblr Bridge runs, as the defaults' report
//! says. A check or an uncheck shows at once and sends the owner's whole
//! list, one request at a time, the last one made winning.

use concierge_client::{ConnectorScope, EnsemblrProjectInfo, EnsemblrState};
use concierge_core::{ProjectId, TaskId};
use gpui::{App, AppContext as _, Context, Entity, Subscription, Task};

use crate::model::connectors::ensemblr::links::{
    COULDNT_READ, LinkRow, REFUSED, link_rows, toggled, unavailable_line,
};
use crate::model::grants::HELD_BACK;
use crate::model::status::Connection;
use crate::state::app::{AppState, NOT_CONNECTED, failed};
use crate::state::connectors::{ConnectorsModel, Target};
use crate::words::tr_with;

/// Whose links the model shows and changes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Owner {
    /// A Project's, for every Task in it.
    Project(ProjectId),
    /// A Task's own, beside its Project's.
    Task(TaskId),
}

/// Where this Machine's Ensemblr Projects are.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Listing {
    /// Ensemblr isn't running, so they aren't read.
    Unread,
    /// They are on their way.
    Reading,
    /// They were read.
    Read,
    /// They couldn't be read, and why.
    Failed(String),
}

/// The links, and the Ensemblr Projects to pick from.
pub(crate) struct EnsemblrLinksModel {
    app: Entity<AppState>,
    owner: Owner,
    /// The defaults' Connectors, whose report says how the Bridge is.
    bridge: Entity<ConnectorsModel>,
    /// This Machine's Ensemblr Projects, once read.
    listed: Option<Vec<EnsemblrProjectInfo>>,
    listing: Listing,
    /// The owner's links as last checked here, until the app's list says
    /// the same.
    pending: Option<Vec<EnsemblrProjectInfo>>,
    /// The list last sent.
    sent: Option<Vec<EnsemblrProjectInfo>>,
    /// Why the daemon refused the last change.
    refusal: Option<String>,
    reading: Option<Task<()>>,
    sending: Option<Task<()>>,
    _subscriptions: Vec<Subscription>,
}

impl EnsemblrLinksModel {
    /// Returns a model that follows `owner`'s links in `app`, and reads
    /// Ensemblr's Projects whenever the Bridge starts running. `cx` observes
    /// and reads.
    pub(crate) fn new(app: Entity<AppState>, owner: Owner, cx: &mut Context<'_, Self>) -> Self {
        let target = Target::Scope(ConnectorScope::Defaults);
        let bridge = cx.new(|cx| ConnectorsModel::new(app.clone(), target, cx));
        let subscriptions = vec![
            cx.observe(&bridge, |this, _, cx| {
                this.follow_state(cx);
                cx.notify();
            }),
            cx.observe(&app, |this, _, cx| {
                this.drop_settled(cx);
                cx.notify();
            }),
        ];
        let mut this = Self {
            app,
            owner,
            bridge,
            listed: None,
            listing: Listing::Unread,
            pending: None,
            sent: None,
            refusal: None,
            reading: None,
            sending: None,
            _subscriptions: subscriptions,
        };
        this.follow_state(cx);
        this
    }

    /// How the Bridge is, once the defaults' report said; `None` while it
    /// hasn't, or while the app shows no part of the Bridge.
    pub(crate) fn state(&self, cx: &App) -> Option<EnsemblrState> {
        Some(self.bridge.read(cx).shown()?.ensemblr?.state)
    }

    /// Whether, by the report `cx` reads, Ensemblr is waiting for the user to
    /// confirm something this Task asked for while the daemon is there to say so.
    /// `false` for a Project's picker.
    pub(crate) fn is_confirming(&self, cx: &App) -> bool {
        let Owner::Task(task) = self.owner else {
            return false;
        };
        *self.app.read(cx).connection() == Connection::Ready
            && self
                .bridge
                .read(cx)
                .shown()
                .and_then(|report| report.ensemblr)
                .is_some_and(|bridge| bridge.confirming_tasks.contains(&task))
    }

    /// Whether the picker shows nothing: Ensemblr was never run here, or
    /// its state isn't known yet.
    pub(crate) fn is_hidden(&self, cx: &App) -> bool {
        self.state(cx).is_none()
    }

    /// Why no new link can be picked now, or `None` while Ensemblr runs.
    pub(crate) fn unavailable(&self, cx: &App) -> Option<String> {
        unavailable_line(&self.state(cx)?)
    }

    pub(crate) const fn listing(&self) -> &Listing {
        &self.listing
    }

    pub(crate) fn refusal(&self) -> Option<&str> {
        self.refusal.as_deref()
    }

    pub(crate) const fn owner(&self) -> Owner {
        self.owner
    }

    /// Reads Ensemblr's Projects when the Bridge has just started running,
    /// and forgets them when it stopped.
    fn follow_state(&mut self, cx: &mut Context<'_, Self>) {
        let running = self.state(cx) == Some(EnsemblrState::Running);
        match (running, &self.listing) {
            (true, Listing::Unread) => self.read_listed(cx),
            (false, Listing::Unread) | (true, _) => {}
            (false, _) => {
                self.listing = Listing::Unread;
                self.listed = None;
                self.reading = None;
            }
        }
    }

    /// Asks the daemon for Ensemblr's Projects, as Try again does. Ensemblr's
    /// Projects are read when the Bridge starts running and again when the
    /// menu opens or Refresh is pressed; a read already on its way is the
    /// only one, and the rows shown stay while a new one runs.
    pub(crate) fn read_listed(&mut self, cx: &mut Context<'_, Self>) {
        if self.reading.is_some() {
            return;
        }
        let Some(client) = self.app.read(cx).client().cloned() else {
            return;
        };
        if self.listing != Listing::Read {
            self.listing = Listing::Reading;
        }
        let read = self
            .app
            .read(cx)
            .io()
            .run(async move { client.ensemblr_projects().await });
        self.reading = Some(cx.spawn(async move |this, cx| {
            let read = read.await;
            let _gone = this.update(cx, |this, cx| {
                this.reading = None;
                match read {
                    Some(Ok(listed)) => {
                        this.listed = Some(listed);
                        this.listing = Listing::Read;
                    }
                    Some(Err(error)) => {
                        tracing::warn!(%error, "couldn't read Ensemblr's Projects");
                        this.listing = Listing::Failed(tr_with(
                            "app-links-read-failed",
                            &[
                                ("what", COULDNT_READ.into()),
                                ("error", error.to_string().into()),
                            ],
                        ));
                    }
                    None => {
                        if this.listing == Listing::Reading {
                            this.listing = Listing::Failed(COULDNT_READ.into());
                        }
                    }
                }
                cx.notify();
            });
        }));
        cx.notify();
    }

    /// Reads Ensemblr's Projects again, as opening the menu or Refresh does,
    /// while the Bridge runs: a Project added in Ensemblr since shows.
    pub(crate) fn refresh_listed(&mut self, cx: &mut Context<'_, Self>) {
        if self.state(cx) == Some(EnsemblrState::Running) {
            self.read_listed(cx);
        }
    }

    /// Whether a read of Ensemblr's Projects is on its way.
    pub(crate) const fn is_reading(&self) -> bool {
        self.reading.is_some()
    }

    /// The links the owner's Project makes for a Task; none for a Project.
    pub(crate) fn inherited(&self, cx: &App) -> Vec<EnsemblrProjectInfo> {
        let Owner::Task(task) = self.owner else {
            return Vec::new();
        };
        let app = self.app.read(cx);
        app.tasks()
            .get(task)
            .and_then(|info| info.project)
            .and_then(|project| app.projects().get(project))
            .map(|project| project.ensemblr_projects.clone())
            .unwrap_or_default()
    }

    /// The owner's links as the app's list has them.
    fn stored(&self, cx: &App) -> Vec<EnsemblrProjectInfo> {
        let app = self.app.read(cx);
        match self.owner {
            Owner::Project(project) => app
                .projects()
                .get(project)
                .map(|info| info.ensemblr_projects.clone()),
            Owner::Task(task) => app
                .tasks()
                .get(task)
                .map(|info| info.ensemblr_projects.clone()),
        }
        .unwrap_or_default()
    }

    /// The owner's own links, with a change the list doesn't show yet.
    pub(crate) fn own(&self, cx: &App) -> Vec<EnsemblrProjectInfo> {
        self.pending.clone().unwrap_or_else(|| self.stored(cx))
    }

    /// The picker's rows.
    pub(crate) fn rows(&self, cx: &App) -> Vec<LinkRow> {
        link_rows(&self.inherited(cx), &self.own(cx), self.listed.as_deref())
    }

    /// Whether the picker takes no changes now: a Computer use session holds
    /// them back, or the daemon isn't there.
    pub(crate) fn is_locked(&self, cx: &App) -> bool {
        let app = self.app.read(cx);
        *app.connection() != Connection::Ready || app.new_work_held_back()
    }

    /// Links `project`, or unlinks it, and sends the owner's whole list.
    pub(crate) fn toggle(
        &mut self,
        project: &EnsemblrProjectInfo,
        checked: bool,
        cx: &mut Context<'_, Self>,
    ) {
        if self.app.read(cx).new_work_held_back() {
            self.refusal = Some(HELD_BACK.to_string());
            cx.notify();
            return;
        }
        self.pending = Some(toggled(
            &self.own(cx),
            project,
            checked,
            self.listed.as_deref(),
        ));
        self.refusal = None;
        self.send(cx);
        cx.notify();
    }

    /// Sends the last list checked here, unless it went out already or a
    /// request is out: its answer sends it.
    fn send(&mut self, cx: &mut Context<'_, Self>) {
        let Some(projects) = self.pending.clone() else {
            return;
        };
        if self.sending.is_some() || self.sent.as_ref() == Some(&projects) {
            return;
        }
        let Some(client) = self.app.read(cx).client().cloned() else {
            self.pending = None;
            self.refusal = Some(NOT_CONNECTED.to_string());
            return;
        };
        self.sent = Some(projects.clone());
        let owner = self.owner;
        let sent_list = projects.clone();
        let sent = self.app.read(cx).io().run(async move {
            match owner {
                Owner::Project(project) => {
                    client
                        .set_project_ensemblr_projects(project, projects)
                        .await
                }
                Owner::Task(task) => client.set_task_ensemblr_projects(task, projects).await,
            }
        });
        self.sending = Some(cx.spawn(async move |this, cx| {
            let sent = sent.await;
            let _gone = this.update(cx, |this, cx| {
                this.sending = None;
                if let Some(Err(error)) = &sent {
                    tracing::warn!(%error, "couldn't change the linked Ensemblr Projects");
                    if this.pending.as_ref() == Some(&sent_list) {
                        this.refusal = Some(failed(&REFUSED, &error));
                    }
                }
                if !matches!(sent, Some(Ok(()))) {
                    this.sent = None;
                    if this.pending.as_ref() == Some(&sent_list) {
                        this.pending = None;
                    }
                }
                this.drop_settled(cx);
                this.send(cx);
                cx.notify();
            });
        }));
    }

    /// Forgets the change checked here once the app's list says the same.
    // shortcut: a list the daemon stores differently from what was sent
    // keeps showing what was sent until the screen closes; compare by id if
    // the daemon ever rewrites names.
    fn drop_settled(&mut self, cx: &App) {
        if self.sending.is_none() && self.pending.as_ref() == Some(&self.stored(cx)) {
            self.pending = None;
            self.sent = None;
        }
    }

    /// The defaults' Connectors it follows, for the snapshots.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) const fn bridge(&self) -> &Entity<ConnectorsModel> {
        &self.bridge
    }

    /// Takes in Ensemblr's Projects read elsewhere, as the snapshots do.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) fn listed_loaded(
        &mut self,
        listed: Vec<EnsemblrProjectInfo>,
        cx: &mut Context<'_, Self>,
    ) {
        self.reading = None;
        self.listed = Some(listed);
        self.listing = Listing::Read;
        cx.notify();
    }
}

#[cfg(test)]
mod tests;
