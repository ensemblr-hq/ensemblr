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
use ensemblr_ui::settings_parts::{alert, group, note, row};
use ensemblr_ui::space;
use ensemblr_ui::tooltip::Tipped as _;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::{
    Anchor, AnyElement, AnyView, App, AppContext as _, Context, Div, ElementId, Entity, FontWeight,
    InteractiveElement as _, IntoElement, ParentElement as _, Render, SharedString,
    StatefulInteractiveElement as _, Styled as _, Subscription, Window, div, px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::menu::DropdownMenu as _;
use gpui_component::{ActiveTheme as _, IconName, h_flex, v_flex};

use super::pane::PaneContext;
use super::repo::{empty, refused};
use super::row::form::{Form, pane_view, stack};
use crate::model::memory::{self as shown, Destination};
use crate::model::settings::Pane;
use crate::state::app::AppState;
use crate::state::memory::{MemoryModel, Scope};
use crate::strings::memory as words;

/// You → Memory, for the Environment `context` edits, built in `window` and
/// `cx`.
pub(super) fn pane(context: &PaneContext, window: &mut Window, cx: &mut App) -> AnyView {
    let app = context.app.clone();
    pane_view(context, window, cx, |config, window, cx| {
        let env = config.read(cx).env();
        let form = Form::new(Pane::Memory, config, window, cx);
        MemoryPane::new(app, Scope::Environment(env), Some(form), cx)
    })
}

/// Repository → Memory of the Project `context` names, built in `cx`.
pub(super) fn repo_pane(context: &PaneContext, cx: &mut App) -> AnyView {
    let (app, project) = (context.app.clone(), context.project);
    cx.new(|cx| MemoryPane::new(app, Scope::Project(project), None, cx))
        .into()
}

/// The Add button of the page's title, read through `cx`; `None` when `view`
/// isn't a Memory page.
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
            .on_click(move |_, window, cx| {
                dialogs::add(&memory, window, cx);
            })
            .into_any_element(),
    )
}

