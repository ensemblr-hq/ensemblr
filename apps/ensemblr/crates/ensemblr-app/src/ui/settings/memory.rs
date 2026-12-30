//! The Memory pages (ADR 0318): You → Memory, the Shared memory switch over
//! the memories for all repositories and the Unsorted row, and Repository →
//! Memory, one repository's memories.

mod dialogs;
mod unsorted;

use std::rc::Rc;

use ensemblr_client::{MemoryInfo, MemoryList};
use ensemblr_core::config::spec::SettingId;
use ensemblr_core::memory::MemoryPlace;
use ensemblr_ui::menu::{Menu, Row as MenuRow};
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::probe::Probe as _;
use ensemblr_ui::settings_parts::{group, note, row as setting_row, section};
use ensemblr_ui::space;
use ensemblr_ui::state::Fill;
use ensemblr_ui::tooltip::Tipped as _;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::{
    Anchor, AnyElement, AnyView, App, AppContext as _, Context, Div, ElementId, Entity,
    InteractiveElement as _, IntoElement, MouseButton, ParentElement as _, Render, SharedString,
    StatefulInteractiveElement as _, Styled, Subscription, Window, div,
    prelude::FluentBuilder as _, px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::menu::DropdownMenu as _;
use gpui_component::{Disableable as _, IconName, h_flex, v_flex};

use super::pane::PaneContext;
use super::repo::{empty, refused};
use super::row::form::{Form, pane_view, stack};
use crate::model::memory as shown;
use crate::model::settings::Pane;
use crate::state::app::AppState;
use crate::state::memory::{MemoryModel, Scope};
use crate::strings::memory as words;

/// You → Memory, built in `window` and `cx` over this Machine's settings of
/// `context`.
pub(super) fn pane(context: &PaneContext, window: &mut Window, cx: &mut App) -> AnyView {
    let app = context.app.clone();
    pane_view(context, window, cx, |config, window, cx| {
        let form = Form::new(Pane::Memory, config, window, cx);
        MemoryPane::new(app, Scope::You, Some(form), cx)
    })
}

/// Repository → Memory of the Project `context` names, built in `cx`.
pub(super) fn repo_pane(context: &PaneContext, _window: &mut Window, cx: &mut App) -> AnyView {
    let (app, project) = (context.app.clone(), context.project);
    cx.new(|cx| MemoryPane::new(app, Scope::Project(project), None, cx))
        .into()
}

/// The Add button of the page's title, read through `cx`, off while the page
/// has no daemon that answers; `None` when `view` isn't a Memory page.
pub(super) fn title_action(view: &AnyView, cx: &App) -> Option<AnyElement> {
    let pane = view.clone().downcast::<MemoryPane>().ok()?;
    let memory = pane.read(cx).memory.clone();
    Some(
        Button::new("memory-add")
            .probe("memory-add")
            .outline()
            .dense()
            .icon(IconName::Plus)
            .label(words::ADD)
            .disabled(!memory.read(cx).answers())
            .on_click(move |_, window, cx| {
                dialogs::add(&memory, window, cx);
            })
            .into_any_element(),
    )
}

/// A Memory page, while it shows.
struct MemoryPane {
    /// The switch of You → Memory; a repository's page has none.
    form: Option<Form>,
    memory: Entity<MemoryModel>,
    _memory_changed: Subscription,
}

impl std::fmt::Debug for MemoryPane {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MemoryPane").finish_non_exhaustive()
    }
}

impl Render for MemoryPane {
    /// Draws the switch on You → Memory, why the list can't be read, and the
    /// memories; on a repository's page with none picked, that.
    fn render(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let mut sections = Vec::new();
        if let Some(form) = &self.form {
            sections.push(form.body(&[SettingId::SharedMemory], Vec::new(), window, cx));
        }
        let memory = self.memory.read(cx);
        let scope = memory.scope();
        if scope == Scope::Project(None) {
            sections.push(empty(words::NO_REPOSITORY.get(), cx));
            return stack(sections);
        }
        let failure = memory.failure().cloned();
        let list = memory.list().cloned();
        sections.extend(failure.as_ref().map(|failure| refused(failure, cx)));
        match list {
            Some(list) => sections.extend(self.sections(&list, cx)),
            None if failure.is_none() => {
                let loading = empty(words::LOADING.get(), cx);
                sections.push(match scope {
                    Scope::You => section(words::ALL.get(), None, loading, cx).into_any_element(),
                    Scope::Project(_) => loading,
                });
            }
            None => {}
        }
        stack(sections)
    }
}

impl MemoryPane {
    /// The page over `app` for `scope`, with `form`'s switch, following its
    /// memories through `cx`.
    fn new(
        app: Entity<AppState>,
        scope: Scope,
        form: Option<Form>,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let memory = cx.new(|cx| MemoryModel::new(app, scope, cx));
        Self {
            form,
            _memory_changed: cx.observe(&memory, |_, _, cx| cx.notify()),
            memory,
        }
    }

