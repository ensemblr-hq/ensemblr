//! Adding and editing a pickup: its name, the ready marker with the trackers'
//! statuses and labels to choose from, the prompt, how often, how many at once
//! and whether one Session takes them all. Each field says its problem once it
//! was left, by the checks the settings parser makes; the write goes to the
//! picked Workspace's file.

use std::collections::BTreeSet;

use ensemblr_core::automation::declaration::Automation;
use ensemblr_core::automation::pickup::PickupSettings;
use ensemblr_core::forge::Forge;
use ensemblr_core::integrations::IssueSource;
use ensemblr_core::{AutomationName, WorkspaceId};
use ensemblr_ui::dialog::{self, Dialog, Size};
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::probe::Probe as _;
use ensemblr_ui::settings_parts::choices::{Pick, PickGroup, grouped_pick_button};
use ensemblr_ui::settings_parts::note;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::{
    AnyElement, App, AppContext as _, Context, Entity, FocusHandle, Focusable as _, IntoElement,
    ParentElement as _, Render, SharedString, Styled as _, Subscription, Task, Window, div,
};
use gpui_component::button::Button;
use gpui_component::input::{Input, InputEvent, InputState, Textarea, TextareaState};
use gpui_component::switch::Switch;
use gpui_component::{ActiveTheme as _, h_flex, v_flex};

use crate::model::pickup::{self, Draft, Field, taken_names};
use crate::model::pickup_choices::{
    Links, Marker, MarkerGroup, Sources, marker_groups, marker_kind, missing,
};
use crate::state::automations::Automations;
use crate::state::pickup_choices::PickupChoices;
use crate::state::repo_settings::RepoSettings;
use crate::strings::pickup as words;

/// The most lines the prompt grows to before it scrolls.
const PROMPT_ROWS: (usize, usize) = (3, 10);

/// What the dialog edits and where it writes.
pub(super) struct Target {
    pub(super) settings: Entity<RepoSettings>,
    pub(super) automations: Entity<Automations>,
    pub(super) choices: Entity<PickupChoices>,
    /// The Workspace's name.
    pub(super) workspace: String,
    /// The block edited; `None` adds one.
    pub(super) editing: Option<AutomationName>,
}

/// Opens the dialog for `target`.
pub(super) fn open(target: Target, window: &mut Window, cx: &mut App) -> Entity<PickupForm> {
    let view = cx.new(|cx| PickupForm::new(target, window, cx));
    dialog::open(Size::Medium, &view, window, cx);
    view
}

/// The dialog.
pub(super) struct PickupForm {
    target: Target,
    /// The Workspace the dialog opened on: the only one it writes to.
    workspace: Option<WorkspaceId>,
    /// The edited block as the file held it when the dialog opened; `None`
    /// adds one.
    opened: Option<Automation>,
    pub(super) name: Entity<InputState>,
    pub(super) marker: Entity<InputState>,
    pub(super) prompt: Entity<TextareaState>,
    pub(super) every: Entity<InputState>,
    pub(super) at_most: Entity<InputState>,
    /// Whether one Session takes all ready issues.
    pub(super) batch: bool,
    /// The fields the user has left, whose problems show.
    pub(super) left: BTreeSet<Field>,
    _subscriptions: Vec<Subscription>,
}

/// The Workspace the picked file was read from and, when a block is edited,
/// that block as the file holds it.
fn opened(target: &Target, cx: &App) -> (Option<WorkspaceId>, Option<Automation>) {
    let Some(view) = target.settings.read(cx).view() else {
        return (None, None);
    };
    let block = target
        .editing
        .and_then(|name| view.pickup.pickups.get(&name).cloned());
    (view.workspace, block)
}

/// The draft the block `editing` of the picked file fills the form with.
fn draft_of(target: &Target, cx: &App) -> Draft {
    target
        .editing
        .and_then(|name| {
            let view = target.settings.read(cx).view()?;
            view.pickup
                .pickups
                .get(&name)
                .map(|block| Draft::of(name, block))
        })
        .unwrap_or_else(Draft::new)
}