/// A Memory page, while it shows: You → Memory with the switch, or a
/// repository's without it.
struct MemoryPane {
    /// The switch; `None` on a repository's page.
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
    /// Draws the switch, what stands over the list, and the memories.
    fn render(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let mut sections = Vec::new();
        if let Some(form) = &self.form {
            sections.push(form.body(&[SettingId::SharedMemory], Vec::new(), window, cx));
            let off = form
                .row(SettingId::SharedMemory, cx)
                .is_some_and(|row| !row.on());
            if off {
                sections.push(alert(
                    IconName::Info,
                    cx.theme().muted_foreground,
                    words::OFF.get(),
                    cx,
                ));
            }
        }
        let memory = self.memory.read(cx);
        let failure = memory.failure().cloned();
        let list = memory.list().cloned();
        sections.extend(failure.as_ref().map(|failure| refused(failure, cx)));
        match list {
            Some(list) => sections.extend(self.sections(&list, cx)),
            None if failure.is_none() => sections.push(empty(words::LOADING.get(), cx)),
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

    /// What the page lists of `list`: on You, the memories for all
    /// repositories and the Unsorted row; on a repository's, its own.
    fn sections(&self, list: &MemoryList, cx: &mut Context<'_, Self>) -> Vec<AnyElement> {
        let scope = self.memory.read(cx).scope();
        let held = list.groups.iter().filter(|held| match scope {
            Scope::Environment(_) => held.place == MemoryPlace::All,
            Scope::Project(project) => project.is_some_and(|id| held.projects.contains(&id)),
        });
        let now = ensemblr_ui::clock::now_ms(cx);
        let places = shown::destinations(&self.memory.read(cx).projects(cx));
        let rows: Vec<AnyElement> = held
            .flat_map(|held| held.rows.iter().map(|info| (info, &held.place)))
            .map(|(info, place)| self.row(info, place, now, &places, cx))
            .collect();
        let has_rows = !rows.is_empty();
        let body = has_rows.then(|| group(rows, cx).into_any_element());
        match scope {
            Scope::Environment(_) => {
                let body = body.unwrap_or_else(|| empty(words::EMPTY_ALL.get(), cx));
                let all = section(words::ALL.get().to_owned(), None, body, cx);
                std::iter::once(all)
                    .chain(self.unsorted(list, cx))
                    .collect()
            }
            Scope::Project(_) => {
                vec![body.unwrap_or_else(|| empty(words::EMPTY_REPOSITORY.get(), cx))]
            }
        }
    }

    /// The one row for what no repository page shows, with how many there
    /// are; none when there is nothing.
    fn unsorted(&self, list: &MemoryList, cx: &mut Context<'_, Self>) -> Option<AnyElement> {
        let count: usize = shown::unsorted(list).iter().map(|g| g.rows.len()).sum();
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
        let line = row(
            words::UNSORTED.get(),
            Some(words::UNSORTED_LINE.get().into()),
            open.into_any_element(),
            None,
            cx,
        );
        Some(group(vec![line], cx).into_any_element())
    }

    /// One memory of `place`: its description, then its type, who saved it and
    /// when. A click opens it; the ⋯ menu edits or deletes it.
    fn row(
        &self,
        info: &MemoryInfo,
        place: &MemoryPlace,
        now: u64,
        destinations: &[Destination],
        cx: &mut Context<'_, Self>,
    ) -> AnyElement {
        let key = SharedString::from(info.id.to_string());
        let (memory, held, from) = (self.memory.clone(), info.clone(), place.clone());
        let places = destinations.to_vec();
        let edit: Open = Rc::new(move |window, cx| {
            dialogs::edit(&memory, &held, from.clone(), &places, window, cx);
        });
        let open = edit.clone();
        let words = memory_words(info, now, cx)
            .id(ElementId::Name(key.clone()))
            .flex_1()
            .cursor_pointer()
            .on_click(move |_, window, cx| open(window, cx))
            .probe(format!("memory-row-{}", info.name));
        h_flex()
            .gap_4()
            .items_start()
            .px(px(space::CARD))
            .py_3()
            .child(words)
            .child(
                div()
                    .flex_none()
                    .child(menu(&self.memory, &key, info, Some(edit))),
            )
            .into_any_element()
    }
}

/// `info`'s description, cut at two lines, over its type, who saved it and
/// when at `now`.
fn memory_words(info: &MemoryInfo, now: u64, cx: &App) -> Div {
    let description = SharedString::from(info.description.clone());
    v_flex()
        .min_w_0()
        .gap_1()
        .child(
            div()
                .text_body()
                .font_weight(FontWeight::MEDIUM)
                .line_clamp(2)
                .text_ellipsis()
                .child(description),
        )
        .child(note(shown::line(info, now), cx))
}

/// What opens a memory's dialog, from its row's menu.
type Open = Rc<dyn Fn(&mut Window, &mut App)>;

/// The ⋯ menu of `info`: Edit where `edit` opens it, and Delete.
fn menu(
    memory: &Entity<MemoryModel>,
    key: &str,
    info: &MemoryInfo,
    edit: Option<Open>,
) -> AnyElement {
    let (memory, info) = (memory.clone(), info.clone());
    Button::new(ElementId::Name(format!("memory-more-{key}").into()))
        .probe(format!("memory-row-more-{}", info.name))
        .dense()
        .ghost()
        .icon(IconName::Ellipsis)
        .accessibility_label(words::actions_for(&info.name))
        .tip(words::actions_for(&info.name))
        .dropdown_menu_with_anchor(Anchor::TopRight, move |menu, window, cx| {
            let edit = edit.clone().map(|edit| {
                MenuRow::new(words::EDIT).on_click(move |_, window, cx| {
                    let edit = edit.clone();
                    window.defer(cx, move |window, cx| edit(window, cx));
                })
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
            Menu::new()
                .rows(edit.into_iter().chain([delete]))
                .build(menu, window, cx)
        })
        .into_any_element()
}

/// A group's heading, `title` with `line` under it, over `body`.
fn section(title: String, line: Option<&'static str>, body: AnyElement, cx: &App) -> AnyElement {
    v_flex()
        .gap_3()
        .child(
            v_flex()
                .gap_1()
                .px(px(space::CARD))
                .child(div().text_section().child(title))
                .children(line.map(|line| note(line, cx))),
        )
        .child(body)
        .into_any_element()
}

#[cfg(test)]
mod tests;
