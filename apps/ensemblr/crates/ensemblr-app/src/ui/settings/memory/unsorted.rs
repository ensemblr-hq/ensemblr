//! The Unsorted dialog: what no repository page shows, one row per
//! folder or repository, each with Move to… for all of it and its memories
//! under it once opened, each with Delete.

use ensemblr_client::MemoryGroup;
use ensemblr_core::memory::MemoryPlace;
use ensemblr_ui::dialog::Dialog;
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::probe::Probe as _;
use ensemblr_ui::settings_parts::{disclosure, group, named_row};
use gpui::{
    AnyElement, Context, Entity, IntoElement, ParentElement as _, Render, SharedString,
    Styled as _, Subscription, Window, div,
};
use gpui_component::button::Button;
use gpui_component::{h_flex, v_flex};

use super::{dialogs, memory_words, menu};
use crate::model::memory as shown;
use crate::state::memory::MemoryModel;
use crate::strings::memory as words;

/// The dialog's view.
pub(super) struct Unsorted {
    memory: Entity<MemoryModel>,
    /// The groups whose memories show.
    open: Vec<MemoryPlace>,
    _changed: Subscription,
}

impl Unsorted {
    /// The view over `memory`, following it through `cx`.
    pub(super) fn new(memory: Entity<MemoryModel>, cx: &mut Context<'_, Self>) -> Self {
        Self {
            _changed: cx.observe(&memory, |_, _, cx| cx.notify()),
            memory,
            open: Vec::new(),
        }
    }

    /// Shows the memories of `place`, or hides them again, through `cx`.
    fn toggle(&mut self, place: &MemoryPlace, cx: &mut Context<'_, Self>) {
        let was_open = self.open.contains(place);
        self.open.retain(|open| open != place);
        if !was_open {
            self.open.push(place.clone());
        }
        cx.notify();
    }

    /// The `at`th group, `held`, as one row: its name, Move to… for all its
    /// memories, and how many there are, which opens them, read at `now`.
    fn folder(
        &self,
        at: usize,
        held: &MemoryGroup,
        now: u64,
        cx: &mut Context<'_, Self>,
    ) -> AnyElement {
        let name = shown::title(held);
        let ids: Vec<_> = held.rows.iter().map(|row| row.id).collect();
        let memory = self.memory.clone();
        let move_all = Button::new(("memory-move-folder", at))
            .probe("memory-move-folder")
            .outline()
            .dense()
            .label(words::MOVE)
            .accessibility_label(words::move_folder(&name))
            .on_click(move |_, window, cx| {
                dialogs::move_to(&memory, ids.clone(), window, cx);
            });
        let open = self.open.contains(&held.place);
        let place = held.place.clone();
        let toggle = disclosure(
            ("memory-open-folder", at),
            open,
            words::count(held.rows.len()),
            cx,
        )
        .probe("memory-open-folder")
        .on_click(cx.listener(move |unsorted, _, _, cx| unsorted.toggle(&place, cx)));
        let rows = held.rows.iter().filter(|_| open).map(|info| {
            h_flex()
                .w_full()
                .gap_4()
                .items_center()
                .child(memory_words(info, now, cx))
                .child(div().flex_none().child(menu(
                    &self.memory,
                    &info.id.to_string(),
                    info,
                    None,
                )))
        });
        let below = v_flex().items_start().gap_2().child(toggle).children(rows);
        named_row(
            ("memory-folder", at),
            name,
            None,
            move_all.into_any_element(),
            Some(below.into_any_element()),
            cx,
        )
    }
}

impl Render for Unsorted {
    /// Draws each group as a row of one list.
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let now = ensemblr_ui::clock::now_ms(cx);
        let list = self.memory.read(cx).list().cloned();
        let folders: Vec<AnyElement> = list
            .iter()
            .flat_map(shown::unsorted)
            .enumerate()
            .map(|(at, held)| self.folder(at, held, now, cx))
            .collect();
        group(folders, cx)
    }
}

impl Dialog for Unsorted {
    fn title(&self, _cx: &Context<'_, Self>) -> Option<SharedString> {
        Some(words::UNSORTED.into())
    }
}