    /// What the page lists of `list`: the memories of its place, and on You
    /// the Unsorted row. While the switch is off, a line says that running
    /// chats go on as they were.
    fn sections(&self, list: &MemoryList, cx: &mut Context<'_, Self>) -> Vec<AnyElement> {
        let memory = self.memory.read(cx);
        let scope = memory.scope();
        let Some((_, place)) = memory.home(cx) else {
            return Vec::new();
        };
        let held: Vec<&MemoryInfo> = list
            .groups
            .iter()
            .filter(|group| group.place == place)
            .flat_map(|group| &group.rows)
            .collect();
        let now = ensemblr_ui::clock::now_ms(cx);
        let count = held.len();
        // shortcut: every row is laid out, on screen or not; the largest repository holds about 30, so draw a virtual list once a page holds hundreds.
        let rows: Vec<AnyElement> = held
            .into_iter()
            .enumerate()
            .map(|(at, info)| {
                let corners = (at == 0, at + 1 == count);
                row(&self.memory, info, &place, now, corners, cx)
            })
            .collect();
        let off = (!list.on).then(|| words::OFF.get());
        let (line, body) = if rows.is_empty() {
            (None, empty(off.unwrap_or_else(|| words::EMPTY.get()), cx))
        } else {
            (off, group(rows, cx).into_any_element())
        };
        match scope {
            Scope::You => {
                let all = section(words::ALL.get(), line, body, cx).into_any_element();
                std::iter::once(all)
                    .chain(self.unsorted(list, cx))
                    .collect()
            }
            Scope::Project(_) => vec![
                v_flex()
                    .gap_3()
                    .children(line.map(|line| note(line, cx).px(px(space::CARD))))
                    .child(body)
                    .into_any_element(),
            ],
        }
    }

    /// The one row for the folders of `list` no repository matched, with how
    /// many memories they hold; none when there is nothing.
    fn unsorted(&self, list: &MemoryList, cx: &mut Context<'_, Self>) -> Option<AnyElement> {
        let count: usize = shown::unsorted(list).map(|g| g.rows.len()).sum();
        if count == 0 {
            return None;
        }
        let memory = self.memory.clone();
        let open = Button::new("memory-unsorted")
            .probe("memory-unsorted")
            .outline()
            .dense()
            .label(words::count(count))
            .accessibility_label(words::UNSORTED)
            .on_click(move |_, window, cx| dialogs::unsorted(&memory, window, cx));
        let line = if list.on {
            words::UNSORTED_LINE
        } else {
            words::UNSORTED_LINE_OFF
        };
        let line = setting_row(
            words::UNSORTED.get(),
            Some(line.get().into()),
            open.into_any_element(),
            None,
            cx,
        );
        Some(group(vec![line], cx).into_any_element())
    }
}

/// What opens a memory's dialog, from its row and from its menu.
type Open = Rc<dyn Fn(&mut Window, &mut App)>;

/// One memory of `place`, listed by the page of `memory`: its summary and when
/// it was saved, at `now`. A click anywhere on it opens it; the ⋯ menu edits
/// or deletes it. `corners` says whether it fills its card's top and bottom.
fn row(
    memory: &Entity<MemoryModel>,
    info: &MemoryInfo,
    place: &MemoryPlace,
    now: u64,
    corners: (bool, bool),
    cx: &App,
) -> AnyElement {
    let (edited, held, place) = (memory.clone(), info.clone(), place.clone());
    let open: Open = Rc::new(move |window, cx| {
        dialogs::edit(&edited, &held, place.clone(), window, cx);
    });
    let click = open.clone();
    let hover = Fill::Quiet.color(cx);
    h_flex()
        .id(ElementId::Name(format!("memory-row-{}", info.id).into()))
        .gap_4()
        .items_center()
        .px(px(space::CARD))
        .py_2()
        .when(corners.0, Styled::rounded_t_lg)
        .when(corners.1, Styled::rounded_b_lg)
        .cursor_pointer()
        .hover(move |style| style.bg(hover))
        .on_click(move |_, window, cx| click(window, cx))
        .probe(format!("memory-row-{}", info.name))
        .child(memory_words(info, now, cx))
        .child(
            div()
                .flex_none()
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .child(menu(memory, info, open)),
        )
        .into_any_element()
}

/// `info`'s summary, cut at two lines, and at its right when it was saved, at
/// `now`; the tooltip there also names who saved it.
fn memory_words(info: &MemoryInfo, now: u64, cx: &App) -> Div {
    let description = SharedString::from(info.description.clone());
    h_flex()
        .flex_1()
        .min_w_0()
        .gap_4()
        .items_center()
        .child(
            div()
                .flex_1()
                .min_w_0()
                .text_body()
                .line_clamp(2)
                .text_ellipsis()
                .child(description),
        )
        .child(
            note(shown::saved(info, now), cx)
                .id("saved")
                .flex_none()
                .tip(shown::saved_by(info, now)),
        )
}

/// The ⋯ menu of `info`: Edit, which `open` does, and Delete.
fn menu(memory: &Entity<MemoryModel>, info: &MemoryInfo, open: Open) -> AnyElement {
    let (memory, info) = (memory.clone(), info.clone());
    let label = words::actions_for(&info.description);
    Button::new(ElementId::Name(format!("memory-more-{}", info.id).into()))
        .probe(format!("memory-row-more-{}", info.name))
        .dense()
        .ghost()
        .icon(IconName::Ellipsis)
        .accessibility_label(label.clone())
        .tip(label)
        .dropdown_menu_with_anchor(Anchor::TopRight, move |menu, window, cx| {
            let open = open.clone();
            let edit = MenuRow::new(words::EDIT).on_click(move |_, window, cx| {
                let open = open.clone();
                window.defer(cx, move |window, cx| open(window, cx));
            });
            let (memory, info) = (memory.clone(), info.clone());
            let delete = MenuRow::new(words::DELETE)
                .danger()
                .on_click(move |_, window, cx| {
                    let (memory, info) = (memory.clone(), info.clone());
                    window.defer(cx, move |window, cx| {
                        dialogs::delete(&memory, &info, window, cx);
                    });
                });
            Menu::new().rows([edit, delete]).build(menu, window, cx)
        })
        .into_any_element()
}

#[cfg(test)]
mod tests;
