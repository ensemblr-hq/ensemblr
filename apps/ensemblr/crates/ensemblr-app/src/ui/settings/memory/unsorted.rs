//! The Unsorted dialog: the folders no repository matched, one line each with
//! Move to… for all of it, and its memories under it once opened.

use ensemblr_client::MemoryGroup;
use ensemblr_core::memory::{MemoryId, MemoryPlace};
use ensemblr_ui::dialog::{self, Dialog};
use ensemblr_ui::menu::{Menu, Row as MenuRow};
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::probe::Probe as _;
use ensemblr_ui::settings_parts::{disclosure, group, note};
use ensemblr_ui::space;
use ensemblr_ui::tooltip::Tipped as _;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::{
    Anchor, AnyElement, Context, Entity, IntoElement, ParentElement as _, Render, SharedString,
    Styled as _, Subscription, Window, div, px,
};
use gpui_component::button::Button;
use gpui_component::menu::DropdownMenu as _;
use gpui_component::{h_flex, v_flex};

use super::row;
use crate::model::memory::{self as shown, destinations};
use crate::state::memory::MemoryModel;
use crate::strings::memory as words;

/// The dialog's view.
pub(super) struct Unsorted {
    memory: Entity<MemoryModel>,
    /// The groups whose memories show.
    open: Vec<MemoryPlace>,
    /// The folder whose last move was refused, and why.
    refused: Option<(MemoryPlace, SharedString)>,
    _changed: Subscription,
}

impl Unsorted {
    /// The view over `memory`, following it, and closing in `window` once
    /// nothing is left unsorted.
    pub(super) fn new(
        memory: Entity<MemoryModel>,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let changed = cx.observe_in(&memory, window, |_, memory, window, cx| {
            let sorted = memory
                .read(cx)
                .list()
                .is_some_and(|list| shown::unsorted(list).next().is_none());
            if sorted {
                dialog::finish(cx.entity_id(), window, cx);
            }
            cx.notify();
        });
        Self {
            _changed: changed,
            memory,
            open: Vec::new(),
            refused: None,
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

    /// Moves the memories `ids` of the folder `from` to `to`, and says why
    /// beside it when that is refused.
    pub(super) fn move_to(
        &mut self,
        from: MemoryPlace,
        ids: Vec<MemoryId>,
        to: MemoryPlace,
        cx: &mut Context<'_, Self>,
    ) {
        let Some((daemon, _)) = self.memory.read(cx).home(cx) else {
            return;
        };
        self.refused = None;
        let moved = daemon.ask(cx, move |client| async move {
            client.move_memories(ids, to).await
        });
        cx.spawn(async move |unsorted, cx| {
            let Err(why) = moved.await else { return };
            let _gone = unsorted.update(cx, |unsorted, cx| {
                unsorted.refused = Some((from, why));
                cx.notify();
            });
        })
        .detach();
    }

    /// The Move to… button of the `at`th group, the folder `from` named
    /// `name`, over the memories `ids`; its menu lists the places when it
    /// opens.
    fn mover(
        &self,
        at: usize,
        from: MemoryPlace,
        name: &str,
        ids: Vec<MemoryId>,
        cx: &mut Context<'_, Self>,
    ) -> AnyElement {
        let (view, memory) = (cx.entity().downgrade(), self.memory.clone());
        Button::new(("memory-move-folder", at))
            .probe("memory-move-folder")
            .outline()
            .dense()
            .label(words::MOVE)
            .accessibility_label(words::move_folder(name))
            .dropdown_menu_with_anchor(Anchor::TopRight, move |menu, window, cx| {
                let projects = memory
                    .read(cx)
                    .home(cx)
                    .map(|(daemon, _)| daemon.projects(cx))
                    .unwrap_or_default();
                let rows = destinations(&projects).into_iter().map(|held| {
                    let (view, from, ids, to) =
                        (view.clone(), from.clone(), ids.clone(), held.place);
                    MenuRow::new(held.label).on_click(move |_, _, cx| {
                        let _gone = view.update(cx, |unsorted, cx| {
                            unsorted.move_to(from.clone(), ids.clone(), to.clone(), cx);
                        });
                    })
                });
                Menu::new().rows(rows).build(menu, window, cx)
            })
            .into_any_element()
    }

    /// The `at`th group, `held`, as one line: its name and how many memories
    /// it has, which a click opens, read at `now`, and Move to… for all. The
    /// `last` group's last memory fills the card's bottom.
    fn folder(
        &self,
        at: usize,
        last: bool,
        held: &MemoryGroup,
        now: u64,
        cx: &mut Context<'_, Self>,
    ) -> AnyElement {
        let name = SharedString::from(shown::label(&held.place));
        let ids: Vec<_> = held.rows.iter().map(|row| row.id).collect();
        let mover = self.mover(at, held.place.clone(), &name, ids, cx);
        let open = self.open.contains(&held.place);
        let place = held.place.clone();
        let toggle = disclosure(("memory-open-folder", at), open, name.clone(), cx)
            .probe("memory-open-folder")
            .tip(name)
            .on_click(cx.listener(move |unsorted, _, _, cx| unsorted.toggle(&place, cx)));
        let line = h_flex()
            .gap_4()
            .items_center()
            .px(px(space::CARD))
            .py_2()
            .child(
                h_flex()
                    .flex_1()
                    .min_w_0()
                    .gap_2()
                    .overflow_hidden()
                    .child(div().min_w_0().overflow_hidden().text_body().child(toggle))
                    .child(note(words::count(held.rows.len()), cx).flex_none()),
            )
            .child(div().flex_none().child(mover));
        let rows: Vec<AnyElement> = held
            .rows
            .iter()
            .enumerate()
            .filter(|_| open)
            .map(|(row_at, info)| {
                let corners = (false, last && row_at + 1 == held.rows.len());
                row(&self.memory, info, &held.place, now, corners, cx)
            })
            .collect();
        let why = self
            .refused
            .as_ref()
            .filter(|(from, _)| *from == held.place)
            .map(|(_, why)| {
                div()
                    .px(px(space::CARD))
                    .pb_2()
                    .child(crate::ui::settings::repo::refused(why, cx))
            });
        v_flex()
            .child(line)
            .children(why)
            .children(rows)
            .into_any_element()
    }
}

impl Render for Unsorted {
    /// Draws each group as a line of one list, under why the list can't be
    /// read.
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let now = ensemblr_ui::clock::now_ms(cx);
        let list = self.memory.read(cx).list().cloned();
        let failure = self.memory.read(cx).failure().cloned();
        let groups: Vec<&MemoryGroup> =
            list.iter().flat_map(|list| shown::unsorted(list)).collect();
        let count = groups.len();
        let folders: Vec<AnyElement> = groups
            .into_iter()
            .enumerate()
            .map(|(at, held)| self.folder(at, at + 1 == count, held, now, cx))
            .collect();
        v_flex()
            .gap_3()
            .children(
                failure
                    .as_ref()
                    .map(|why| crate::ui::settings::repo::refused(why, cx)),
            )
            .child(group(folders, cx))
    }
}

impl Dialog for Unsorted {
    /// Names the dialog, whatever `_cx` holds.
    fn title(&self, _cx: &Context<'_, Self>) -> Option<SharedString> {
        Some(words::UNSORTED.into())
    }
}
