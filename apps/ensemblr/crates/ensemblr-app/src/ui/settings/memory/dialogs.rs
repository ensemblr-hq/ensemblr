//! Memory's dialogs: the one for a memory, Add and Edit alike, Move to… for a
//! group, the Unsorted one and the question before a delete. Each asks the
//! daemon and says in itself what it refused.

use ensemblr_client::MemoryInfo;
use ensemblr_core::memory::{MemoryDraft, MemoryId, MemoryKind, MemoryPlace};
use ensemblr_ui::dialog::{self, Dialog, Size};
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::probe::Probe as _;
use ensemblr_ui::settings_parts::choices::{Pick, picker};
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::{
    AnyElement, App, AppContext as _, Context, Div, Entity, FocusHandle, Focusable as _,
    IntoElement, ParentElement as _, Render, SharedString, Styled as _, Subscription, Task, Window,
    div,
};
use gpui_component::button::ButtonVariant;
use gpui_component::input::{Input, InputEvent, InputState, Textarea, TextareaState};
use gpui_component::{h_flex, v_flex};

use super::unsorted::Unsorted;
use crate::model::memory::{Destination, destinations, place_of};
use crate::state::memory::{MemoryModel, Scope};
use crate::strings::memory as words;

/// The lines the text field shows: at least, then at most.
const TEXT_ROWS: (usize, usize) = (6, 14);

/// The types a memory can have, in the picker's order.
const KINDS: [MemoryKind; 4] = [
    MemoryKind::User,
    MemoryKind::Feedback,
    MemoryKind::Project,
    MemoryKind::Reference,
];

/// What the editor saves over.
#[derive(Debug, Clone)]
struct Edited {
    /// The memory.
    id: MemoryId,
    /// Where it lives now.
    place: MemoryPlace,
}

/// The Add and Edit dialog's view.
pub(super) struct Editor {
    memory: Entity<MemoryModel>,
    name: Entity<InputState>,
    description: Entity<InputState>,
    text: Entity<TextareaState>,
    kind: MemoryKind,
    place: MemoryPlace,
    destinations: Vec<Destination>,
    /// What it edits; `None` adds.
    edited: Option<Edited>,
    /// The edited memory's text hasn't arrived.
    reading: bool,
    /// Why the text couldn't be read.
    unread: Option<SharedString>,
    _typed: Vec<Subscription>,
}

/// Opens the dialog that adds a memory through `memory`, in `window` and `cx`.
pub(super) fn add(
    memory: &Entity<MemoryModel>,
    window: &mut Window,
    cx: &mut App,
) -> Entity<Editor> {
    let held = memory.read(cx);
    let projects = held.projects(cx);
    let place = match held.scope() {
        Scope::Project(Some(id)) => projects
            .iter()
            .find(|(project, ..)| *project == id)
            .map(|(_, _, origin)| place_of(id, origin.as_deref())),
        Scope::Project(None) | Scope::Environment(_) => None,
    };
    let destinations = destinations(&projects);
    let view = cx.new(|cx| {
        let mut editor = Editor::new(memory.clone(), destinations, None, window, cx);
        if let Some(place) = place {
            editor.place = place;
        }
        editor
    });
    dialog::open(Size::Medium, &view, window, cx);
    view
}

/// Opens the dialog that edits `info`, which lives in `place`, offering
/// `destinations`, and reads its text.
pub(super) fn edit(
    memory: &Entity<MemoryModel>,
    info: &MemoryInfo,
    place: MemoryPlace,
    destinations: &[Destination],
    window: &mut Window,
    cx: &mut App,
) {
    let edited = Some(Edited { id: info.id, place });
    let view = cx.new(|cx| {
        let mut editor = Editor::new(memory.clone(), destinations.to_vec(), edited, window, cx);
        editor.fill(&info.name, &info.description, window, cx);
        editor.kind = info.kind;
        editor.read(info.id, window, cx);
        editor
    });
    dialog::open(Size::Medium, &view, window, cx);
}

