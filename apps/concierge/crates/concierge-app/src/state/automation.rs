//! The open Automation's editor: the draft the form fills in, the request in
//! flight and what the daemon last said about it, and the prompt's file while
//! it is open in the user's own editor.

mod account;
mod prompt_file;

pub(crate) use prompt_file::directory as prompts_directory;

use concierge_client::{AccountMachine, ConnectorScope, RunNow};
use concierge_core::{
    AccountChoice, ApprovalMode, AutomationId, FolderMode, MachineId, ProjectId, TaskId,
};
use ensemblr_lang::Msg;
use gpui::{App, AppContext as _, Context, Entity, Subscription, Task};

use crate::model::approval::{NeverAskQuestion, ask_before};
use crate::model::automations::form::{Field, Shown, field_error, refusal};
use crate::model::automations::machines::this_machine;
use crate::model::automations::tabs::{AutomationTab, Mark, mark};
use crate::model::automations::words::joined;
use crate::model::automations::{AutomationDraft, DraftError};
use crate::state::app::{AppState, Draft, ListChanged};
use crate::state::connectors::{ConnectorsModel, Target};
use crate::state::folder_chooser::choose_folder;
use crate::words::{msg, tr_with};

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
const SAVED: Msg = msg("app-saved");
const STARTED: Msg = msg("app-started-a-run-it-shows-under-runs");

