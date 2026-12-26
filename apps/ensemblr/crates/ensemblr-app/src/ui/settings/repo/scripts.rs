//! Repository → Scripts: `[scripts]` written onto the live Workspace named
//! in Writes to, with a diagnostic per key; with none live, why not (phase
//! 15 §1.10, Builder A; Ensemblr 0.2 ADR 0070: the app never writes the
//! Project's checkout). Every change writes the whole `[scripts]` at once,
//! as the file read has it with that one change, and the pane reads the
//! file again.

use std::collections::BTreeSet;

use ensemblr_client::settings::{RepoFile, RepoKey, RepoSettingsView};
use ensemblr_core::WorkspaceId;
use ensemblr_core::settings::{RunScript, Scripts};
use ensemblr_ui::language::FollowsLanguage as _;
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::settings_parts::{group, note, section};
use gpui::{
    AnyElement, AppContext as _, Context, Entity, Focusable as _, IntoElement, ParentElement as _,
    Render, SharedString, Styled as _, Subscription, Window,
};
use gpui_component::button::Button;
use gpui_component::input::{Input, InputEvent, InputState, Textarea, TextareaState};
use gpui_component::{ActiveTheme as _, Disableable as _, IconName, Sizable as _, h_flex, v_flex};

use super::actions::Drafts;
use super::{
    below, column, empty_with_action, field, follow, key_row, last_failure, layered_control,
    layers_button, live_targets, loaded, on_left, refused, source, summarised_state, target_picker,
    workspace_branch,
};
use crate::model::settings::repo::{
    Target, diagnostics_under, row, text_value, with_command, with_new,
};
use crate::state::repo_settings::RepoSettings;
use crate::strings::{config_diag, repo_settings as words};
use crate::ui::settings::row::{RowState, setting_row};

mod rows;
#[cfg(test)]
mod tests;

/// How wide a command field is.
const COMMAND_WIDTH: f32 = 260.;
/// The setup and archive commands' width: the pickers' under them.
const LIFECYCLE_WIDTH: f32 = ensemblr_ui::settings_parts::CONTROL_WIDTH;

/// How wide the new script's name field is.
const NAME_WIDTH: f32 = 120.;

/// A command field: a lifecycle script's, or a run script's by its name.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum CommandField {
    Setup,
    Archive,
    Run(String),
}

/// The pane.
pub(in super::super) struct ScriptsPane {
    state: Entity<RepoSettings>,
    setup: Entity<TextareaState>,
    archive: Entity<TextareaState>,
    /// Each run script's command field, by its name.
    commands: Vec<(String, Entity<TextareaState>)>,
    new_name: Entity<InputState>,
    new_command: Entity<TextareaState>,
    /// The command fields holding an edit the file doesn't have yet.
    drafts: Drafts<CommandField>,
    /// The Workspace whose file the command fields were filled from.
    from: Option<WorkspaceId>,
    /// The script Add sent, whose text stays in the new script's fields
    /// until the file read holds it.
    adding: Option<RunScript>,
    /// Why the last Add was refused, under its row.
    refused: Option<&'static str>,
    /// The rows whose layers are open.
    open: BTreeSet<RepoKey>,
    /// Why the empty state's new Workspace wasn't made, under its button.
    create_failed: Option<SharedString>,
    /// The last `[scripts]` written: Enter and then leaving the field
    /// commit one edit twice.
    sent: Option<Scripts>,
    subscriptions: Vec<Subscription>,
}

/// The most lines a command field grows to before it scrolls.
const SCRIPT_ROWS: usize = 8;

/// Whether writing `next` repeats the write `sent` while it is on its way:
/// its own guard read would find the file changed and call it stale.
fn repeats(sent: Option<&Scripts>, pending: bool, next: &Scripts) -> bool {
    pending && sent == Some(next)
}

