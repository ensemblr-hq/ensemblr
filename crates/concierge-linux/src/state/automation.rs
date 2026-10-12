//! The open Automation's editor: the draft the form fills in, the request in
//! flight and what the daemon last said about it.

use concierge_client::ConnectorScope;
use concierge_core::{AutomationId, TaskId};
use gpui::{App, AppContext as _, Context, Entity, Subscription, Task};

use crate::model::automations::form::{Field, Shown, field_error, refusal};
use crate::model::automations::{AutomationDraft, DraftError};
use crate::state::app::AppState;
use crate::state::connectors::{ConnectorsModel, Target};
use crate::state::folder_chooser::choose_folder;

/// What the editor waits for the daemon to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Pending {
    Saving,
    Deleting,
    Starting,
    Rotating,
    /// Turning the Automation on (`true`) or off.
    Switching(bool),
}

/// What a request that finished says next to the form.
const SAVED: &str = "Saved.";
const STARTED: &str = "Started a Run. It shows in the history below.";
const ROTATED: &str = "Made a new secret. The old one no longer works.";

/// One Automation being edited, or a new one being written.
pub(crate) struct AutomationModel {
    app: Entity<AppState>,
    /// The saved Automation, or `None` while the draft is a new one.
    id: Option<AutomationId>,
    draft: AutomationDraft,
    /// The draft as last saved, to tell whether the form has unsaved changes.
    baseline: AutomationDraft,
    /// What the daemon, or the form, last refused.
    error: Option<String>,
    /// What the last request that worked did.
    note: Option<String>,
    pending: Option<Pending>,
    confirming_delete: bool,
    /// Which fields show their errors under them.
    shown: Shown,
    /// The Connectors its Runs get. They change at once, apart from the
    /// form and its Save, as the Enabled switch does; a new Automation's
    /// are saved with it. The editor of the saved Automation keeps this
    /// one, so nothing on its way is lost.
    connectors: Entity<ConnectorsModel>,
    /// Keeps the form in step with what the daemon says about the
    /// Automation.
    _following: Subscription,
}

impl AutomationModel {
    /// The editor for `id`, filled in from the Automation the app knows, or
    /// a blank one for `None`.
    pub(crate) fn new(
        app: Entity<AppState>,
        id: Option<AutomationId>,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let draft = id
            .and_then(|id| {
                app.read(cx)
                    .automations()
                    .get(id)
                    .map(AutomationDraft::from_info)
            })
            .unwrap_or_default();
        let target = id.map_or(
            Target::Unsaved {
                project: draft.project,
            },
            |automation| Target::Scope(ConnectorScope::Automation { automation }),
        );
        let connectors = cx.new(|cx| ConnectorsModel::new(app.clone(), target, cx));
        Self {
            _following: cx.observe(&app, |this, _, cx| this.follow_daemon(cx)),
            app,
            id,
            baseline: draft.clone(),
            draft,
            error: None,
            note: None,
            pending: None,
            confirming_delete: false,
            shown: Shown::default(),
            connectors,
        }
    }

    /// Takes in a change to the Automation the daemon reported, such as a
    /// rename from the sidebar or an edit from another client, in every
    /// field the user hasn't changed in the form. What they typed stays.
    fn follow_daemon(&mut self, cx: &mut Context<'_, Self>) {
        let Some(id) = self.id else {
            return;
        };
        if self.pending == Some(Pending::Saving) {
            return;
        }
        let Some(known) = self.app.read(cx).automations().get(id) else {
            return;
        };
        let known = AutomationDraft::from_info(known);
        if known != self.baseline {
            self.draft = self.draft.rebased(&self.baseline, &known);
            self.baseline = known;
            cx.notify();
        }
    }

    pub(crate) const fn id(&self) -> Option<AutomationId> {
        self.id
    }

    /// The Connectors its Runs get.
    pub(crate) const fn connectors(&self) -> &Entity<ConnectorsModel> {
        &self.connectors
    }

    pub(crate) const fn draft(&self) -> &AutomationDraft {
        &self.draft
    }

