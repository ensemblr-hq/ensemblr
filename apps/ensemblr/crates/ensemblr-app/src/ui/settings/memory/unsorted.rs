//! The Unsorted dialog: what no repository page shows, by folder or
//! repository, each with Move to… for all of it, and each memory with Delete.

use ensemblr_client::MemoryGroup;
use ensemblr_ui::dialog::Dialog;
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::probe::Probe as _;
use ensemblr_ui::settings_parts::{group, note};
use ensemblr_ui::space;
use ensemblr_ui::tooltip::Tipped as _;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::{
    AnyElement, Context, Entity, InteractiveElement as _, IntoElement, ParentElement as _, Render,
    SharedString, Styled as _, Subscription, Window, div, px,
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
    _changed: Subscription,
}

impl Unsorted {
    /// The view over `memory`, following it through `cx`.
    pub(super) fn new(memory: Entity<MemoryModel>, cx: &mut Context<'_, Self>) -> Self {
        Self {
            _changed: cx.observe(&memory, |_, _, cx| cx.notify()),
            memory,
        }
    }

    /// The `at`th group, `held`: its name, Move to… for all its rows, and the
    /// rows, read at `now`.
    fn folder(
        &self,
        at: usize,
        held: &MemoryGroup,
        now: u64,
        cx: &mut Context<'_, Self>,
    ) -> AnyElement {
        let name = SharedString::from(shown::title(held));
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
        let rows = held
            .rows
            .iter()
            .map(|info| {
                let key = info.id.to_string();
                h_flex()
                    .gap_4()
                    .items_start()
                    .px(px(space::CARD))
                    .py_3()
                    .child(memory_words(info, now, cx).flex_1())
                    .child(
                        div()
                            .flex_none()
                            .child(menu(&self.memory, &key, info, None)),
                    )
                    .into_any_element()
            })
            .collect();
        v_flex()
            .gap_2()
            .child(
                h_flex()
                    .gap_4()
                    .items_end()
                    .child(
                        div()
                            .id(("memory-folder", at))
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_body()
                            .child(name.clone())
                            .tip(name),
                    )
                    .child(div().flex_none().child(move_all)),
            )
            .child(group(rows, cx))
            .into_any_element()
    }
}

impl Render for Unsorted {
    /// Draws the line that says sorting is optional over each group.
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let now = ensemblr_ui::clock::now_ms(cx);
        let list = self.memory.read(cx).list().cloned();
        let folders: Vec<AnyElement> = list
            .iter()
            .flat_map(shown::unsorted)
            .enumerate()
            .map(|(at, held)| self.folder(at, held, now, cx))
            .collect();
        v_flex()
            .gap_4()
            .child(note(words::UNSORTED_LINE.get(), cx))
            .children(folders)
    }
}

impl Dialog for Unsorted {
    fn title(&self, _cx: &Context<'_, Self>) -> Option<SharedString> {
        Some(words::UNSORTED.into())
    }
}