/// Adds the new script when Enter is pressed in one of its fields.
fn add_on_enter<T>(
    pane: &mut ScriptsPane,
    _: &Entity<T>,
    event: &InputEvent,
    _: &mut Window,
    cx: &mut Context<'_, ScriptsPane>,
) {
    if matches!(event, InputEvent::PressEnter { shift: false, .. }) {
        pane.add(cx);
    }
}

impl ScriptsPane {
    /// The pane over `state`, its fields in `window`. It redraws with the
    /// app, which holds the live Workspaces and the empty state's Creating…,
    /// and Enter in either new-script field adds it, as Add does.
    pub(in super::super) fn new(
        state: Entity<RepoSettings>,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let setup = cx.new(|cx| script_state(window, cx, || words::NO_COMMAND));
        let archive = cx.new(|cx| script_state(window, cx, || words::NO_COMMAND));
        let new_name = cx.new(|cx| {
            InputState::new(window, cx).placeholder_following(window, cx, || words::NEW_NAME)
        });
        let new_command = cx.new(|cx| script_state(window, cx, || words::NEW_COMMAND));
        let app = state.read(cx).app().clone();
        let subscriptions = vec![
            follow(&state, cx),
            cx.observe(&app, |_, _, cx| cx.notify()),
            cx.observe_in(&state, window, |this, _, window, cx| this.sync(window, cx)),
            commit_on_leave(&setup, CommandField::Setup, window, cx, |this, cx| {
                this.commit_lifecycle(true, cx);
            }),
            commit_on_leave(&archive, CommandField::Archive, window, cx, |this, cx| {
                this.commit_lifecycle(false, cx);
            }),
            cx.subscribe_in(&new_name, window, add_on_enter),
            cx.subscribe_in(&new_command, window, add_on_enter),
        ];
        let mut pane = Self {
            state,
            setup,
            archive,
            commands: Vec::new(),
            new_name,
            new_command,
            drafts: Drafts::default(),
            from: None,
            adding: None,
            refused: None,
            open: BTreeSet::new(),
            create_failed: None,
            sent: None,
            subscriptions,
        };
        pane.pick_first_target(cx);
        pane.sync(window, cx);
        pane
    }

    /// Reads the first live Workspace's file when none is read yet.
    fn pick_first_target(&self, cx: &mut Context<'_, Self>) {
        let state = self.state.read(cx);
        if state.workspace().is_some() {
            return;
        }
        if let Some(first) = live_targets(state, cx).first().map(|target| target.id) {
            self.state
                .update(cx, |state, cx| state.read_from(Some(first), cx));
        }
    }

    /// The file read, when it is the picked Workspace's: another's, left
    /// from before a pick whose read failed, is never shown or written over.
    fn scripts(&self, cx: &gpui::App) -> Option<Scripts> {
        let state = self.state.read(cx);
        let workspace = state.workspace()?;
        state
            .view()
            .filter(|view| view.workspace == Some(workspace))
            .map(|view| view.scripts.clone())
    }

    /// Puts the file's commands in the fields of `window` that hold no
    /// unsaved edit and that the user isn't typing in, gives each run script
    /// a field, which it keeps while it is in the file, and empties the new
    /// script's once it is there.
    fn sync(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let Some(scripts) = self.scripts(cx) else {
            return;
        };
        let workspace = self.state.read(cx).workspace();
        if self.from != workspace {
            self.from = workspace;
            self.drafts.clear();
            self.commands.clear();
            self.adding = None;
        }
        self.clear_added(&scripts, window, cx);
        let pending = self.state.read(cx).pending();
        for (field, key, value) in [
            (&self.setup, CommandField::Setup, &scripts.setup),
            (&self.archive, CommandField::Archive, &scripts.archive),
        ] {
            set_unless_typing(
                field,
                &mut self.drafts,
                (&key, pending),
                value.as_deref(),
                window,
                cx,
            );
        }
        let names: Vec<&str> = scripts
            .run
            .iter()
            .map(|script| script.name.as_str())
            .collect();
        let kept: Vec<&str> = self
            .commands
            .iter()
            .map(|(name, _)| name.as_str())
            .collect();
        if names != kept {
            self.commands = scripts
                .run
                .iter()
                .map(|script| {
                    let kept = self.commands.iter().find(|(name, _)| *name == script.name);
                    let field = kept.map_or_else(
                        || {
                            let field = cx.new(|cx| {
                                script_state(window, cx, || words::NO_COMMAND)
                                    .default_value(script.command.clone())
                            });
                            let name = script.name.clone();
                            self.subscriptions.push(commit_on_leave(
                                &field,
                                CommandField::Run(script.name.clone()),
                                window,
                                cx,
                                move |this, cx| this.commit_command(&name, cx),
                            ));
                            field
                        },
                        |(_, field)| field.clone(),
                    );
                    (script.name.clone(), field)
                })
                .collect();
        }
        for ((name, field), script) in self.commands.iter().zip(&scripts.run) {
            let key = CommandField::Run(name.clone());
            let value = Some(script.command.as_str());
            set_unless_typing(field, &mut self.drafts, (&key, pending), value, window, cx);
        }
    }