impl PickupForm {
    /// The dialog for `target`, filled from the block it edits.
    fn new(target: Target, window: &mut Window, cx: &mut Context<'_, Self>) -> Self {
        let draft = draft_of(&target, cx);
        let mut single = |text: &str, placeholder: &str, window: &mut Window| {
            let (text, placeholder) = (text.to_owned(), placeholder.to_owned());
            cx.new(|cx| {
                InputState::new(window, cx)
                    .default_value(text)
                    .placeholder(placeholder)
            })
        };
        let name = single(&draft.name, "", window);
        let marker = single(&draft.marker, "", window);
        let every = single(&draft.every, "", window);
        let at_most = single(&draft.at_most, "2", window);
        let prompt = {
            let text = draft.prompt.clone();
            cx.new(|cx| {
                TextareaState::new(window, cx)
                    .auto_grow(PROMPT_ROWS.0, PROMPT_ROWS.1)
                    .default_value(text)
            })
        };
        let mut subscriptions: Vec<Subscription> = [
            (&name, Field::Name),
            (&marker, Field::Marker),
            (&every, Field::Every),
            (&at_most, Field::AtMost),
        ]
        .into_iter()
        .map(|(input, field)| {
            cx.subscribe_in(input, window, move |this: &mut Self, _, event, _, cx| {
                this.typed(field, event, cx);
            })
        })
        .collect();
        subscriptions.push(
            cx.subscribe_in(&prompt, window, |this: &mut Self, _, event, _, cx| {
                this.typed(Field::Prompt, event, cx);
            }),
        );
        subscriptions.push(cx.observe(&target.choices, |_, _, cx| cx.notify()));
        subscriptions.push(cx.observe(&target.settings, |_, _, cx| cx.notify()));
        let (workspace, opened) = opened(&target, cx);
        Self {
            target,
            workspace,
            opened,
            name,
            marker,
            prompt,
            every,
            at_most,
            batch: draft.batch,
            left: BTreeSet::new(),
            _subscriptions: subscriptions,
        }
    }

    /// Redraws as a field is typed in, and marks it left once focus leaves.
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

    /// The fields' text.
    fn draft(&self, cx: &App) -> Draft {
        let value = |input: &Entity<InputState>| input.read(cx).value().to_string();
        Draft {
            name: value(&self.name),
            marker: value(&self.marker),
            prompt: self.prompt.read(cx).value().to_string(),
            every: value(&self.every),
            at_most: value(&self.at_most),
            batch: self.batch,
        }
    }

    /// The names a block can't take.
    fn taken(&self, cx: &App) -> BTreeSet<String> {
        let Some(view) = self.target.settings.read(cx).view() else {
            return BTreeSet::new();
        };
        taken_names(
            self.target.automations.read(cx).list(),
            &view.pickup,
            view.diagnostics
                .iter()
                .map(|diagnostic| diagnostic.path.as_str()),
            self.target.editing,
        )
    }

    /// Whether the file is no longer the one the fields were filled from:
    /// another Workspace is picked, or the edited block changed or went.
    fn stale(&self, cx: &App) -> bool {
        self.target.settings.read(cx).view().is_some_and(|view| {
            view.workspace != self.workspace
                || self
                    .target
                    .editing
                    .is_some_and(|name| view.pickup.pickups.get(&name) != self.opened.as_ref())
        })
    }

    /// What the file holds now and what it holds once the fields are written
    /// over that; `None` while a field has a problem, or once the form is
    /// [`Self::stale`], so a change the user hasn't seen is never written over.
    pub(super) fn next(&self, cx: &App) -> Option<(PickupSettings, PickupSettings)> {
        if self.stale(cx) {
            return None;
        }
        let was = self.target.settings.read(cx).view()?.pickup.clone();
        let (name, block) = self.draft(cx).built(&self.taken(cx))?;
        let next = pickup::with_pickup(&was, name, block);
        Some((was, next))
    }

    /// A field: its label over `control`, then its problem once it was left,
    /// then `notes`.
    fn field(
        &self,
        field: Field,
        label: &'static str,
        control: AnyElement,
        notes: Vec<AnyElement>,
        cx: &Context<'_, Self>,
    ) -> AnyElement {
        let problem = self
            .left
            .contains(&field)
            .then(|| self.draft(cx).problem(field, &self.taken(cx)))
            .flatten()
            .map(|problem| {
                div()
                    .text_small()
                    .text_color(ensemblr_ui::theme::hues(cx).failed_text)
                    .child(words::problem(problem))
            });
        v_flex()
            .gap_1()
            .child(div().text_body().child(label))
            .child(
                div()
                    .probe(format!("pickup-field-{field:?}"))
                    .child(control),
            )
            .children(problem)
            .children(notes)
            .into_any_element()
    }

