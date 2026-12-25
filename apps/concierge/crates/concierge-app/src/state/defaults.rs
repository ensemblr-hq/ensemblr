//! [`DefaultsModel`]: the defaults new Tasks start with, as the daemon
//! stores them, for Settings' "Defaults for new Tasks" (ADR 0040). Each
//! change is saved at once; until the daemon answers, the pane shows what
//! the user asked for. The daemon answers requests concurrently, so at most
//! one save is on its way: changes made meanwhile collapse into one that is
//! sent when it answers, and the saves can't land in the wrong order.

use concierge_client::{
    ClientError, DefaultsWithModels, FailureKind, ModelOption, NewTaskDefaults,
};
use concierge_core::Harness;
use gpui::{Context, Entity, Subscription, Task};

use crate::model::defaults::{
    Confirmation, DefaultsChange, apply, confirmation, switched_off, switched_off_note,
};
use crate::state::app::{AppState, NOT_CONNECTED};
use crate::words::tr_with;

/// The defaults and what became of the last change.
pub(crate) struct DefaultsModel {
    app: Entity<AppState>,
    /// What the daemon stores, once it said.
    stored: Option<NewTaskDefaults>,
    /// The models the latest `claude` offered, as the daemon last said.
    models: Vec<ModelOption>,
    /// The Harnesses installed on this Machine, as the daemon last said.
    installed_harnesses: Vec<Harness>,
    /// What the user asked for, until the daemon answers.
    asked: Option<NewTaskDefaults>,
    /// Why the defaults couldn't be read.
    load_failed: Option<String>,
    /// Why the daemon refused the last change.
    refusal: Option<String>,
    /// What the last change did besides what was clicked, such as
    /// switching a Grant off.
    note: Option<String>,
    /// Why this machine can't sandbox a Task, once the daemon said.
    no_sandbox: Option<String>,
    /// The connection the defaults were read on.
    generation: u64,
    /// Successful saves, used to reject reads they overtook.
    saved_revision: u64,
    /// Whether a save is on its way to the daemon.
    in_flight: bool,
    /// The save for the changes made while one was on its way, built from
    /// the latest of them.
    next: Option<NewTaskDefaults>,
    loading: Option<Task<()>>,
    /// The tasks of the saves, until they are done.
    saving: Vec<Task<()>>,
    _subscriptions: Vec<Subscription>,
}

impl DefaultsModel {
    /// Reads the defaults now, and again whenever the daemon comes back.
    pub(crate) fn new(app: Entity<AppState>, cx: &mut Context<'_, Self>) -> Self {
        let subscriptions = vec![cx.observe(&app, |this, app, cx| {
            if app.read(cx).generation() != this.generation {
                this.load(cx);
            }
            cx.notify();
        })];
        let mut this = Self {
            app,
            stored: None,
            models: Vec::new(),
            installed_harnesses: Vec::new(),
            asked: None,
            load_failed: None,
            refusal: None,
            note: None,
            no_sandbox: None,
            generation: 0,
            saved_revision: 0,
            in_flight: false,
            next: None,
            loading: None,
            saving: Vec::new(),
            _subscriptions: subscriptions,
        };
        this.load(cx);
        this
    }

    /// Reads the defaults from the daemon.
    pub(crate) fn load(&mut self, cx: &mut Context<'_, Self>) {
        let app = self.app.read(cx);
        self.generation = app.generation();
        let Some(client) = app.client().cloned() else {
            return;
        };
        let read = app
            .io()
            .run(async move { client.new_task_defaults().await });
        let asked_at = self.saved_revision;
        self.loading = Some(cx.spawn(async move |this, cx| {
            let Some(read) = read.await else {
                return;
            };
            let _gone = this.update(cx, |this, cx| {
                this.loading = None;
                if this.saved_revision != asked_at {
                    cx.notify();
                    return;
                }
                match read {
                    Ok(DefaultsWithModels {
                        defaults,
                        models,
                        installed_harnesses,
                        ..
                    }) => {
                        this.stored = Some(defaults);
                        this.models = models;
                        this.installed_harnesses = installed_harnesses;
                        this.load_failed = None;
                    }
                    Err(error) => {
                        tracing::warn!(%error, "couldn't read the defaults for new Tasks");
                        this.load_failed = Some(error.to_string());
                    }
                }
                cx.notify();
            });
        }));
        cx.notify();
    }

    /// The defaults the pane shows: what the user asked for while it is
    /// being saved, else what the daemon stores.
    pub(crate) fn shown(&self) -> Option<&NewTaskDefaults> {
        self.asked.as_ref().or(self.stored.as_ref())
    }

    /// The models the latest `claude` offered: empty until one started.
    pub(crate) fn models(&self) -> &[ModelOption] {
        &self.models
    }

    /// The Harnesses installed on this Machine: empty until the daemon said.
    pub(crate) fn installed_harnesses(&self) -> &[Harness] {
        &self.installed_harnesses
    }

    /// The question `change` asks before it is saved, or `None` after
    /// saving it at once.
    pub(crate) fn ask(
        &mut self,
        change: DefaultsChange,
        cx: &mut Context<'_, Self>,
    ) -> Option<Confirmation> {
        let asked = self.shown().and_then(|shown| confirmation(shown, &change));
        if asked.is_none() {
            self.change(change, cx);
        }
        asked
    }

