//! The Add and Edit dialog of a pickup or a scheduled command: its fields, the
//! Workspace it is saved in, and what happens next.

mod fields;

use std::collections::BTreeSet;

use ensemblr_client::AutomationView;
use ensemblr_client::settings::RepoFile;
use ensemblr_core::automation::declaration::Automation;
use ensemblr_core::{AutomationName, WorkspaceId};
use ensemblr_ui::dialog::{self, Dialog, Size};
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::probe::Probe as _;
use gpui::{
    AnyElement, App, AppContext as _, Context, Entity, FocusHandle, Focusable as _, IntoElement,
    ParentElement as _, Render, SharedString, Styled as _, Subscription, Task, Window,
};
use gpui_component::input::{Input, InputEvent, InputState, TextareaState};
use gpui_component::v_flex;

use crate::model::automations::draft::{Change, Draft, Field, Kind, taken_names, turns_off};
use crate::model::automations::rows::block;
use crate::model::settings::repo::Target;
use crate::state::automation_overview::follow_automations;
use crate::state::automations::Automations;
use crate::state::pickup_choices::PickupChoices;
use crate::state::repo_settings::{RepoSettings, SaveFailed, SaveIn};
use crate::strings::automations_page as page_words;
use crate::strings::pickup as words;

/// The fewest lines the prompt's field shows in a low window and in any other,
/// and the most it grows to.
const PROMPT_ROWS: (usize, usize, usize) = (2, 3, 10);

/// The height of everything in a pickup's dialog but the prompt, with the room
/// the dialog keeps from the window's edges, and of one of the prompt's lines.
const OTHER_FIELDS: f32 = 555.;
const LINE: f32 = 20.;

/// The fewest and the most lines the prompt's field shows in a window `height`
/// tall: a low one keeps the fields under it in sight.
fn prompt_rows(height: f32) -> (usize, usize) {
    let (low, usual, most) = PROMPT_ROWS;
    let room = (height - OTHER_FIELDS) / LINE;
    let fits = (low..=most)
        .rev()
        .find(|rows| u8::try_from(*rows).is_ok_and(|rows| f32::from(rows) <= room))
        .unwrap_or(low);
    (usual.min(fits), fits)
}

/// The fewest and the most lines the command's field shows.
const COMMAND_ROWS: (usize, usize) = (1, 10);

/// What a dialog opens on.
pub(super) struct Opened {
    pub(super) settings: Entity<RepoSettings>,
    pub(super) automations: Entity<Automations>,
    pub(super) choices: Entity<PickupChoices>,
    pub(super) kind: Kind,
    pub(super) editing: Option<AutomationName>,
}

/// Opens the dialog for `opened` over `window`.
pub(super) fn open(opened: Opened, window: &mut Window, cx: &mut App) -> Entity<AutomationForm> {
    let view = cx.new(|cx| AutomationForm::new(opened, window, cx));
    dialog::open(Size::Medium, &view, window, cx);
    view
}

/// The dialog.
pub(super) struct AutomationForm {
    target: Opened,
    /// The block the dialog was opened on: the file's, else the merged one.
    before: Option<Automation>,
    /// The Workspace whose file gave it; `None` for the merged one.
    origin: Option<WorkspaceId>,
    /// The merged block as it was then, or as the user was last told it is.
    merged: Option<Automation>,
    /// The Workspace made for a save that was refused, and the block it holds.
    made: Option<(WorkspaceId, Option<Automation>)>,
    pub(super) save_in: SaveIn,
    pub(super) name: Entity<InputState>,
    pub(super) marker: Entity<InputState>,
    pub(super) prompt: Entity<TextareaState>,
    pub(super) command: Entity<TextareaState>,
    pub(super) every: Entity<InputState>,
    pub(super) at_most: Entity<InputState>,
    pub(super) timeout: Entity<InputState>,
    pub(super) batch: bool,
    pub(super) left: BTreeSet<Field>,
    window: gpui::AnyWindowHandle,
    _subscriptions: Vec<Subscription>,
}

/// The block `name` holds in the file of the live Workspace the rows read, and
/// that Workspace.
fn in_file(
    settings: &RepoSettings,
    name: AutomationName,
    cx: &App,
) -> Option<(Automation, WorkspaceId)> {
    let target = super::read_target(settings, cx)?;
    let block = settings.view()?.automations.get(&name)?;
    Some((block.clone(), target.id))
}

