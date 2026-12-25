//! Repository → Scripts: `[scripts]` written onto the live Workspace named
//! in Writes to, with a diagnostic per key; with none live, why not (phase
//! 15 §1.10, Builder A; Ensemblr 0.2 ADR 0070: the app never writes the
//! Project's checkout). Every change writes the whole `[scripts]` at once,
//! as the file read has it with that one change, and the pane reads the
//! file again.

use std::collections::BTreeSet;

use ensemblr_client::settings::{RepoFile, RepoKey, RepoSettingsView};
use ensemblr_core::settings::Scripts;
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

/// The pane.
pub(in super::super) struct ScriptsPane {
    state: Entity<RepoSettings>,
    setup: Entity<TextareaState>,
    archive: Entity<TextareaState>,
    /// Each run script's command field, by its name.
    commands: Vec<(String, Entity<TextareaState>)>,
    new_name: Entity<InputState>,
    new_command: Entity<TextareaState>,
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
    window: &mut Window,
    cx: &mut Context<'_, ScriptsPane>,
) {
    if matches!(event, InputEvent::PressEnter { shift: false, .. }) {
        pane.add(window, cx);
    }
}

impl ScriptsPane {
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
            // The live Workspaces and the empty state's Creating… are the app's.
            cx.observe(&app, |_, _, cx| cx.notify()),
            cx.observe_in(&state, window, |this, _, window, cx| this.sync(window, cx)),
            commit_on_leave(&setup, window, cx, |this, cx| {
                this.commit_lifecycle(true, cx);
            }),
            commit_on_leave(&archive, window, cx, |this, cx| {
                this.commit_lifecycle(false, cx);
            }),
            // Enter in either new-script field adds it, as Add does.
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

    /// Puts the file's commands in the fields the user isn't typing in, and
    /// gives each run script a field.
    fn sync(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let Some(scripts) = self.scripts(cx) else {
            return;
        };
        set_unless_typing(&self.setup, scripts.setup.as_deref(), window, cx);
        set_unless_typing(&self.archive, scripts.archive.as_deref(), window, cx);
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
                .enumerate()
                .map(|(index, script)| {
                    let field = cx.new(|cx| {
                        script_state(window, cx, || words::NO_COMMAND)
                            .default_value(script.command.clone())
                    });
                    self.subscriptions.push(commit_on_leave(
                        &field,
                        window,
                        cx,
                        move |this, cx| this.commit_command(index, cx),
                    ));
                    (script.name.clone(), field)
                })
                .collect();
        }
        for ((_, field), script) in self.commands.iter().zip(&scripts.run) {
            set_unless_typing(field, Some(&script.command), window, cx);
        }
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
        // Leaving a field untouched writes nothing: an explicit blank shows
        // as empty too, and `None` would remove it.
        if text.trim() == current.as_deref().unwrap_or_default().trim() {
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

    fn commit_command(&mut self, index: usize, cx: &mut Context<'_, Self>) {
        let (Some(scripts), Some((_, field))) = (self.scripts(cx), self.commands.get(index)) else {
            return;
        };
        let typed = field.read(cx).value().to_string();
        self.write(with_command(&scripts, index, &typed), cx);
    }

    fn add(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let Some(scripts) = self.scripts(cx) else {
            return;
        };
        let name = self.new_name.read(cx).value().to_string();
        let command = self.new_command.read(cx).value().to_string();
        self.refused = crate::model::settings::repo::add_refusal(&scripts, &name, &command);
        cx.notify();
        let next = with_new(&scripts, &name, &command);
        if next.is_some() {
            self.new_name
                .update(cx, |field, cx| field.set_value("", window, cx));
            self.new_command
                .update(cx, |field, cx| field.set_value("", window, cx));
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

    /// The setup or archive script's row, with where its command comes
    /// from under it.
    fn command_row(
        &self,
        view: &RepoSettingsView,
        key: RepoKey,
        off: bool,
        cx: &Context<'_, Self>,
    ) -> AnyElement {
        let setup = key == RepoKey::SetupScript;
        let shown = row(view, key);
        let open = self.open.contains(&key);
        let id = if setup {
            "scripts-setup-layers"
        } else {
            "scripts-archive-layers"
        };
        let toggle = layers_button(id, &shown, open)
            .on_click(cx.listener(move |this, _, _, cx| {
                if !this.open.remove(&key) {
                    this.open.insert(key);
                }
                cx.notify();
            }))
            .into_any_element();
        let mut state = summarised_state(self.state.read(cx).pending());
        let (path, (label, description), input) = if setup {
            ("$.scripts.setup", words::SETUP, &self.setup)
        } else {
            ("$.scripts.archive", words::ARCHIVE, &self.archive)
        };
        state.problem = problem(view, path);
        key_row(
            label.get(),
            description.get(),
            // The selects' width, so the column has one left edge.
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
                    .on_click(cx.listener(|this, _, window, cx| this.add(window, cx))),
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

/// Sets `field` to `value` unless the user is typing in it.
fn set_unless_typing(
    field: &Entity<TextareaState>,
    value: Option<&str>,
    window: &mut Window,
    cx: &mut Context<'_, ScriptsPane>,
) {
    let value = value.unwrap_or_default();
    let typing = field.read(cx).focus_handle(cx).is_focused(window);
    if !typing && field.read(cx).value() != value {
        field.update(cx, |field, cx| {
            field.set_value(value.to_owned(), window, cx);
        });
    }
}

/// Runs `commit` when the user presses Enter in `field` or leaves it.
fn commit_on_leave(
    field: &Entity<TextareaState>,
    window: &mut Window,
    cx: &mut Context<'_, ScriptsPane>,
    commit: impl Fn(&mut ScriptsPane, &mut Context<'_, ScriptsPane>) + 'static,
) -> Subscription {
    cx.subscribe_in(field, window, move |this, _, event: &InputEvent, _, cx| {
        if matches!(
            event,
            InputEvent::PressEnter { shift: false, .. } | InputEvent::Blur
        ) {
            commit(this, cx);
        }
    })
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
