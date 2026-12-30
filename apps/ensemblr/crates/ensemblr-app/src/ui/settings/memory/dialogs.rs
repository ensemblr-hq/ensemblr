//! Memory's dialogs: the one for a memory, Add and Edit alike, the Unsorted
//! one and the question before a delete. Each asks the daemon it was opened
//! over and says in itself what was refused.

use ensemblr_client::MemoryInfo;
use ensemblr_core::memory::{Memory, MemoryDraft, MemoryId, MemoryKind, MemoryPlace};
use ensemblr_ui::dialog::{self, Dialog, Size};
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::probe::Probe as _;
use ensemblr_ui::settings_parts::choices::{Pick, picker};
use ensemblr_ui::settings_parts::note;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::{
    AnyElement, App, AppContext as _, Context, Div, Entity, FocusHandle, Focusable as _,
    IntoElement, ParentElement as _, Render, SharedString, Styled as _, Subscription, Task, Window,
    div,
};
use gpui_component::button::ButtonVariant;
use gpui_component::input::{Input, InputEvent, InputState, Textarea, TextareaState};
use gpui_component::v_flex;

use super::unsorted::Unsorted;
use crate::model::memory::{Destination, destinations, label, name_from};
use crate::state::memory::{Daemon, MemoryModel};
use crate::strings::memory as words;

/// The lines the details field shows: at least, then at most.
const DETAILS_ROWS: (usize, usize) = (6, 14);

/// The memory an editor read, and what its fields showed of it.
struct Read {
    memory: Memory,
    summary: SharedString,
    details: SharedString,
}

/// The Add and Edit dialog's view.
pub(super) struct Editor {
    daemon: Daemon,
    summary: Entity<InputState>,
    details: Entity<TextareaState>,
    place: MemoryPlace,
    destinations: Vec<Destination>,
    /// The memory it edits; `None` adds.
    edited: Option<MemoryId>,
    /// The edited memory, once it arrived.
    read: Option<Read>,
    /// Why it couldn't be read.
    unread: Option<SharedString>,
    _typed: Vec<Subscription>,
}

/// Opens the dialog that adds a memory to the page of `memory`, in `window`
/// and `cx`; none while the page has no place to add to.
pub(super) fn add(
    memory: &Entity<MemoryModel>,
    window: &mut Window,
    cx: &mut App,
) -> Option<Entity<Editor>> {
    let (daemon, place) = memory.read(cx).home(cx)?;
    let view = cx.new(|cx| Editor::new(daemon, place, None, window, cx));
    dialog::open(Size::Medium, &view, window, cx);
    Some(view)
}

/// Opens the dialog that edits `info` of `place`, listed by the page of
/// `memory`, and reads it.
pub(super) fn edit(
    memory: &Entity<MemoryModel>,
    info: &MemoryInfo,
    place: MemoryPlace,
    window: &mut Window,
    cx: &mut App,
) -> Option<Entity<Editor>> {
    let (daemon, _) = memory.read(cx).home(cx)?;
    let view = cx.new(|cx| {
        let mut editor = Editor::new(daemon, place, Some(info.id), window, cx);
        editor.fill(&info.description, "", window, cx);
        editor.load(info.id, window, cx);
        editor
    });
    dialog::open(Size::Medium, &view, window, cx);
    Some(view)
}

impl Editor {
    /// The view, empty, saving in `place` through `daemon`, over the memory
    /// `edited` when one is named.
    fn new(
        daemon: Daemon,
        place: MemoryPlace,
        edited: Option<MemoryId>,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let summary =
            cx.new(|cx| InputState::new(window, cx).placeholder(words::SUMMARY_HINT.get()));
        let details = cx.new(|cx| {
            TextareaState::new(window, cx)
                .auto_grow(DETAILS_ROWS.0, DETAILS_ROWS.1)
                .placeholder(words::DETAILS_HINT.get())
        });
        let typed = vec![
            cx.subscribe(&summary, |_, _, event: &InputEvent, cx| redraw(event, cx)),
            cx.subscribe(&details, |_, _, event: &InputEvent, cx| redraw(event, cx)),
        ];
        let mut destinations = destinations(&daemon.projects(cx));
        if destinations.iter().all(|held| held.place != place) {
            destinations.push(Destination {
                label: label(&place),
                place: place.clone(),
            });
        }
        Self {
            daemon,
            summary,
            details,
            place,
            destinations,
            edited,
            read: None,
            unread: None,
            _typed: typed,
        }
    }