    pub(crate) fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }

    pub(crate) fn note(&self) -> Option<&str> {
        self.note.as_deref()
    }

    pub(crate) const fn pending(&self) -> Option<Pending> {
        self.pending
    }

    pub(crate) const fn is_confirming_delete(&self) -> bool {
        self.confirming_delete
    }

    /// Whether a Computer use session holds back what this editor asks the
    /// daemon: Save, Run now and turning the Automation on.
    pub(crate) fn held_back(&self, cx: &App) -> bool {
        self.app.read(cx).new_work_held_back()
    }

    /// Whether the form can be saved: it differs from what was last saved,
    /// or it is a new Automation, which is only saved once.
    pub(crate) fn is_dirty(&self) -> bool {
        self.id.is_none() || self.has_unsaved_changes()
    }

    /// Whether the form holds something typed that would be lost by opening
    /// something else.
    pub(crate) fn has_unsaved_changes(&self) -> bool {
        self.draft != self.baseline
    }

    /// Tells the app whether this editor has edits that would be lost, so it
    /// asks before opening something else.
    pub(crate) fn sync_unsaved(&self, cx: &mut Context<'_, Self>) {
        let unsaved = self.has_unsaved_changes();
        self.app
            .update(cx, |app, cx| app.set_unsaved_edits(unsaved, cx));
    }

    /// Whether the form takes edits. It doesn't while a save is on its way:
    /// the daemon's answer replaces the draft, and anything typed meanwhile
    /// would be lost with it.
    pub(crate) fn is_editable(&self) -> bool {
        self.pending != Some(Pending::Saving)
    }

    /// The error `field` shows under it now, if any.
    pub(crate) fn field_error(&self, field: Field) -> Option<DraftError> {
        field_error(&self.draft, &self.shown, field)
    }

    /// The user left `field`: from now on it shows what is wrong with it.
    pub(crate) fn leave(&mut self, field: Field, cx: &mut Context<'_, Self>) {
        if self.field_error(field).is_none() {
            self.shown.leave(field);
            cx.notify();
        }
    }

    /// Changes the draft. What the last request said no longer fits.
    pub(crate) fn edit(
        &mut self,
        change: impl FnOnce(&mut AutomationDraft),
        cx: &mut Context<'_, Self>,
    ) {
        if !self.is_editable() {
            return;
        }
        let project = self.draft.project;
        change(&mut self.draft);
        if self.id.is_none() && self.draft.project != project {
            let project = self.draft.project;
            self.connectors.update(cx, |connectors, cx| {
                connectors.set_unsaved_project(project, cx);
            });
        }
        self.note = None;
        if self.shown.shows_all() {
            // The banner names what is still wrong, so it follows the edits.
            self.error = refusal(&self.draft.problems());
        }
        self.sync_unsaved(cx);
        cx.notify();
    }

    /// Sends the draft to the daemon: a new Automation, or the changes to
    /// the open one. What the form lacks, or the daemon refuses, shows next
    /// to it, and the draft stays as it is.
    pub(crate) fn save(&mut self, cx: &mut Context<'_, Self>) {
        if self.pending.is_some() {
            return;
        }
        let Ok(spec) = self.draft.to_spec() else {
            // Each field says what is wrong with it; this names them.
            self.shown.tried_saving();
            self.error = refusal(&self.draft.problems());
            cx.notify();
            return;
        };
        let creating = self.id.is_none();
        let id = self.id;
        // A new Automation's Connectors are saved with it, in one write, so
        // no Run starts without them. A saved one's went out already.
        let choices = creating
            .then(|| self.connectors.read(cx).choices())
            .flatten();
        let through = choices.as_ref().map(|(_, through)| *through);
        let connectors = choices.map(|(changes, _)| changes);
        let saved = self
            .app
            .update(cx, |app, cx| app.save_automation(id, spec, connectors, cx));
        self.start(
            Pending::Saving,
            saved,
            move |this, saved, cx| {
                this.id = Some(saved.id);
                this.draft = AutomationDraft::from_info(&saved);
                this.baseline = this.draft.clone();
                this.shown = Shown::default();
                this.note = Some(SAVED.to_owned());
                this.sync_unsaved(cx);
                if creating {
                    this.connectors.update(cx, |connectors, cx| {
                        connectors.saved(saved.id, through.unwrap_or(0), cx);
                    });
                    // Opens the saved Automation in place of this blank form.
                    this.app
                        .update(cx, |app, cx| app.select_automation(saved.id, cx));
                }
            },
            cx,
        );
    }

    /// Asks which Folder the Automation's Runs get on top of its Project's.
    pub(crate) fn add_folder(&mut self, cx: &mut Context<'_, Self>) {
        self.choose(AutomationDraft::add_folder, cx);
    }

    /// Asks which Folder the Trigger watches.
    pub(crate) fn choose_watched_folder(&mut self, cx: &mut Context<'_, Self>) {
        self.choose(|draft, folder| draft.watched = Some(folder), cx);
    }

    fn choose(
        &mut self,
        apply: impl FnOnce(&mut AutomationDraft, std::path::PathBuf) + 'static,
        cx: &mut Context<'_, Self>,
    ) {
        self.error = None;
        let chosen = choose_folder(cx);
        cx.spawn(async move |this, cx| {
            let chosen = chosen.await;
            let _gone = this.update(cx, |this, cx| match chosen {
                Ok(Some(folder)) => this.edit(|draft| apply(draft, folder), cx),
                Ok(None) => {}
                Err(error) => {
                    this.error = Some(error);
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// Shows the question before a delete.
    pub(crate) fn ask_to_delete(&mut self, cx: &mut Context<'_, Self>) {
        if self.id.is_some() && self.pending.is_none() {
            self.confirming_delete = true;
            cx.notify();
        }
    }

    pub(crate) fn cancel_delete(&mut self, cx: &mut Context<'_, Self>) {
        self.confirming_delete = false;
        cx.notify();
    }

    /// Deletes the open Automation. The app closes it once the daemon has.
    pub(crate) fn delete(&mut self, cx: &mut Context<'_, Self>) {
        self.confirming_delete = false;
        self.ask_daemon(
            Pending::Deleting,
            AppState::delete_automation,
            |_, (), _| {},
            cx,
        );
    }

    /// "Run now": starts a Run of the saved Automation.
    pub(crate) fn run_now(&mut self, cx: &mut Context<'_, Self>) {
        self.ask_daemon(
            Pending::Starting,
            AppState::run_automation_now,
            |this, _run, _| this.note = Some(STARTED.to_owned()),
            cx,
        );
    }

    /// Whether the switch shows the saved Automation turned on: what was
    /// asked while the daemon hasn't answered, else what it has. `None`
    /// while the Automation isn't saved.
    pub(crate) fn shows_enabled(&self, cx: &App) -> Option<bool> {
        if let Some(Pending::Switching(enabled)) = self.pending {
            return Some(enabled);
        }
        let id = self.id?;
        self.app
            .read(cx)
            .automations()
            .get(id)
            .map(|info| info.enabled)
    }

    /// Turns the saved Automation on or off at once. It isn't part of the
    /// draft: whatever the form holds, saved or not, stays as it is.
    pub(crate) fn set_enabled(&mut self, enabled: bool, cx: &mut Context<'_, Self>) {
        self.ask_daemon(
            Pending::Switching(enabled),
            move |app, id, cx| app.set_automation_enabled(id, enabled, cx),
            |_, _switched, _| {},
            cx,
        );
    }

    /// Makes up a new secret for the webhook.
    pub(crate) fn rotate_secret(&mut self, cx: &mut Context<'_, Self>) {
        self.ask_daemon(
            Pending::Rotating,
            AppState::rotate_webhook_secret,
            |this, _rotated, _| this.note = Some(ROTATED.to_owned()),
            cx,
        );
    }

    /// Asks the app to do `request` to the saved Automation, unless the
    /// editor is busy or the Automation isn't saved, and runs `done` with the
    /// answer.
    fn ask_daemon<T: 'static>(
        &mut self,
        pending: Pending,
        request: impl FnOnce(
            &mut AppState,
            AutomationId,
            &mut Context<'_, AppState>,
        ) -> Task<Result<T, String>>,
        done: impl FnOnce(&mut Self, T, &mut Context<'_, Self>) + 'static,
        cx: &mut Context<'_, Self>,
    ) {
        let Some(id) = self.id.filter(|_| self.pending.is_none()) else {
            return;
        };
        let asked = self.app.update(cx, |app, cx| request(app, id, cx));
        self.start(pending, asked, done, cx);
    }

    /// Opens the Task a Run is. A Run whose Task was deleted has none, and
    /// opens nothing.
    pub(crate) fn open_run(&self, task: Option<TaskId>, cx: &mut Context<'_, Self>) {
        let Some(task) = task else {
            return;
        };
        self.app.update(cx, |app, cx| app.select(Some(task), cx));
    }

    /// Waits for `request`, then runs `done` with its answer or shows what
    /// went wrong. `pending` holds other requests off meanwhile.
    fn start<T: 'static>(
        &mut self,
        pending: Pending,
        request: Task<Result<T, String>>,
        done: impl FnOnce(&mut Self, T, &mut Context<'_, Self>) + 'static,
        cx: &mut Context<'_, Self>,
    ) {
        self.pending = Some(pending);
        self.error = None;
        self.note = None;
        cx.spawn(async move |this, cx| {
            let answered = request.await;
            let _gone = this.update(cx, |this, cx| {
                this.pending = None;
                match answered {
                    Ok(answer) => done(this, answer, cx),
                    Err(error) => this.error = Some(error),
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }
}

#[cfg(test)]
mod tests;