    /// Empties the new script's fields once `scripts`, the file read, holds
    /// what Add sent, unless they hold something else by then. A write that
    /// failed leaves them as typed.
    fn clear_added(&mut self, scripts: &Scripts, window: &mut Window, cx: &mut Context<'_, Self>) {
        let landed = |added: &mut RunScript| {
            scripts
                .run
                .iter()
                .any(|script| script.name == added.name && script.command == added.command)
        };
        let Some(added) = self.adding.take_if(landed) else {
            return;
        };
        if text_value(&self.new_name.read(cx).value()) != Some(added.name)
            || text_value(&self.new_command.read(cx).value()) != Some(added.command)
        {
            return;
        }
        self.new_name
            .update(cx, |field, cx| field.set_value("", window, cx));
        self.new_command
            .update(cx, |field, cx| field.set_value("", window, cx));
    }

    /// Writes `next`, made from the read shown, onto the Workspace read,
    /// when it changed anything.
    fn write(&mut self, next: Option<Scripts>, cx: &mut Context<'_, Self>) {
        let (Some(next), Some(base)) = (next, self.scripts(cx)) else {
            return;
        };
        if repeats(self.sent.as_ref(), self.state.read(cx).pending(), &next) {
            return;
        }
        self.sent = Some(next.clone());
        self.state
            .update(cx, |state, cx| state.write_scripts(base, next, cx));
    }

    /// Writes what was typed in the setup field, or the archive's when
    /// `setup` is false, when it differs from the file. A field left
    /// untouched writes nothing: an explicit blank shows as empty too, and
    /// writing `None` would remove it.
    fn commit_lifecycle(&mut self, setup: bool, cx: &mut Context<'_, Self>) {
        let Some(scripts) = self.scripts(cx) else {
            return;
        };
        let (field, current) = if setup {
            (&self.setup, &scripts.setup)
        } else {
            (&self.archive, &scripts.archive)
        };
        let text = field.read(cx).value().to_string();
        let same = text.trim() == current.as_deref().unwrap_or_default().trim();
        let key = if setup {
            CommandField::Setup
        } else {
            CommandField::Archive
        };
        let landed = same && !self.state.read(cx).pending();
        if !self.drafts.unsaved(&key, landed) {
            return;
        }
        let typed = text_value(&text);
        let mut next = scripts.clone();
        if setup {
            next.setup = typed;
        } else {
            next.archive = typed;
        }
        self.write((next != scripts).then_some(next), cx);
    }