    /// Puts `summary` and `details` in their fields.
    fn fill(
        &mut self,
        summary: &str,
        details: &str,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        let (summary, details) = (summary.to_owned(), details.to_owned());
        self.summary
            .update(cx, |input, cx| input.set_value(summary, window, cx));
        self.details
            .update(cx, |input, cx| input.set_value(details, window, cx));
        cx.notify();
    }

    /// Fills the fields and picks `place`, for a test.
    #[cfg(test)]
    pub(super) fn type_in(
        &mut self,
        summary: &str,
        details: &str,
        place: Option<MemoryPlace>,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        self.fill(summary, details, window, cx);
        if let Some(place) = place {
            self.place = place;
        }
    }

    /// What the details field shows, for a test.
    #[cfg(test)]
    pub(super) fn details(&self, cx: &App) -> SharedString {
        self.details.read(cx).value()
    }

    /// Whether the edited memory has arrived, for a test.
    #[cfg(test)]
    pub(super) const fn has_read(&self) -> bool {
        self.read.is_some()
    }

    /// Whether the edited memory hasn't arrived, so nothing can be changed.
    fn waiting(&self) -> bool {
        self.edited.is_some() && self.read.is_none()
    }

    /// Reads the memory `id` into the fields.
    fn load(&mut self, id: MemoryId, window: &mut Window, cx: &mut Context<'_, Self>) {
        #[cfg(any(test, feature = "ui-snapshots"))]
        if let Some(fixture) = cx.try_global::<crate::state::memory::Fixture>() {
            let memory = Memory {
                id,
                place: self.place.clone(),
                draft: MemoryDraft {
                    name: String::new(),
                    kind: MemoryKind::Feedback,
                    description: self.summary.read(cx).value().to_string(),
                    text: fixture.text.to_owned(),
                },
                by: ensemblr_core::memory::SavedBy::Imported,
            };
            self.take(memory, window, cx);
            return;
        }
        let read = self
            .daemon
            .ask(cx, move |client| async move { client.memory(id).await });
        cx.spawn_in(window, async move |editor, cx| {
            let read = read.await;
            let _gone = editor.update_in(cx, |editor, window, cx| match read {
                Ok(memory) => editor.take(memory, window, cx),
                Err(why) => {
                    editor.unread = Some(why);
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// Shows `memory`, as read. A text that only repeats the summary shows as
    /// no details.
    fn take(&mut self, memory: Memory, window: &mut Window, cx: &mut Context<'_, Self>) {
        self.place.clone_from(&memory.place);
        let details = Some(&memory.draft.text)
            .filter(|text| **text != memory.draft.description)
            .map_or("", String::as_str);
        self.fill(&memory.draft.description, details, window, cx);
        self.read = Some(Read {
            summary: self.summary.read(cx).value(),
            details: self.details.read(cx).value(),
            memory,
        });
    }

    /// What the fields say now. A field left as it was read keeps the stored
    /// value byte for byte, and empty details mean the text is the summary.
    fn draft(&self, cx: &App) -> MemoryDraft {
        let summary = self.summary.read(cx).value();
        let details = self.details.read(cx).value();
        let read = self.read.as_ref();
        let description = read.filter(|read| read.summary == summary).map_or_else(
            || summary.trim().to_owned(),
            |read| read.memory.draft.description.clone(),
        );
        let text = read
            .filter(|read| read.details == details && !details.is_empty())
            .map(|read| read.memory.draft.text.clone())
            .or_else(|| Some(details.trim().to_owned()).filter(|text| !text.is_empty()))
            .unwrap_or_else(|| description.clone());
        let (name, kind) = read.map_or_else(
            || (name_from(&description), MemoryKind::Feedback),
            |read| (read.memory.draft.name.clone(), read.memory.draft.kind),
        );
        MemoryDraft {
            name,
            kind,
            description,
            text,
        }
    }

    /// The picker of where it applies.
    fn place_picker(&self, cx: &Context<'_, Self>) -> AnyElement {
        let shown = self
            .destinations
            .iter()
            .find(|held| held.place == self.place)
            .map_or_else(|| label(&self.place), |held| held.label.clone());
        let picks = self
            .destinations
            .iter()
            .map(|held| Pick {
                label: held.label.clone().into(),
                detail: SharedString::default(),
                checked: held.place == self.place,
            })
            .collect();
        let (editor, places) = (cx.entity().downgrade(), self.destinations.clone());
        picker(
            "memory-place",
            shown,
            self.waiting(),
            picks,
            move |at, _, cx| {
                let Some(picked) = places.get(at) else {
                    return;
                };
                let _gone = editor.update(cx, |editor, cx| {
                    editor.place = picked.place.clone();
                    cx.notify();
                });
            },
        )
        .into_any_element()
    }
}

/// Draws the dialog again as `event` says a field changed.
fn redraw(event: &InputEvent, cx: &mut Context<'_, Editor>) {
    if matches!(event, InputEvent::Change) {
        cx.notify();
    }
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
    /// Draws the fields, off until the edited memory arrives, and why it
    /// couldn't be read.
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let failed = ensemblr_ui::theme::hues(cx).failed_text;
        let waiting = self.waiting();
        v_flex()
            .gap_4()
            .child(field(
                words::SUMMARY.get(),
                Input::new(&self.summary).dense().disabled(waiting),
            ))
            .child(field(
                words::DETAILS.get(),
                Textarea::new(&self.details).disabled(waiting),
            ))
            .child(field(words::PLACE.get(), self.place_picker(cx)))
            .children((waiting && self.unread.is_none()).then(|| note(words::LOADING.get(), cx)))
            .children(
                self.unread
                    .clone()
                    .map(|why| div().text_small().text_color(failed).child(why)),
            )
    }
}

impl Dialog for Editor {
    /// Says whether it adds or edits, whatever `_cx` holds.
    fn title(&self, _cx: &Context<'_, Self>) -> Option<SharedString> {
        let title = if self.edited.is_some() {
            words::EDIT_TITLE
        } else {
            words::ADD_TITLE
        };
        Some(title.into())
    }

    /// Names the button, whatever `_cx` holds: Save.
    fn button(&self, _cx: &Context<'_, Self>) -> Option<SharedString> {
        Some(words::SAVE.into())
    }

    /// Whether there is something to save, read through `cx`.
    fn ready(&self, cx: &Context<'_, Self>) -> bool {
        let draft = self.draft(cx);
        !self.waiting() && !draft.description.is_empty()
    }

    /// Saves the fields in the picked place with one request; none when
    /// nothing changed.
    fn submit(
        &mut self,
        _window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Task<Result<bool, SharedString>> {
        let draft = self.draft(cx);
        let place = self.place.clone();
        let unchanged = self
            .read
            .as_ref()
            .is_some_and(|read| read.memory.draft == draft && read.memory.place == place);
        if unchanged {
            return Task::ready(Ok(true));
        }
        let replaces = self.edited;
        let saved = self.daemon.ask(cx, move |client| async move {
            client.save_memory(place, draft, replaces).await
        });
        cx.spawn(async move |_, _| saved.await.map(|_| true))
    }

    /// The summary field of `cx` has the keyboard first.
    fn first(&self, cx: &App) -> Option<FocusHandle> {
        Some(self.summary.focus_handle(cx))
    }
}

/// Opens the dialog of what no repository matched.
pub(super) fn unsorted(memory: &Entity<MemoryModel>, window: &mut Window, cx: &mut App) {
    let view = cx.new(|cx| Unsorted::new(memory.clone(), window, cx));
    dialog::open(Size::Medium, &view, window, cx);
}

/// The delete question's view.
pub(super) struct Deletion {
    daemon: Daemon,
    id: MemoryId,
    description: SharedString,
}

/// Opens the question before `info`, listed by the page of `memory`, is
/// deleted.
pub(super) fn delete(
    memory: &Entity<MemoryModel>,
    info: &MemoryInfo,
    window: &mut Window,
    cx: &mut App,
) -> Option<Entity<Deletion>> {
    let (daemon, _) = memory.read(cx).home(cx)?;
    let view = cx.new(|_| Deletion {
        daemon,
        id: info.id,
        description: info.description.clone().into(),
    });
    dialog::open(Size::Small, &view, window, cx);
    Some(view)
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
    /// Asks the question, whatever `_cx` holds.
    fn title(&self, _cx: &Context<'_, Self>) -> Option<SharedString> {
        Some(words::DELETE_TITLE.into())
    }

    /// Names the button, whatever `_cx` holds: Delete.
    fn button(&self, _cx: &Context<'_, Self>) -> Option<SharedString> {
        Some(words::DELETE.into())
    }

    /// Draws the button as a dangerous one, whatever `_cx` holds.
    fn variant(&self, _cx: &Context<'_, Self>) -> ButtonVariant {
        ButtonVariant::Danger
    }

    /// Deletes the memory through `cx`; a refusal stays in the dialog.
    fn submit(
        &mut self,
        _window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Task<Result<bool, SharedString>> {
        let id = self.id;
        let deleted = self.daemon.ask(
            cx,
            move |client| async move { client.delete_memory(id).await },
        );
        cx.spawn(async move |_, _| deleted.await.map(|()| true))
    }
}