/// The daemon's view of `name` in `automations`, which the Base branch
/// declares.
pub(super) fn merged_of<'a>(
    automations: &Entity<Automations>,
    name: AutomationName,
    cx: &'a App,
) -> Option<&'a AutomationView> {
    let list = automations.read(cx).list()?;
    list.automations.iter().find(|view| view.name == name)
}

/// The Workspaces a change can be written to: the live ones, without the one
/// whose file can't be read.
fn writable(settings: &RepoSettings, cx: &App) -> Vec<Target> {
    let unreadable = settings.view().and_then(|view| {
        matches!(view.file, RepoFile::Unparseable { .. })
            .then_some(view.workspace)
            .flatten()
    });
    super::live_targets(settings, cx)
        .into_iter()
        .filter(|target| Some(target.id) != unreadable)
        .collect()
}

impl AutomationForm {
    /// The form `opened` on a new block or on the one being edited.
    fn new(opened: Opened, window: &mut Window, cx: &mut Context<'_, Self>) -> Self {
        let editing = opened.editing;
        let merged = editing.and_then(|name| merged_of(&opened.automations, name, cx).map(block));
        let (before, origin) = editing
            .and_then(|name| in_file(opened.settings.read(cx), name, cx))
            .map_or_else(
                || (merged.clone(), None),
                |(block, from)| (Some(block), Some(from)),
            );
        let draft = match (opened.editing, &before) {
            (Some(name), Some(block)) => Draft::of(name, block),
            _ => Draft::new(opened.kind),
        };
        let settings = opened.settings.read(cx);
        let targets = writable(settings, cx);
        let save_in = origin
            .filter(|from| before != merged && targets.iter().any(|target| target.id == *from))
            .map_or(SaveIn::New, SaveIn::Workspace);
        let mut single = |text: &str, placeholder: &str, window: &mut Window| {
            let (text, placeholder) = (text.to_owned(), placeholder.to_owned());
            cx.new(|cx| {
                InputState::new(window, cx)
                    .default_value(text)
                    .placeholder(placeholder)
            })
        };
        let name = single(&draft.name, "", window);
        let marker = single(&draft.marker, words::MARKER_EXAMPLE.get(), window);
        let every = single(&draft.every, "", window);
        let at_most = single(&draft.at_most, "2", window);
        let timeout = single(&draft.timeout, "", window);
        let mut lines = |text: &str, (least, most): (usize, usize), window: &mut Window| {
            let text = text.to_owned();
            cx.new(|cx| {
                TextareaState::new(window, cx)
                    .auto_grow(least, most)
                    .default_value(text)
            })
        };
        let rows = prompt_rows(f32::from(window.viewport_size().height));
        let prompt = lines(&draft.prompt, rows, window);
        let command = lines(&draft.command, COMMAND_ROWS, window);
        let mut subscriptions: Vec<Subscription> = [
            (&name, Field::Name),
            (&marker, Field::Marker),
            (&every, Field::Every),
            (&at_most, Field::AtMost),
            (&timeout, Field::Timeout),
        ]
        .into_iter()
        .map(|(input, field)| {
            cx.subscribe_in(input, window, move |this: &mut Self, _, event, _, cx| {
                this.typed(field, event, cx);
            })
        })
        .collect();
        for (lines, field) in [(&prompt, Field::Prompt), (&command, Field::Command)] {
            subscriptions.push(cx.subscribe_in(
                lines,
                window,
                move |this: &mut Self, _, event, _, cx| this.typed(field, event, cx),
            ));
        }
        subscriptions.push(cx.observe(&opened.choices, |_, _, cx| cx.notify()));
        subscriptions.push(cx.observe(&opened.settings, |_, _, cx| cx.notify()));
        subscriptions.push(cx.observe(&opened.automations, |_, _, cx| cx.notify()));
        let app = opened.settings.read(cx).app().clone();
        let (following, _) = follow_automations(&app, |_, cx| cx.notify(), cx);
        subscriptions.push(following);
        Self {
            target: opened,
            before,
            origin,
            merged,
            made: None,
            save_in,
            name,
            marker,
            prompt,
            command,
            every,
            at_most,
            timeout,
            batch: draft.batch,
            left: BTreeSet::new(),
            window: window.window_handle(),
            _subscriptions: subscriptions,
        }
    }

    /// Redraws on a change, and marks a field that was left.
    fn typed(&mut self, field: Field, event: &InputEvent, cx: &mut Context<'_, Self>) {
        match event {
            InputEvent::Blur => {
                self.left.insert(field);
                cx.notify();
            }
            InputEvent::Change => cx.notify(),
            _ => {}
        }
    }