    /// Writes what was typed in the field of the run script `name`, when it
    /// differs from the file.
    fn commit_command(&mut self, name: &str, cx: &mut Context<'_, Self>) {
        let (Some(scripts), Some((_, field))) = (
            self.scripts(cx),
            self.commands.iter().find(|(kept, _)| kept == name),
        ) else {
            return;
        };
        let Some(index) = scripts.run.iter().position(|script| script.name == name) else {
            return;
        };
        let typed = field.read(cx).value().to_string();
        let same = typed.trim() == scripts.run[index].command.trim();
        let landed = same && !self.state.read(cx).pending();
        if !self
            .drafts
            .unsaved(&CommandField::Run(name.to_owned()), landed)
        {
            return;
        }
        self.write(with_command(&scripts, index, &typed), cx);
    }

    /// Adds the new script, keeping its text in the fields until the file
    /// read holds it, or says under the row why it can't.
    fn add(&mut self, cx: &mut Context<'_, Self>) {
        let Some(scripts) = self.scripts(cx) else {
            return;
        };
        let name = self.new_name.read(cx).value().to_string();
        let command = self.new_command.read(cx).value().to_string();
        self.refused = crate::model::settings::repo::add_refusal(&scripts, &name, &command);
        cx.notify();
        let next = with_new(&scripts, &name, &command);
        if let Some(next) = &next {
            self.adding = next.run.last().cloned();
        }
        self.write(next, cx);
    }

    /// The Writes to row.
    fn writes_to(&self, targets: &[Target], disabled: bool, cx: &Context<'_, Self>) -> AnyElement {
        let state = self.state.clone();
        let chosen = self.state.read(cx).workspace();
        let picker = target_picker(
            "scripts-writes-to",
            targets,
            chosen,
            disabled,
            move |id, _, cx| {
                state.update(cx, |state, cx| state.read_from(Some(id), cx));
            },
        );
        let (label, description) = words::WRITES_TO;
        group(
            vec![setting_row(
                label,
                Some(description.into()),
                picker,
                &RowState::default(),
                cx,
            )],
            cx,
        )
        .into_any_element()
    }

    /// The setup, archive, run mode and run-after-setup rows.
    fn lifecycle(
        &self,
        view: &RepoSettingsView,
        locked: bool,
        cx: &Context<'_, Self>,
    ) -> AnyElement {
        let off = self.state.read(cx).pending() || locked;
        let rows = vec![
            self.command_row(view, RepoKey::SetupScript, off, cx),
            self.command_row(view, RepoKey::ArchiveScript, off, cx),
            rows::run_mode(view, off, cx),
            rows::auto_run(view, off, cx),
        ];
        section(words::LIFECYCLE.get(), None, group(rows, cx), cx).into_any_element()
    }

    /// The row of `key`, the setup or archive script, in `view`, with where
    /// its command comes from under it; its field is off when `off`. The
    /// field is as wide as the selects under it, so the column has one edge.
    fn command_row(
        &self,
        view: &RepoSettingsView,
        key: RepoKey,
        off: bool,
        cx: &Context<'_, Self>,
    ) -> AnyElement {
        let (id, path, (label, description), input) = if key == RepoKey::SetupScript {
            let id = "scripts-setup-layers";
            (id, "$.scripts.setup", words::SETUP, &self.setup)
        } else {
            let id = "scripts-archive-layers";
            (id, "$.scripts.archive", words::ARCHIVE, &self.archive)
        };
        let shown = row(view, key);
        let open = self.open.contains(&key);
        let toggle = layers_button(id, &shown, open)
            .on_click(cx.listener(move |this, _, _, cx| {
                if !this.open.remove(&key) {
                    this.open.insert(key);
                }
                cx.notify();
            }))
            .into_any_element();
        let mut state = summarised_state(self.state.read(cx).pending());
        state.problem = problem(view, path);
        key_row(
            label.get(),
            description.get(),
            layered_control(
                &shown,
                field(command_input(input, off, cx), LIFECYCLE_WIDTH),
                LIFECYCLE_WIDTH,
                cx,
            ),
            &state,
            below(&shown, open, toggle, cx),
            cx,
        )
    }