impl Editor {
    /// The view, empty, saving through `memory` in one of `destinations`.
    fn new(
        memory: Entity<MemoryModel>,
        destinations: Vec<Destination>,
        edited: Option<Edited>,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let name = cx.new(|cx| InputState::new(window, cx));
        let description =
            cx.new(|cx| InputState::new(window, cx).placeholder(words::DESCRIPTION_HINT.get()));
        let text = cx.new(|cx| {
            TextareaState::new(window, cx)
                .auto_grow(TEXT_ROWS.0, TEXT_ROWS.1)
                .placeholder(words::TEXT_HINT.get())
        });
        let typed = vec![
            cx.subscribe(&name, |_, _, event: &InputEvent, cx| redraw(event, cx)),
            cx.subscribe(&description, |_, _, event: &InputEvent, cx| {
                redraw(event, cx);
            }),
            cx.subscribe(&text, |_, _, event: &InputEvent, cx| redraw(event, cx)),
        ];
        let place = edited
            .as_ref()
            .map_or(MemoryPlace::All, |edited| edited.place.clone());
        Self {
            memory,
            name,
            description,
            text,
            kind: MemoryKind::Feedback,
            place,
            destinations,
            edited,
            reading: false,
            unread: None,
            _typed: typed,
        }
    }

    /// Puts `name` and `description` in their fields.
    fn fill(
        &mut self,
        name: &str,
        description: &str,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        let (name, description) = (name.to_owned(), description.to_owned());
        self.name
            .update(cx, |input, cx| input.set_value(name, window, cx));
        self.description
            .update(cx, |input, cx| input.set_value(description, window, cx));
    }

    /// Fills the fields, for a test.
    #[cfg(test)]
    pub(super) fn type_in(
        &mut self,
        name: &str,
        description: &str,
        text: &'static str,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        self.fill(name, description, window, cx);
        self.text
            .update(cx, |input, cx| input.set_value(text, window, cx));
        cx.notify();
    }