    /// The fields as they are now.
    fn draft(&self, cx: &App) -> Draft {
        let value = |input: &Entity<InputState>| input.read(cx).value().to_string();
        Draft {
            kind: self.target.kind,
            name: value(&self.name),
            marker: value(&self.marker),
            prompt: self.prompt.read(cx).value().to_string(),
            command: self.command.read(cx).value().to_string(),
            every: value(&self.every),
            at_most: value(&self.at_most),
            timeout: value(&self.timeout),
            batch: self.batch,
            opened: self.before.as_ref().map(|block| block.action.clone()),
        }
    }

    /// The names another automation already has.
    fn taken(&self, cx: &App) -> BTreeSet<String> {
        let settings = self.target.settings.read(cx);
        let empty = std::collections::BTreeMap::new();
        let view = super::read_target(settings, cx).and(settings.view());
        taken_names(
            self.target.automations.read(cx).list(),
            view.map_or(&empty, |view| &view.automations),
            view.into_iter()
                .flat_map(|view| view.diagnostics.iter())
                .map(|diagnostic| diagnostic.path.as_str()),
            self.target.editing,
        )
    }

    /// The change the dialog would write, once every field is good.
    ///
    /// | The block came from | It is saved in | What must be there |
    /// | --- | --- | --- |
    /// | the file of a Workspace | that Workspace | exactly that block |
    /// | the file of a Workspace | another or a new one | the merged block, or none when none is merged |
    /// | the Base branch | any Workspace | the merged block |
    /// | nowhere: a new automation | any Workspace | none |
    ///
    /// The Workspace made for a save it then refused is expected to hold what
    /// the user was told it does.
    pub(super) fn change(&self, cx: &App) -> Option<Change> {
        let (name, built) = self.draft(cx).built(&self.taken(cx))?;
        let expected = match (self.origin, self.save_in) {
            (Some(origin), SaveIn::Workspace(into)) if origin == into => self.before.clone(),
            (_, SaveIn::Workspace(into)) => self
                .made
                .as_ref()
                .filter(|(made, _)| *made == into)
                .map_or_else(|| self.merged.clone(), |(_, held)| held.clone()),
            (_, SaveIn::New) => self.merged.clone(),
        };
        Some(Change {
            name,
            block: Some(built),
            expected,
        })
    }

    /// The daemon's view of the automation being edited.
    fn merged<'a>(&self, cx: &'a App) -> Option<&'a AutomationView> {
        merged_of(&self.target.automations, self.target.editing?, cx)
    }

    /// Why the block being edited can't go into a new Workspace: the Base
    /// branch, which that forks from, holds another one than the form knows.
    /// From then on it knows that one, so saving again replaces it.
    fn base_changed(&mut self, cx: &App) -> Option<SharedString> {
        let name = self.target.editing?;
        self.target.automations.read(cx).list()?;
        let now = self.merged(cx).map(block);
        (now != self.merged).then(|| {
            self.merged = now;
            page_words::form_base_changed(name.as_str()).into()
        })
    }

    /// What to say of `failed`, a save into `into`: a block that isn't the one
    /// edited gets the way on. What a new Workspace held is expected of that one
    /// from then on.
    fn why(&mut self, failed: SaveFailed, into: SaveIn, cx: &App) -> SharedString {
        let Some(name) = self.target.editing.filter(|_| failed.changed) else {
            return failed.why;
        };
        match into {
            SaveIn::New => {
                self.made = failed.made.map(|made| (made, failed.held));
                page_words::form_base_changed(name.as_str())
            }
            SaveIn::Workspace(id) => {
                let targets = writable(self.target.settings.read(cx), cx);
                page_words::form_other_block(&workspace_name(&targets, id), name.as_str())
            }
        }
        .into()
    }

    /// What happens after it is saved.
    fn next_line(&self, cx: &Context<'_, Self>) -> String {
        let settings = self.target.settings.read(cx);
        let targets = writable(settings, cx);
        let workspace = match self.save_in {
            SaveIn::New => None,
            SaveIn::Workspace(id) => Some(workspace_name(&targets, id)),
        };
        if self.target.editing.is_none() {
            return page_words::form_next(workspace.as_deref());
        }
        if turns_off(&self.draft(cx), self.merged(cx)) {
            return page_words::form_again(workspace.as_deref());
        }
        words::saved_in(workspace.as_deref())
    }

    /// Whether a Workspace is being made for this dialog.
    fn creating(&self, cx: &App) -> bool {
        let settings = self.target.settings.read(cx);
        self.save_in == SaveIn::New
            && settings
                .project()
                .is_some_and(|project| settings.app().read(cx).is_creating(project))
    }
}