    /// The run scripts, the default's picker and the new script's row.
    fn run_scripts(
        &self,
        view: &RepoSettingsView,
        off: bool,
        cx: &Context<'_, Self>,
    ) -> AnyElement {
        let mut rows: Vec<AnyElement> = view
            .scripts
            .run
            .iter()
            .enumerate()
            .zip(&self.commands)
            .map(|((index, script), (_, command))| {
                rows::run_script(view, index, script, command, off, cx)
            })
            .collect();
        if rows.is_empty() {
            rows.push(
                h_flex()
                    .px_4()
                    .py_2()
                    .child(note(words::NO_RUN_SCRIPTS, cx))
                    .into_any_element(),
            );
        } else {
            rows.push(rows::default_script(view, off, cx));
        }
        rows.push(self.new_script(off, cx));
        section(
            words::RUN_SCRIPTS.get(),
            Some(words::RUN_SCRIPTS_LINE.get()),
            group(rows, cx),
            cx,
        )
        .into_any_element()
    }

    /// The row that adds a run script, disabled when `off`.
    fn new_script(&self, off: bool, cx: &Context<'_, Self>) -> AnyElement {
        let control = h_flex()
            .gap_2()
            .flex_wrap()
            .child(field(
                Input::new(&self.new_name).dense().disabled(off),
                NAME_WIDTH,
            ))
            .child(field(
                command_input(&self.new_command, off, cx),
                COMMAND_WIDTH,
            ))
            .child(
                Button::new("scripts-add")
                    .dense()
                    .outline()
                    .label(words::ADD)
                    .disabled(off)
                    .on_click(cx.listener(|this, _, _, cx| this.add(cx))),
            )
            .into_any_element();
        let state = RowState {
            problem: self.refused.map(SharedString::from),
            ..RowState::default()
        };
        setting_row(
            words::ADD_SCRIPT.0,
            Some(words::ADD_SCRIPT.1.into()),
            control,
            &state,
            cx,
        )
    }
}

/// A command field's state: one line tall until its script holds more, so a
/// script keeps its line breaks. Enter commits and Shift+Enter breaks a line.
/// `placeholder` is what the empty field says.
fn script_state<T: Into<SharedString>>(
    window: &mut Window,
    cx: &mut Context<'_, TextareaState>,
    placeholder: impl Fn() -> T + 'static,
) -> TextareaState {
    TextareaState::new(window, cx)
        .auto_grow(1, SCRIPT_ROWS)
        .submit_on_enter(true)
        .placeholder_following(window, cx, placeholder)
}

/// A command's field over `input`: in the code face, as the line in effect
/// over it shows the command. `off` disables it.
pub(super) fn command_input(input: &Entity<TextareaState>, off: bool, cx: &gpui::App) -> Textarea {
    Textarea::new(input)
        .small()
        .disabled(off)
        .font_family(cx.theme().mono_font_family.clone())
}

/// What the file's diagnostics at `path` say, under its row.
fn problem(view: &RepoSettingsView, path: &str) -> Option<SharedString> {
    let texts: Vec<String> = diagnostics_under(view, path)
        .map(|diagnostic| config_diag::toml_text(&diagnostic.code))
        .collect();
    let parts: Vec<&str> = texts.iter().map(String::as_str).collect();
    (!parts.is_empty()).then(|| ensemblr_lang::join_sentences(&parts).into())
}

/// Sets `field` to `value`, the file's, unless it holds an edit of `drafts`
/// under the key of `at`, whose flag says a request is on its way, or the
/// user is typing in it.
fn set_unless_typing(
    field: &Entity<TextareaState>,
    drafts: &mut Drafts<CommandField>,
    at: (&CommandField, bool),
    value: Option<&str>,
    window: &mut Window,
    cx: &mut Context<'_, ScriptsPane>,
) {
    let (key, pending) = at;
    let value = value.unwrap_or_default();
    let text = field.read(cx).value();
    let landed = !pending && text.trim() == value.trim();
    let draft = drafts.unsaved(key, landed);
    let typing = field.read(cx).focus_handle(cx).is_focused(window);
    if !draft && !typing && text != value {
        field.update(cx, |field, cx| {
            field.set_value(value.to_owned(), window, cx);
        });
    }
}