    /// Reads the text of the memory `id` into its field.
    fn read(&mut self, id: MemoryId, window: &mut Window, cx: &mut Context<'_, Self>) {
        #[cfg(any(test, feature = "ui-snapshots"))]
        if let Some(fixture) = cx.try_global::<crate::state::memory::Fixture>() {
            let text = fixture.text;
            self.text
                .update(cx, |input, cx| input.set_value(text, window, cx));
            return;
        }
        self.reading = true;
        let read = MemoryModel::ask(&self.memory, cx, move |client| async move {
            client.memory(id).await
        });
        cx.spawn_in(window, async move |editor, cx| {
            let read = read.await;
            let _gone = editor.update_in(cx, |editor, window, cx| {
                match read {
                    Ok(memory) => {
                        editor.reading = false;
                        editor.text.update(cx, |text, cx| {
                            text.set_value(memory.draft.text, window, cx);
                        });
                    }
                    Err(why) => editor.unread = Some(why),
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// What the fields say now.
    fn draft(&self, cx: &App) -> MemoryDraft {
        MemoryDraft {
            name: self.name.read(cx).value().trim().to_owned(),
            kind: self.kind,
            description: self.description.read(cx).value().trim().to_owned(),
            text: self.text.read(cx).value().trim().to_owned(),
        }
    }

    /// The picker of the type.
    fn kind_picker(&self, cx: &Context<'_, Self>) -> AnyElement {
        let picks = KINDS
            .iter()
            .map(|kind| Pick {
                label: words::kind(*kind).into(),
                detail: SharedString::default(),
                checked: *kind == self.kind,
            })
            .collect();
        let editor = cx.entity().downgrade();
        picker(
            "memory-kind",
            words::kind(self.kind),
            false,
            picks,
            move |at, _, cx| {
                let _gone = editor.update(cx, |editor, cx| {
                    editor.kind = KINDS.get(at).copied().unwrap_or(editor.kind);
                    cx.notify();
                });
            },
        )
        .into_any_element()
    }

    /// The picker of where it applies.
    fn place_picker(&self, cx: &Context<'_, Self>) -> AnyElement {
        let editor = cx.entity().downgrade();
        let places = self.destinations.clone();
        place_picker(&self.destinations, Some(&self.place), move |at, cx| {
            let Some(picked) = places.get(at) else {
                return;
            };
            let _gone = editor.update(cx, |editor, cx| {
                editor.place = picked.place.clone();
                cx.notify();
            });
        })
    }
}

/// Draws the dialog again as `event` says a field changed.
fn redraw(event: &InputEvent, cx: &mut Context<'_, Editor>) {
    if matches!(event, InputEvent::Change) {
        cx.notify();
    }
}

/// The picker of one of `destinations`, `current` ticked; `choose` gets the
/// picked index.
fn place_picker(
    destinations: &[Destination],
    current: Option<&MemoryPlace>,
    choose: impl Fn(usize, &mut App) + 'static,
) -> AnyElement {
    let shown: SharedString = current
        .and_then(|current| destinations.iter().find(|d| &d.place == current))
        .map_or_else(
            || words::CHOOSE.get().to_owned(),
            |destination| destination.label.clone(),
        )
        .into();
    let picks = destinations
        .iter()
        .map(|destination| Pick {
            label: destination.label.clone().into(),
            detail: SharedString::default(),
            checked: current == Some(&destination.place),
        })
        .collect();
    picker("memory-place", shown, false, picks, move |at, _, cx| {
        choose(at, cx);
    })
    .into_any_element()
}

/// `control` under its `label`.
fn field(label: &'static str, control: impl IntoElement) -> Div {
    v_flex()
        .min_w_0()
        .gap_1()
        .child(div().text_body().child(label))
        .child(control)
}

impl Render for Editor {
    /// Draws the fields, and why the text couldn't be read.
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let failed = ensemblr_ui::theme::hues(cx).failed_text;
        v_flex()
            .gap_4()
            .child(field(words::NAME.get(), Input::new(&self.name).dense()))
            .child(field(
                words::DESCRIPTION.get(),
                Input::new(&self.description).dense(),
            ))
            .child(field(words::TEXT.get(), Textarea::new(&self.text)))
            .child(
                h_flex()
                    .gap_4()
                    .items_start()
                    .child(field(words::PLACE.get(), self.place_picker(cx)).flex_1())
                    .child(field(words::TYPE.get(), self.kind_picker(cx)).flex_1()),
            )
            .children(
                self.unread
                    .clone()
                    .map(|why| div().text_small().text_color(failed).child(why)),
            )
    }
}

impl Dialog for Editor {
    fn title(&self, _cx: &Context<'_, Self>) -> Option<SharedString> {
        let title = if self.edited.is_some() {
            words::EDIT_TITLE
        } else {
            words::ADD_TITLE
        };
        Some(title.into())
    }

    fn button(&self, _cx: &Context<'_, Self>) -> Option<SharedString> {
        Some(words::SAVE.into())
    }

    fn ready(&self, cx: &Context<'_, Self>) -> bool {
        let draft = self.draft(cx);
        !self.reading
            && !draft.name.is_empty()
            && !draft.description.is_empty()
            && !draft.text.is_empty()
    }

    /// Saves in the memory's own place, then moves it when another was picked.
    fn submit(
        &mut self,
        _window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Task<Result<bool, SharedString>> {
        let draft = self.draft(cx);
        let (place, replaces) = self.edited.as_ref().map_or_else(
            || (self.place.clone(), None),
            |edited| (edited.place.clone(), Some(edited.id)),
        );
        let to = (place != self.place).then(|| self.place.clone());
        let saved = MemoryModel::ask(&self.memory, cx, {
            let place = place.clone();
            move |client| async move { client.save_memory(place, draft, replaces).await }
        });
        cx.spawn(async move |editor, cx| {
            let id = saved.await?;
            let Some(to) = to else { return Ok(true) };
            let moved = editor.update(cx, |editor, cx| {
                editor.edited = Some(Edited { id, place });
                MemoryModel::ask(&editor.memory, cx, move |client| async move {
                    client.move_memories(vec![id], to).await
                })
            });
            match moved {
                Ok(moved) => moved.await.map(|()| true),
                Err(_) => Ok(true),
            }
        })
    }

    fn first(&self, cx: &App) -> Option<FocusHandle> {
        Some(self.name.focus_handle(cx))
    }
}

/// The Move to… dialog's view.
pub(super) struct Mover {
    memory: Entity<MemoryModel>,
    ids: Vec<MemoryId>,
    destinations: Vec<Destination>,
    chosen: Option<MemoryPlace>,
}

/// Opens the dialog that moves the memories `ids` of an Unsorted group.
pub(super) fn move_to(
    memory: &Entity<MemoryModel>,
    ids: Vec<MemoryId>,
    window: &mut Window,
    cx: &mut App,
) -> Entity<Mover> {
    let destinations = destinations(&memory.read(cx).projects(cx));
    let view = cx.new(|_| Mover {
        memory: memory.clone(),
        ids,
        destinations,
        chosen: None,
    });
    dialog::open(Size::Small, &view, window, cx);
    view
}

/// Opens the dialog of what no repository page shows.
pub(super) fn unsorted(memory: &Entity<MemoryModel>, window: &mut Window, cx: &mut App) {
    let view = cx.new(|cx| Unsorted::new(memory.clone(), cx));
    dialog::open(Size::Medium, &view, window, cx);
}

impl Mover {
    /// Picks `place`, and draws the dialog again through `cx`.
    pub(super) fn choose(&mut self, place: MemoryPlace, cx: &mut Context<'_, Self>) {
        self.chosen = Some(place);
        cx.notify();
    }
}

impl Render for Mover {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let mover = cx.entity().downgrade();
        let places = self.destinations.clone();
        let picker = place_picker(&self.destinations, self.chosen.as_ref(), move |at, cx| {
            let Some(picked) = places.get(at) else {
                return;
            };
            let _gone = mover.update(cx, |mover, cx| mover.choose(picked.place.clone(), cx));
        });
        field(words::PLACE.get(), picker)
    }
}

impl Dialog for Mover {
    fn title(&self, _cx: &Context<'_, Self>) -> Option<SharedString> {
        Some(words::move_title(self.ids.len()).into())
    }

    fn button(&self, _cx: &Context<'_, Self>) -> Option<SharedString> {
        Some(words::MOVE_BUTTON.into())
    }

    fn ready(&self, _cx: &Context<'_, Self>) -> bool {
        self.chosen.is_some()
    }

    fn submit(
        &mut self,
        _window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Task<Result<bool, SharedString>> {
        let Some(to) = self.chosen.clone() else {
            return Task::ready(Ok(false));
        };
        let ids = self.ids.clone();
        let moved = MemoryModel::ask(&self.memory, cx, move |client| async move {
            client.move_memories(ids, to).await
        });
        cx.spawn(async move |_, _| moved.await.map(|()| true))
    }
}

/// The delete question's view.
pub(super) struct Deletion {
    memory: Entity<MemoryModel>,
    id: MemoryId,
    description: SharedString,
}

/// Opens the question before `info` is deleted.
pub(super) fn delete(
    memory: &Entity<MemoryModel>,
    info: &MemoryInfo,
    window: &mut Window,
    cx: &mut App,
) {
    let view = cx.new(|_| Deletion {
        memory: memory.clone(),
        id: info.id,
        description: info.description.clone().into(),
    });
    dialog::open(Size::Small, &view, window, cx);
}

impl Render for Deletion {
    /// Draws which memory goes.
    fn render(&mut self, _: &mut Window, _: &mut Context<'_, Self>) -> impl IntoElement {
        div()
            .probe("memory-delete-body")
            .text_body()
            .child(self.description.clone())
    }
}

impl Dialog for Deletion {
    fn title(&self, _cx: &Context<'_, Self>) -> Option<SharedString> {
        Some(words::DELETE_TITLE.into())
    }

    fn button(&self, _cx: &Context<'_, Self>) -> Option<SharedString> {
        Some(words::DELETE.into())
    }

    fn variant(&self, _cx: &Context<'_, Self>) -> ButtonVariant {
        ButtonVariant::Danger
    }

    fn submit(
        &mut self,
        _window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Task<Result<bool, SharedString>> {
        let id = self.id;
        let deleted = MemoryModel::ask(&self.memory, cx, move |client| async move {
            client.delete_memory(id).await
        });
        cx.spawn(async move |_, _| deleted.await.map(|()| true))
    }
}