/// What the editor says once "Run now" was answered: a Run started here, or
/// the requests sent to the Run machines (ADR 0078, 0092). `run` is the
/// daemon's answer.
fn run_now_note(run: &RunNow) -> String {
    match run {
        RunNow::Started(_) => STARTED.to_string(),
        RunNow::Requested { machines } => tr_with(
            "automations-run-now-asked",
            &[("machines", joined(machines).into())],
        ),
    }
}
const ROTATED: Msg = msg("app-made-a-new-secret-the-old-one");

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
    /// Which fields show their errors under them.
    shown: Shown,
    /// The Connectors its Runs get. They change at once, apart from the
    /// form and its Save, as the Enabled switch does; a new Automation's
    /// are saved with it. The editor of the saved Automation keeps this
    /// one, so nothing on its way is lost.
    connectors: Entity<ConnectorsModel>,
    /// A new Automation's Connectors were changed, which its first Save
    /// keeps, as the Connectors model last said.
    connector_choices: bool,
    /// The prompt's file while the user's editor has it.
    prompt_file: Option<prompt_file::PromptFile>,
    /// The error the prompt's file failed to open with, as it was worded,
    /// so a later success clears it in whatever language it was worded.
    prompt_failure: Option<String>,
    /// The Account's Machines, to pick where Runs happen. Empty until read,
    /// and while this Machine isn't signed in to an Account.
    machines: Vec<AccountMachine>,
    /// The Account `machines` was last asked for. Machine ids are an
    /// Account's own (ADR 0097), so another one needs another roster.
    roster: AccountChoice,
    /// The Account a new Automation outside a Project goes in, once the user
    /// picked one; the Default Account until then (ADR 0097).
    account: Option<AccountChoice>,
    /// Keeps the form in step with what the daemon says about the
    /// Automation, and its tabs' dots with the Connectors.
    _following: [Subscription; 3],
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
        Self::with_draft(app, id, draft, cx)
    }

    /// The editor for a new Automation that runs in `project`, or in none.
    /// The Project counts as where it started, not as an edit.
    pub(crate) fn new_in(
        app: Entity<AppState>,
        project: Option<ProjectId>,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let draft = AutomationDraft {
            project,
            ..AutomationDraft::default()
        };
        Self::with_draft(app, None, draft, cx)
    }

    /// Builds the editor from `app`, optional `id` and `draft`, registering
    /// its weak save fallback and subscriptions in `cx`; returns the model.
    fn with_draft(
        app: Entity<AppState>,
        id: Option<AutomationId>,
        draft: AutomationDraft,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let target = id.map_or(
            Target::Unsaved {
                project: draft.project,
            },
            |automation| Target::Scope(ConnectorScope::Automation { automation }),
        );
        let connectors = cx.new(|cx| ConnectorsModel::new(app.clone(), target, cx));
        let (editor, saving) = (cx.entity_id(), cx.weak_entity());
        let settled = app.downgrade();
        app.update(cx, |app, cx| {
            app.editing(
                editor,
                move |cx| {
                    if saving.update(cx, Self::save).is_err() {
                        let _gone =
                            settled.update(cx, |app, cx| app.save_finished(editor, false, cx));
                    }
                },
                cx,
            );
        });
        let mut this = Self {
            _following: [
                cx.observe(&app, |this, _, cx| this.follow_daemon(cx)),
                cx.subscribe(&app, |this, _, _: &ListChanged, cx| this.follow_daemon(cx)),
                cx.observe(&connectors, |this, connectors, cx| {
                    let choices = connectors.read(cx).has_unsaved_choices();
                    if choices != this.connector_choices {
                        this.connector_choices = choices;
                        this.report_draft(cx);
                    }
                    cx.notify();
                }),
            ],
            app,
            id,
            baseline: draft.clone(),
            draft,
            error: None,
            note: None,
            pending: None,
            shown: Shown::default(),
            connectors,
            connector_choices: false,
            prompt_file: None,
            prompt_failure: None,
            machines: Vec::new(),
            roster: AccountChoice::ThisMachineOnly,
            account: None,
        };
        this.read_machines(cx);
        this
    }

    /// Reads which Machines the Automation's Account has, for the switches
    /// that pick where Runs happen; This Machine only has none. A Machine that isn't signed in has none to pick
    /// from, so the switches stay hidden; so do they when the read fails, and
    /// the Automation keeps the Machines it has.
    fn read_machines(&mut self, cx: &mut Context<'_, Self>) {
        let account = self.machines_account(cx);
        self.roster = account;
        let app = self.app.read(cx);
        let Some(client) = app.client().cloned() else {
            return;
        };
        let read = app.io().run(async move { client.accounts().await });
        cx.spawn(async move |this, cx| {
            let status = match read.await {
                Some(Ok(status)) => status,
                Some(Err(error)) => {
                    tracing::warn!(%error, "couldn't read the Account's Machines for an Automation");
                    return;
                }
                None => return,
            };
            let _gone = this.update(cx, |this, cx| {
                this.take_machines(account, status.accounts, cx);
            });
        })
        .detach();
    }

    /// Takes `machines` as the Account's, for the snapshots, which have no
    /// daemon to read them from. `cx` redraws.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) fn show_machines(
        &mut self,
        machines: Vec<AccountMachine>,
        cx: &mut Context<'_, Self>,
    ) {
        self.machines = machines;
        cx.notify();
    }

    /// The Account's Machines, as last read.
    pub(crate) fn account_machines(&self) -> &[AccountMachine] {
        &self.machines
    }

    /// Runs the Automation on every Machine or, switched off, on this one
    /// alone.
    pub(crate) fn switch_every_machine(&mut self, on: bool, cx: &mut Context<'_, Self>) {
        let this = this_machine(&self.machines);
        self.edit(|draft| draft.set_every_machine(on, this), cx);
    }

    /// Switches `machine` on or off among the Machines that run it. A form
    /// left with none says so at once.
    pub(crate) fn switch_machine(
        &mut self,
        machine: MachineId,
        on: bool,
        cx: &mut Context<'_, Self>,
    ) {
        let this = this_machine(&self.machines);
        self.edit(|draft| draft.set_machine(machine, on, this), cx);
        self.leave(Field::Machines, cx);
    }

    /// Takes in a change to the Automation the daemon reported, such as a
    /// rename from the sidebar or an edit from another client, in every
    /// field the user hasn't changed in the form. What they typed stays.
    fn follow_daemon(&mut self, cx: &mut Context<'_, Self>) {
        if self.pending == Some(Pending::Saving) {
            return;
        }
        if let Some(id) = self.id {
            let Some(known) = self.app.read(cx).automations().get(id) else {
                return;
            };
            let known = AutomationDraft::from_info(known);
            if known != self.baseline {
                self.draft = self.draft.rebased(&self.baseline, &known);
                self.baseline = known;
                self.report_draft(cx);
                cx.notify();
            }
        }
        // Moved to another Account, from the sidebar or another client; a
        // new one's Project moved, or its Account signed out.
        self.account_may_have_changed(cx);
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

    /// Whether Save would do something now: the form can be saved, nothing
    /// is on its way, and no Computer use session holds it back. Ctrl+S
    /// does nothing when Save is greyed out.
    pub(crate) fn can_save(&self, cx: &App) -> bool {
        self.is_dirty() && self.pending.is_none() && !self.held_back(cx) && !self.restart_paused(cx)
    }

    /// The dot `tab` carries: a red one for a field on it Save would
    /// refuse, else one for something on it that isn't saved.
    pub(crate) fn mark(&self, tab: AutomationTab) -> Option<Mark> {
        mark(
            tab,
            &self.draft,
            &self.baseline,
            &self.shown,
            self.connector_choices,
        )
    }

    /// Whether the form holds something typed, or a new Automation's
    /// Connectors something chosen, that would be lost by opening something
    /// else.
    pub(crate) fn has_unsaved_changes(&self) -> bool {
        self.draft != self.baseline || self.connector_choices
    }

    /// Tells the app what leaving this editor would cost, so it asks before
    /// opening something else.
    pub(crate) fn report_draft(&self, cx: &mut Context<'_, Self>) {
        let draft = if self.pending == Some(Pending::Saving) {
            Draft::Saving
        } else if self.has_unsaved_changes() {
            Draft::Unsaved
        } else {
            Draft::Clean
        };
        let editor = cx.entity_id();
        self.app
            .update(cx, |app, cx| app.drafting(editor, draft, cx));
    }

    /// Tells the app how a save ended, and returns whether it left the
    /// editor for what the user had asked for.
    fn settle_save(&self, saved: bool, cx: &mut Context<'_, Self>) -> bool {
        let editor = cx.entity_id();
        self.app
            .update(cx, |app, cx| app.save_finished(editor, saved, cx))
    }

    /// Whether the form takes edits, accounting for a save or an update restart.
    pub(crate) fn is_editable(&self, cx: &App) -> bool {
        self.pending != Some(Pending::Saving) && !self.restart_paused(cx)
    }

    /// Whether an update restart or its question is holding this editor.
    pub(crate) fn restart_paused(&self, cx: &App) -> bool {
        self.app.read(cx).update_restart_locked(cx)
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

    /// Sets the draft's Approval mode, unless the pick asks first: Never ask
    /// returns its question, and the draft keeps its mode until the user
    /// says yes and the view sets it with [`Self::edit`].
    pub(crate) fn pick_approval_mode(
        &mut self,
        mode: ApprovalMode,
        cx: &mut Context<'_, Self>,
    ) -> Option<NeverAskQuestion> {
        let question = ask_before(self.draft.approval_mode, mode);
        if question.is_none() {
            self.edit(|draft| draft.approval_mode = mode, cx);
        }
        question
    }

    /// Applies `change` to the editable draft and refreshes any visible validation summary.
    pub(crate) fn edit(
        &mut self,
        change: impl FnOnce(&mut AutomationDraft),
        cx: &mut Context<'_, Self>,
    ) {
        if !self.is_editable(cx) {
            return;
        }
        let project = self.draft.project;
        change(&mut self.draft);
        if self.id.is_none() && self.draft.project != project {
            let project = self.draft.project;
            self.connectors.update(cx, |connectors, cx| {
                connectors.set_unsaved_project(project, cx);
            });
            self.account_may_have_changed(cx);
        }
        self.note = None;
        if self.shown.shows_all() {
            self.error = refusal(&self.draft.problems());
        }
        self.report_draft(cx);
        cx.notify();
    }

    /// Sends the draft to the daemon: a new Automation, or the changes to
    /// the open one. What the form lacks, or the daemon refuses, shows next
    /// to it, and the draft stays as it is. Every attempt is reported to
    /// [`AppState::save_finished`], a save already on its way once.
    ///
    /// A new Automation is saved with its Connectors so no Run starts without
    /// them, and its editor then follows the saved one.
    pub(crate) fn save(&mut self, cx: &mut Context<'_, Self>) {
        if self.pending == Some(Pending::Saving) {
            return;
        }
        if self.pending.is_some() || self.restart_paused(cx) {
            self.settle_save(false, cx);
            return;
        }
        let Ok(spec) = self.draft.to_spec() else {
            self.shown.tried_saving();
            self.error = refusal(&self.draft.problems());
            self.settle_save(false, cx);
            cx.notify();
            return;
        };
        let creating = self.id.is_none();
        let id = self.id;
        let choices = creating
            .then(|| self.connectors.read(cx).choices())
            .flatten();
        let through = choices.as_ref().map(|(_, through)| *through);
        let connectors = choices.map(|(changes, _)| changes);
        let account = (creating && self.account.is_some()).then(|| self.account(cx));
        let saved = self.app.update(cx, |app, cx| {
            app.save_automation(id, spec, connectors, account, cx)
        });
        self.start(
            Pending::Saving,
            saved,
            move |this, saved, cx| {
                this.id = Some(saved.id);
                this.draft = AutomationDraft::from_info(&saved);
                this.baseline = this.draft.clone();
                this.shown = Shown::default();
                this.note = Some(SAVED.to_string());
                if creating {
                    this.connectors.update(cx, |connectors, cx| {
                        connectors.saved(saved.id, through.unwrap_or(0), cx);
                    });
                }
                this.connector_choices = false;
                this.report_draft(cx);
                if !this.settle_save(true, cx) && creating {
                    this.app
                        .update(cx, |app, cx| app.select_automation(saved.id, cx));
                }
            },
            cx,
        );
    }

    /// Asks which Folder the Automation's Runs get on top of its Project's,
    /// read only or read and write as `mode` says.
    pub(crate) fn add_folder(&mut self, mode: FolderMode, cx: &mut Context<'_, Self>) {
        self.choose(move |draft, folder| draft.add_folder(folder, mode), cx);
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
}

/// The requests the editor makes of the daemon about the saved Automation.
impl AutomationModel {
    /// Deletes the open Automation, once the user said yes to the question
    /// before it. The app closes it once the daemon has.
    pub(crate) fn delete(&mut self, cx: &mut Context<'_, Self>) {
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
            |this, run, _| this.note = Some(run_now_note(&run)),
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
            |this, _rotated, _| this.note = Some(ROTATED.to_string()),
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
        let Some(id) = self
            .id
            .filter(|_| self.pending.is_none() && !self.restart_paused(cx))
        else {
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
        self.report_draft(cx);
        cx.spawn(async move |this, cx| {
            let answered = request.await;
            let _gone = this.update(cx, |this, cx| {
                this.pending = None;
                match answered {
                    Ok(answer) => done(this, answer, cx),
                    Err(error) => {
                        this.error = Some(error);
                        this.report_draft(cx);
                        if pending == Pending::Saving {
                            this.settle_save(false, cx);
                        }
                    }
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }
}

#[cfg(test)]
pub(crate) mod tests;