/// Runs `commit` when the user presses Enter in `field` or leaves it, and
/// marks the draft at `key` as they type in it, in `window` through `cx`.
/// Returns the subscription that does both.
fn commit_on_leave(
    field: &Entity<TextareaState>,
    key: CommandField,
    window: &mut Window,
    cx: &mut Context<'_, ScriptsPane>,
    commit: impl Fn(&mut ScriptsPane, &mut Context<'_, ScriptsPane>) + 'static,
) -> Subscription {
    cx.subscribe_in(
        field,
        window,
        move |this, _, event: &InputEvent, _, cx| match event {
            InputEvent::Change => this.drafts.typed(key.clone()),
            InputEvent::PressEnter { shift: false, .. } | InputEvent::Blur => commit(this, cx),
            _ => {}
        },
    )
}

impl Render for ScriptsPane {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let state = self.state.read(cx);
        let targets = live_targets(state, cx);
        if state.project().is_some() && targets.is_empty() {
            return column(vec![self.no_workspace(cx)]);
        }
        // Loading or failed, Writes to stays: the way back to another Workspace.
        let view = match loaded(state, cx) {
            Ok(view) => view.clone(),
            Err(empty) => {
                return column(vec![self.writes_to(&targets, state.pending(), cx), empty]);
            }
        };
        let locked = matches!(view.file, RepoFile::Unparseable { .. });
        let workspace = workspace_branch(state, view.workspace, cx);
        let mut sections = vec![
            source(&view, workspace.as_deref(), cx),
            self.writes_to(&targets, state.pending(), cx),
        ];
        sections.extend(last_failure(state, cx));
        sections.push(self.lifecycle(&view, locked, cx));
        sections.push(self.run_scripts(&view, locked || state.pending(), cx));
        column(sections)
    }
}

impl ScriptsPane {
    /// No live Workspace: why the pane writes nowhere, and a way to make
    /// one that the pane then writes to, staying open.
    fn no_workspace(&self, cx: &Context<'_, Self>) -> AnyElement {
        let state = self.state.read(cx);
        let project = state.project();
        let creating = project.is_some_and(|project| state.app().read(cx).is_creating(project));
        let label = if creating {
            words::CREATING_WORKSPACE
        } else {
            words::NEW_WORKSPACE
        };
        let button = Button::new("scripts-new-workspace")
            .dense()
            .outline()
            .icon(IconName::Plus)
            .label(label)
            .disabled(creating || project.is_none())
            .on_click(cx.listener(|this, _, window, cx| this.create_workspace(window, cx)));
        let mut action = v_flex().gap_2().child(on_left(button));
        if let Some(failed) = &self.create_failed {
            action = action.child(refused(failed, cx));
        }
        empty_with_action(
            words::NO_WORKSPACE_TITLE.get(),
            words::NO_WORKSPACE.get(),
            action.into_any_element(),
            cx,
        )
    }

    /// Makes a Workspace in the Project and, once the daemon confirms it,
    /// writes to it; a refusal is said under the button.
    fn create_workspace(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let state = self.state.read(cx);
        let (Some(project), app) = (state.project(), state.app().clone()) else {
            return;
        };
        self.create_failed = None;
        cx.notify();
        let handle = window.window_handle();
        let made = app.update(cx, |app, cx| {
            app.create_workspace_here(project, Some(handle), cx)
        });
        cx.spawn(async move |this, cx| {
            let made = made.await;
            let _gone = this.update(cx, |this, cx| {
                match made {
                    Ok(Some(workspace)) => this
                        .state
                        .update(cx, |state, cx| state.read_from(Some(workspace), cx)),
                    // Another path is making one; it shows up as a target.
                    Ok(None) => {}
                    Err(failed) => this.create_failed = Some(failed.into()),
                }
                cx.notify();
            });
        })
        .detach();
    }
}