/// The name of the Workspace `id` among `targets`.
fn workspace_name(targets: &[Target], id: WorkspaceId) -> String {
    targets
        .iter()
        .find(|target| target.id == id)
        .map(|target| target.name.clone())
        .unwrap_or_default()
}

impl Render for AutomationForm {
    /// The fields of the dialog's kind.
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let name = self.target.editing.is_none().then(|| {
            let input = Input::new(&self.name).dense().into_any_element();
            self.field(Field::Name, words::FORM_NAME.get(), input, Vec::new(), cx)
        });
        let fields = match self.target.kind {
            Kind::Pickup => self.pickup_fields(cx),
            Kind::Command => self.command_fields(cx),
        };
        v_flex()
            .probe("automation-form")
            .gap_4()
            .children(self.issues_from(cx))
            .children(name)
            .children(fields)
    }
}

impl Dialog for AutomationForm {
    /// What is added or edited.
    fn title(&self, _cx: &Context<'_, Self>) -> Option<SharedString> {
        Some(match (self.target.editing, self.target.kind) {
            (Some(name), _) => words::form_edit_title(name.as_str()).into(),
            (None, Kind::Pickup) => words::FORM_ADD_TITLE.get().into(),
            (None, Kind::Command) => page_words::FORM_COMMAND_TITLE.get().into(),
        })
    }

    /// Add or Save, or what a save is doing.
    fn button(&self, cx: &Context<'_, Self>) -> Option<SharedString> {
        let label = if dialog::working(cx.entity_id()) {
            if self.creating(cx) {
                page_words::CREATING.get()
            } else {
                words::FORM_SAVING.get()
            }
        } else if self.target.editing.is_some() {
            words::FORM_SAVE.get()
        } else {
            words::FORM_ADD.get()
        };
        Some(label.into())
    }

    /// Where the change is saved.
    fn over_buttons(&self, cx: &Context<'_, Self>) -> Option<AnyElement> {
        Some(self.save_in_field(cx))
    }

    /// Only once every field is good.
    fn ready(&self, cx: &Context<'_, Self>) -> bool {
        self.change(cx).is_some()
    }

    /// The first field the user can change.
    fn first(&self, cx: &App) -> Option<FocusHandle> {
        Some(match (self.target.editing, self.target.kind) {
            (None, _) => self.name.focus_handle(cx),
            (Some(_), Kind::Pickup) => self.marker.focus_handle(cx),
            (Some(_), Kind::Command) => self.command.focus_handle(cx),
        })
    }

    /// Writes the fields into the picked Workspace, or a new one.
    ///
    /// # Returns
    ///
    /// Whether the dialog closes: not while a field is wrong.
    ///
    /// # Errors
    ///
    /// Why nothing was saved, in words. A Workspace made before the write was
    /// refused is the one picked from then on.
    fn submit(
        &mut self,
        _window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Task<Result<bool, SharedString>> {
        let Some(change) = self.change(cx) else {
            return Task::ready(Ok(false));
        };
        let (into, window) = (self.save_in, self.window);
        if into == SaveIn::New
            && let Some(changed) = self.base_changed(cx)
        {
            return Task::ready(Err(changed));
        }
        let written = self.target.settings.update(cx, |settings, cx| {
            settings.save_automation(into, change, Some(window), cx)
        });
        cx.spawn(async move |this, cx| match written.await {
            Ok(_) => Ok(true),
            Err(failed) => {
                let why = failed.why.clone();
                let said = this.update(cx, |this, cx| {
                    if let Some(made) = failed.made {
                        this.save_in = SaveIn::Workspace(made);
                        cx.notify();
                    }
                    this.why(failed, into, cx)
                });
                Err(said.unwrap_or(why))
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::prompt_rows;

    #[test]
    fn a_low_window_gives_the_prompt_two_lines_and_a_tall_one_ten() {
        assert_eq!(prompt_rows(600.), (2, 2));
        assert_eq!(prompt_rows(660.), (3, 5));
        assert_eq!(prompt_rows(800.), (3, 10));
    }
}