    /// The Issue links this pickup would go by: those picked in the app, else
    /// the picked file's scope.
    pub(super) fn links(&self, cx: &App) -> Links {
        let settings = self.target.settings.read(cx);
        let scope = settings.view().map(|view| view.pickup.scope.clone());
        let list = self.target.automations.read(cx).list();
        let links = list.map_or(&[][..], |list| &list.links);
        Links::of(&scope.unwrap_or_default(), links)
    }

    /// The marker's Choose menu, a group per tracker.
    fn choose(&self, sources: &Sources, cx: &Context<'_, Self>) -> AnyElement {
        let groups = marker_groups(sources, &self.links(cx));
        let names: Vec<String> = groups
            .iter()
            .flat_map(|group| group.markers.iter().map(|marker| marker.name.clone()))
            .collect();
        let chosen = self.marker.read(cx).value().to_string();
        let picks: Vec<PickGroup> = groups
            .iter()
            .map(|group| menu_group(group, &chosen))
            .collect();
        let marker = self.marker.clone();
        let form = cx.entity().downgrade();
        grouped_pick_button(
            Button::new("pickup-marker-choose")
                .dense()
                .outline()
                .probe("pickup-marker-choose")
                .label(words::CHOOSE.get()),
            false,
            picks,
            move |index, window, cx| {
                let Some(name) = names.get(index).cloned() else {
                    return;
                };
                marker.update(cx, |input, cx| input.set_value(name, window, cx));
                let _gone = form.update(cx, |form, cx| {
                    form.left.insert(Field::Marker);
                    cx.notify();
                });
            },
        )
        .into_any_element()
    }

    /// The marker field: the box, the menu and what the name is missing from.
    fn marker_field(&self, cx: &Context<'_, Self>) -> AnyElement {
        let sources = self.target.choices.read(cx).sources();
        let links = self.links(cx);
        let control = h_flex()
            .gap_2()
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(Input::new(&self.marker).dense()),
            )
            .child(self.choose(sources, cx))
            .into_any_element();
        let typed = self.marker.read(cx).value();
        let notes = missing(sources, &links, &typed)
            .iter()
            .map(|lack| note(words::missing(lack), cx).into_any_element())
            .collect();
        let kind = marker_kind(sources, &links);
        self.field(Field::Marker, words::marker_label(kind), control, notes, cx)
    }

    /// The switch that batches the ready issues, over what it does.
    fn batch_field(&self, cx: &Context<'_, Self>) -> AnyElement {
        let switch = Switch::new("pickup-batch")
            .label(words::FORM_BATCH.get())
            .checked(self.batch)
            .on_click(cx.listener(|this, on: &bool, _, cx| {
                this.batch = *on;
                cx.notify();
            }));
        v_flex()
            .gap_1()
            .child(h_flex().child(div().probe("pickup-batch").child(switch)))
            .child(note(words::batch_help(), cx))
            .into_any_element()
    }

    /// Whether saving turns the merged pickup off once the change is merged.
    fn turns_off(&self, cx: &App) -> bool {
        let automations = self.target.automations.read(cx);
        let merged = automations.list().map(pickup::merged_blocks);
        let view = self
            .target
            .editing
            .and_then(|name| merged.as_ref()?.get(&name).map(|(_, view)| *view));
        pickup::turns_off(&self.draft(cx), view)
    }
}

/// A tracker's group as the menu draws it.
fn menu_group(group: &MarkerGroup, chosen: &str) -> PickGroup {
    let heading = match group.source {
        IssueSource::Github => words::labels_group(Forge::Github),
        IssueSource::Gitlab => words::labels_group(Forge::Gitlab),
        source => source.name().to_owned(),
    };
    PickGroup {
        heading: Some(heading.into()),
        picks: group
            .markers
            .iter()
            .map(|marker| menu_pick(marker, chosen))
            .collect(),
        held: group
            .held
            .map(|held| SharedString::from(words::held(held, group.source))),
    }
}