#[cfg(test)]
mod write_tests {
    use gpui::{AppContext as _, Entity, TestAppContext, VisualTestContext};
    use gpui_component::input::Enter;

    use super::super::actions::harness::{focus, on_settings, settings_daemon};
    use super::ScriptsPane;
    use crate::model::settings::Pane;
    use crate::model::workspaces::testing::project_id;
    use crate::state::fake_daemon::{FakeDaemon, wait_until};
    use crate::state::repo_settings::RepoSettings;

    /// The pane on `fake` in a window of `cx`, once it has read the file, and
    /// the runtime its client runs on.
    fn pane<'a>(
        fake: &FakeDaemon,
        cx: &'a mut TestAppContext,
    ) -> (
        Entity<ScriptsPane>,
        &'a mut VisualTestContext,
        tokio::runtime::Runtime,
    ) {
        let (app, runtime) = on_settings(fake, Pane::RepoScripts, cx);
        let state = cx.new(|cx| RepoSettings::new(app, Some(project_id(1)), cx));
        let (pane, cx) = cx.add_window_view(|window, cx| ScriptsPane::new(state, window, cx));
        wait_until(cx, |cx| {
            pane.read_with(cx, |pane, cx| {
                pane.scripts(cx).is_some() && !pane.state.read(cx).pending()
            })
        });
        (pane, cx, runtime)
    }

    /// Waits in `cx` for `fake`'s `count`th write to be answered and read
    /// back into `pane`.
    fn answered(
        fake: &FakeDaemon,
        pane: &Entity<ScriptsPane>,
        count: usize,
        cx: &mut VisualTestContext,
    ) {
        wait_until(cx, |cx| {
            fake.requests("write_scripts").len() == count
                && !pane.read_with(cx, |pane, cx| pane.state.read(cx).pending())
        });
        cx.run_until_parked();
    }

    /// Types `web` and `npm start` into the new script's fields and adds it.
    fn add_web(pane: &Entity<ScriptsPane>, cx: &mut VisualTestContext) {
        let (name, command) = pane.read_with(cx, |pane, _| {
            (pane.new_name.clone(), pane.new_command.clone())
        });
        focus(&name, cx);
        cx.simulate_input("web");
        focus(&command, cx);
        cx.simulate_input("npm start");
        cx.dispatch_action(Enter {
            secondary: false,
            shift: false,
        });
        cx.run_until_parked();
    }

    /// What the new script's name and command fields hold.
    fn new_script(pane: &Entity<ScriptsPane>, cx: &mut VisualTestContext) -> (String, String) {
        pane.read_with(cx, |pane, cx| {
            (
                pane.new_name.read(cx).value().to_string(),
                pane.new_command.read(cx).value().to_string(),
            )
        })
    }

    #[gpui::test]
    fn an_add_empties_its_fields_once_the_file_holds_it(cx: &mut TestAppContext) {
        let fake = settings_daemon(true);
        let (pane, cx, _runtime) = pane(&fake, cx);

        add_web(&pane, cx);
        answered(&fake, &pane, 1, cx);

        assert_eq!(new_script(&pane, cx), (String::new(), String::new()));
    }

    #[gpui::test]
    fn a_refused_write_keeps_what_was_typed(cx: &mut TestAppContext) {
        let fake = settings_daemon(false);
        let (pane, cx, _runtime) = pane(&fake, cx);

        add_web(&pane, cx);
        answered(&fake, &pane, 1, cx);
        assert_eq!(
            new_script(&pane, cx),
            ("web".to_owned(), "npm start".to_owned())
        );

        let (setup, name) =
            pane.read_with(cx, |pane, _| (pane.setup.clone(), pane.new_name.clone()));
        focus(&setup, cx);
        cx.simulate_input("just setup");
        focus(&name, cx);
        answered(&fake, &pane, 2, cx);
        setup.read_with(cx, |setup, _| assert_eq!(setup.value(), "just setup"));
    }
}