    /// Saves `change`, whether or not it would ask first: the user said yes.
    pub(crate) fn change(&mut self, change: DefaultsChange, cx: &mut Context<'_, Self>) {
        let Some(from) = self.shown().cloned() else {
            return;
        };
        let to = apply(&from, change);
        if to == from {
            return;
        }
        self.note = switched_off_note(&switched_off(&from, &to), to.access);
        if self.in_flight {
            self.asked = Some(to.clone());
            self.next = Some(to);
            cx.notify();
        } else {
            self.send(to, cx);
        }
    }

    /// Sends `defaults` to the daemon. Only called with no save on its way.
    fn send(&mut self, defaults: NewTaskDefaults, cx: &mut Context<'_, Self>) {
        let app = self.app.read(cx);
        let Some(client) = app.client().cloned() else {
            self.asked = None;
            self.refusal = Some(NOT_CONNECTED.to_string());
            cx.notify();
            return;
        };
        self.in_flight = true;
        self.refusal = None;
        self.asked = Some(defaults.clone());
        // The Account section sets the Default Account: this pane's copy may
        // be stale, and `None` keeps the daemon's (ADR 0099).
        let request = NewTaskDefaults {
            account: None,
            ..defaults
        };
        let saved = app
            .io()
            .run(async move { client.set_new_task_defaults(request).await });
        self.saving.retain(|task| !task.is_ready());
        self.saving.push(cx.spawn(async move |this, cx| {
            let Some(saved) = saved.await else {
                // The runtime stopped, as it does when the app quits: no
                // answer is coming, and nothing more can be sent.
                let _gone = this.update(cx, |this, cx| {
                    this.in_flight = false;
                    this.next = None;
                    this.asked = None;
                    cx.notify();
                });
                return;
            };
            let _gone = this.update(cx, |this, cx| this.saved(saved, cx));
        }));
        cx.notify();
    }

    /// Takes in the daemon's answer to the save on its way. What it stored
    /// is taken in. If the user changed the defaults meanwhile, those go
    /// next, and a refusal of this one is dropped, being about defaults the
    /// user has since changed; otherwise the wait ends and a refusal shows.
    fn saved(
        &mut self,
        saved: Result<DefaultsWithModels, ClientError>,
        cx: &mut Context<'_, Self>,
    ) {
        self.in_flight = false;
        if let Ok(DefaultsWithModels {
            defaults,
            models,
            installed_harnesses,
            ..
        }) = &saved
        {
            self.saved_revision += 1;
            self.stored = Some(defaults.clone());
            self.models.clone_from(models);
            self.installed_harnesses.clone_from(installed_harnesses);
            let (installed, default) = (installed_harnesses.clone(), defaults.harness);
            let account = defaults.account;
            self.app.update(cx, |app, cx| {
                app.take_in_default_account(account, cx);
                app.take_in_harnesses(installed, default, cx);
            });
        }
        if let Err(error) = &saved {
            if let ClientError::Daemon(failure) = error
                && failure.kind == FailureKind::SandboxUnavailable
            {
                self.no_sandbox = Some(failure.message.clone());
            }
            tracing::warn!(%error, "couldn't save the defaults for new Tasks");
        }
        if let Some(next) = self.next.take() {
            self.send(next, cx);
            return;
        }
        self.asked = None;
        if let Err(error) = saved {
            self.note = None;
            self.refusal = Some(tr_with(
                "settings-m-defaults-change-failed",
                &[("error", error.to_string().into())],
            ));
        }
        cx.notify();
    }

    /// Takes in defaults and offered models read elsewhere, as the
    /// snapshots do.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) fn loaded(
        &mut self,
        defaults: NewTaskDefaults,
        models: Vec<ModelOption>,
        cx: &mut Context<'_, Self>,
    ) {
        self.stored = Some(defaults);
        self.models = models;
        cx.notify();
    }

    /// Takes in the installed Harnesses read elsewhere, as the snapshots do.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) fn harnesses_loaded(&mut self, installed: Vec<Harness>, cx: &mut Context<'_, Self>) {
        self.installed_harnesses = installed;
        cx.notify();
    }

    /// Records why this machine can't sandbox a Task, from diagnostics.
    pub(crate) fn set_no_sandbox(&mut self, reason: Option<String>, cx: &mut Context<'_, Self>) {
        if self.no_sandbox != reason {
            self.no_sandbox = reason;
            cx.notify();
        }
    }

    pub(crate) fn no_sandbox(&self) -> Option<&str> {
        self.no_sandbox.as_deref()
    }

    pub(crate) fn refusal(&self) -> Option<&str> {
        self.refusal.as_deref()
    }

    pub(crate) fn note(&self) -> Option<&str> {
        self.note.as_deref()
    }

    pub(crate) fn load_failed(&self) -> Option<&str> {
        self.load_failed.as_deref()
    }

    /// Whether the latest change is on its way to the daemon.
    #[cfg(test)]
    pub(crate) const fn is_saving(&self) -> bool {
        self.asked.is_some()
    }

    pub(crate) const fn app(&self) -> &Entity<AppState> {
        &self.app
    }
}

impl crate::state::loading::Loading for DefaultsModel {
    fn app(&self) -> &Entity<AppState> {
        DefaultsModel::app(self)
    }

    fn load_failed(&self) -> Option<&str> {
        DefaultsModel::load_failed(self)
    }

    fn load(&mut self, cx: &mut Context<'_, Self>) {
        DefaultsModel::load(self, cx);
    }
}

#[cfg(test)]
mod tests;