/// One marker's row: its name, with the teams that have it.
fn menu_pick(marker: &Marker, chosen: &str) -> Pick {
    Pick {
        label: marker.name.clone().into(),
        detail: marker.keys.join(", ").into(),
        checked: marker.name == chosen.trim(),
    }
}

impl Render for PickupForm {
    /// The fields, then where the change goes.
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let name = self.target.editing.is_none().then(|| {
            let input = Input::new(&self.name).dense().into_any_element();
            self.field(Field::Name, words::FORM_NAME.get(), input, Vec::new(), cx)
        });
        let marker = self.marker_field(cx);
        let prompt = self.field(
            Field::Prompt,
            words::FORM_PROMPT.get(),
            Textarea::new(&self.prompt).into_any_element(),
            vec![note(words::FORM_PROMPT_HINT.get(), cx).into_any_element()],
            cx,
        );
        let every = self.field(
            Field::Every,
            words::FORM_EVERY.get(),
            div()
                .w(gpui::px(120.))
                .probe("pickup-input-Every")
                .child(Input::new(&self.every).dense())
                .into_any_element(),
            Vec::new(),
            cx,
        );
        let limit = h_flex()
            .gap_2()
            .child(
                div()
                    .w(gpui::px(72.))
                    .probe("pickup-input-AtMost")
                    .child(Input::new(&self.at_most).dense()),
            )
            .child(note(
                if self.batch {
                    words::FORM_AT_MOST_UNIT_BATCHED.get()
                } else {
                    words::FORM_AT_MOST_UNIT.get()
                },
                cx,
            ))
            .into_any_element();
        let at_most = self.field(
            Field::AtMost,
            words::FORM_AT_MOST.get(),
            limit,
            Vec::new(),
            cx,
        );
        v_flex()
            .probe("pickup-form")
            .gap_4()
            .children(name)
            .child(marker)
            .child(prompt)
            .child(
                h_flex()
                    .items_start()
                    .gap_4()
                    .child(div().flex_1().min_w_0().child(every))
                    .child(div().flex_1().min_w_0().child(at_most)),
            )
            .child(self.batch_field(cx))
            .child(
                v_flex()
                    .gap_1()
                    .text_color(cx.theme().muted_foreground)
                    .children(self.stale(cx).then(|| note(words::FORM_STALE.get(), cx)))
                    .children(
                        self.turns_off(cx)
                            .then(|| note(words::FORM_TURNS_OFF.get(), cx)),
                    )
                    .child(note(words::saved_in(&self.target.workspace), cx)),
            )
    }
}

impl Dialog for PickupForm {
    /// Add an issue pickup, or Edit and its name.
    fn title(&self, _cx: &Context<'_, Self>) -> Option<SharedString> {
        Some(self.target.editing.map_or_else(
            || words::FORM_ADD_TITLE.get().into(),
            |name| words::form_edit_title(name.as_str()).into(),
        ))
    }

    /// Add, Save, or Saving while the write is on its way.
    fn button(&self, cx: &Context<'_, Self>) -> Option<SharedString> {
        let label = if dialog::working(cx.entity_id()) {
            words::FORM_SAVING
        } else if self.target.editing.is_some() {
            words::FORM_SAVE
        } else {
            words::FORM_ADD
        };
        Some(label.get().into())
    }

    /// Off while a field has a problem.
    fn ready(&self, cx: &Context<'_, Self>) -> bool {
        self.next(cx).is_some()
    }

    /// The first field to fill: the name when adding, the marker when editing.
    fn first(&self, cx: &App) -> Option<FocusHandle> {
        let field = if self.target.editing.is_some() {
            &self.marker
        } else {
            &self.name
        };
        Some(field.focus_handle(cx))
    }

    /// Writes the file; a refusal keeps the dialog and what was typed.
    fn submit(
        &mut self,
        _window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Task<Result<bool, SharedString>> {
        let Some((was, next)) = self.next(cx) else {
            return Task::ready(Ok(false));
        };
        let written = self
            .target
            .settings
            .update(cx, |settings, cx| settings.write_pickup(was, next, cx));
        cx.spawn(async move |_, _| written.await.map(|()| true))
    }
}
