//! [`DefaultsModel`]: the defaults new Tasks start with, as the daemon
//! stores them, for Settings' "Defaults for new Tasks" (ADR 0040). Each
//! change is saved at once; until the daemon answers, the pane shows what
//! the user asked for (see [`crate::state::value`]).

use std::future::Future;

use concierge_client::{
    Client, ClientError, DefaultsWithModels, FailureKind, ModelOption, NewTaskDefaults,
};
use concierge_core::Harness;
use gpui::{Context, Entity};

use crate::model::defaults::{
    Confirmation, DefaultsChange, apply, confirmation, switched_off, switched_off_note,
};
use crate::state::app::AppState;
use crate::state::value::{Setting, Value};
use crate::words::tr_with;

/// The defaults and what became of the last change.
pub(crate) struct DefaultsModel {
    value: Value<NewTaskDefaults>,
    /// The models the latest `claude` offered, as the daemon last said.
    models: Vec<ModelOption>,
    /// The Harnesses installed on this Machine, as the daemon last said.
    installed_harnesses: Vec<Harness>,
    /// What the last change did besides what was clicked, such as
    /// switching a Grant off.
    note: Option<String>,
    /// Why this machine can't sandbox a Task, once the daemon said.
    no_sandbox: Option<String>,
}

impl DefaultsModel {
    /// Reads the defaults now, and again whenever the daemon comes back.
    pub(crate) fn new(app: Entity<AppState>, cx: &mut Context<'_, Self>) -> Self {
        let mut this = Self {
            value: Value::new(app),
            models: Vec::new(),
            installed_harnesses: Vec::new(),
            note: None,
            no_sandbox: None,
        };
        this.follow(cx);
        this
    }

    /// The defaults the pane shows: what the user asked for while it is
    /// being saved, else what the daemon stores.
    pub(crate) fn shown(&self) -> Option<&NewTaskDefaults> {
        self.value.shown()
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
        self.change_to(to, cx);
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
        self.value.seed(defaults);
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
        self.value.refusal()
    }

    /// What the last change did besides what was clicked, unless it was
    /// refused.
    pub(crate) fn note(&self) -> Option<&str> {
        self.note
            .as_deref()
            .filter(|_| self.value.refusal().is_none())
    }

    pub(crate) fn load_failed(&self) -> Option<&str> {
        self.value.load_failed()
    }

    pub(crate) const fn app(&self) -> &Entity<AppState> {
        self.value.app()
    }
}

impl Setting for DefaultsModel {
    type Data = NewTaskDefaults;
    type Reply = DefaultsWithModels;

    fn value(&mut self) -> &mut Value<NewTaskDefaults> {
        &mut self.value
    }

    async fn read(client: Client) -> Result<DefaultsWithModels, ClientError> {
        client.new_task_defaults().await
    }

    /// Sends the wanted defaults whole.
    ///
    /// The Account section sets the Default Account: this pane's copy may be
    /// stale, and `None` keeps the daemon's (ADR 0099).
    fn write(
        client: Client,
        _stored: &NewTaskDefaults,
        wanted: &NewTaskDefaults,
    ) -> impl Future<Output = Result<DefaultsWithModels, ClientError>> + Send + 'static + use<>
    {
        let request = NewTaskDefaults {
            account: None,
            ..wanted.clone()
        };
        async move { client.set_new_task_defaults(request).await }
    }

    /// Takes in the models and Harnesses, and after a save tells the app the
    /// Default Account and Harness.
    fn accept(
        &mut self,
        reply: DefaultsWithModels,
        saved: bool,
        cx: &mut Context<'_, Self>,
    ) -> NewTaskDefaults {
        let DefaultsWithModels {
            defaults,
            models,
            installed_harnesses,
            ..
        } = reply;
        self.models = models;
        self.installed_harnesses = installed_harnesses;
        if saved {
            let (installed, default) = (self.installed_harnesses.clone(), defaults.harness);
            let account = defaults.account;
            self.value.app().update(cx, |app, cx| {
                app.take_in_default_account(account, cx);
                app.take_in_harnesses(installed, default, cx);
            });
        }
        defaults
    }

    fn refused(&mut self, error: &ClientError) -> String {
        if let ClientError::Daemon(failure) = error
            && failure.kind == FailureKind::SandboxUnavailable
        {
            self.no_sandbox = Some(failure.message.clone());
        }
        tr_with(
            "settings-m-defaults-change-failed",
            &[("error", error.to_string().into())],
        )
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
        self.reload(cx);
    }
}

#[cfg(test)]
mod tests;
