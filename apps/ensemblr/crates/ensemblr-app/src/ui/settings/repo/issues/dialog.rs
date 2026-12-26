//! The dialog that adds an Issue link: one search over every connected
//! account's teams and projects of one tracker, what is linked checked. Enter or
//! a double click links the one picked and closes; how that went shows in the
//! pane. Built as the Base branch picker is (`ui::base_picker`).

use std::rc::Rc;

use ensemblr_core::integrations::{LinkKind, LinkTracker};
use ensemblr_ui::dialog::{self, Dialog, Size};
use ensemblr_ui::language::FollowsLanguage as _;
use ensemblr_ui::settings_parts::note;
use ensemblr_ui::space;
use ensemblr_ui::state::Fill;
use ensemblr_ui::tooltip::Tipped as _;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, AppContext as _, Context, Entity, FocusHandle, Focusable as _,
    InteractiveElement as _, IntoElement, ParentElement as _, Render, ScrollStrategy, SharedString,
    StatefulInteractiveElement as _, Styled as _, Subscription, Task, UniformListScrollHandle,
    WeakEntity, Window, div, px, relative, uniform_list,
};
use gpui_component::input::{Input, InputEvent, InputState, MoveDown, MoveUp};
use gpui_component::{ActiveTheme as _, Icon, IconName, Sizable as _, h_flex, v_flex};

use super::unread;
use crate::model::settings::issue_links::{self as links, IssueChoice};
use crate::state::issue_links::IssueLists;
use crate::state::repo_settings::RepoSettings;
use crate::strings::issue_links as words;
use crate::ui::create_from::step_through;

/// A row's height: one line.
const ROW: f32 = space::rows::ROW;

/// The most rows the list shows at once, each whole.
const VISIBLE: usize = 8;

/// How much of a row what a thing is and whose may take, so a long
/// organization never pushes the name out.
const LINE_SHARE: f32 = 0.45;

/// One row: something that can be linked, and whether it is.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Offered {
    choice: IssueChoice,
    linked: bool,
}

/// The dialog's view.
pub(super) struct LinkPicker {
    state: Entity<RepoSettings>,
    lists: Entity<IssueLists>,
    tracker: LinkTracker,
    search: Entity<InputState>,
    text: String,
    rows: Rc<[Offered]>,
    /// The row Enter links; `None` with no row, or once the one selected went
    /// away, until another is chosen.
    selected: Option<usize>,
    /// The row that was selected went away.
    lost: bool,
    scroll: UniformListScrollHandle,
    _subscriptions: [Subscription; 3],
}

/// Opens the dialog over what `lists` offers for `tracker`, asking again for
/// what couldn't be read. A pick is sent through `state`.
pub(super) fn open(
    state: &Entity<RepoSettings>,
    lists: &Entity<IssueLists>,
    tracker: LinkTracker,
    window: &mut Window,
    cx: &mut App,
) -> Entity<LinkPicker> {
    lists.update(cx, IssueLists::retry);
    let view = cx.new(|cx| LinkPicker::new(state.clone(), lists.clone(), tracker, window, cx));
    dialog::open(Size::Medium, &view, window, cx);
    view
}

impl LinkPicker {
    /// The view over `state` and `lists`, for `tracker`, following both.
    fn new(
        state: Entity<RepoSettings>,
        lists: Entity<IssueLists>,
        tracker: LinkTracker,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let search = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder_following(window, cx, move || words::search(tracker))
        });
        let typed = cx.subscribe(&search, |this, search, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                search.read(cx).value().trim().clone_into(&mut this.text);
                this.refilter(true, cx);
            }
        });
        let subscriptions = [
            typed,
            cx.observe(&lists, |this, _, cx| this.refilter(false, cx)),
            cx.observe(&state, |this, _, cx| this.refilter(false, cx)),
        ];
        let mut picker = Self {
            state,
            lists,
            tracker,
            search,
            text: String::new(),
            rows: Rc::from(Vec::new()),
            selected: None,
            lost: false,
            scroll: UniformListScrollHandle::new(),
            _subscriptions: subscriptions,
        };
        picker.refilter(true, cx);
        picker
    }

    /// Works the rows out again through `cx`. `reset` selects the first;
    /// otherwise the selection stays on what it was on, scrolled into view,
    /// while accounts answer. When that went away nothing is selected, so Enter
    /// can't link another thing than the one chosen.
    fn refilter(&mut self, reset: bool, cx: &mut Context<'_, Self>) {
        let held = self
            .state
            .read(cx)
            .view()
            .map(|view| view.issue_links.of(self.tracker).clone())
            .unwrap_or_default();
        let offers = self.lists.read(cx).offers(self.tracker);
        let linked = links::linked(&held, offers);
        let rows: Vec<Offered> = links::search(&offers.choices(), &self.text)
            .into_iter()
            .map(|choice| Offered {
                linked: linked.contains(&(choice.kind, choice.id.clone())),
                choice,
            })
            .collect();
        let chosen = self.selected.filter(|_| !reset);
        let first = (!rows.is_empty()).then_some(0);
        self.selected = match chosen.and_then(|at| self.rows.get(at)) {
            Some(chosen) => rows.iter().position(|row| {
                (row.choice.kind, &row.choice.id) == (chosen.choice.kind, &chosen.choice.id)
            }),
            None if self.lost && !reset => None,
            None => first,
        };
        self.lost = self.selected.is_none() && (chosen.is_some() || (self.lost && !reset));
        if let Some(at) = self.selected {
            self.scroll.scroll_to_item(at, ScrollStrategy::Nearest);
        }
        self.rows = Rc::from(rows);
        cx.notify();
    }

    /// Selects the row above, for the field's Up.
    fn on_up(&mut self, _: &MoveUp, _: &mut Window, cx: &mut Context<'_, Self>) {
        cx.stop_propagation();
        self.step(-1, cx);
    }

    /// Selects the row below, for the field's Down.
    fn on_down(&mut self, _: &MoveDown, _: &mut Window, cx: &mut Context<'_, Self>) {
        cx.stop_propagation();
        self.step(1, cx);
    }

    /// Moves the selection `by` rows through `cx`; with none, to the first row
    /// or, going up, the last.
    fn step(&mut self, by: isize, cx: &mut Context<'_, Self>) {
        if self.rows.is_empty() {
            return;
        }
        let mut at = self
            .selected
            .unwrap_or(if by > 0 { self.rows.len() - 1 } else { 0 });
        step_through(&mut at, by, self.rows.len(), &self.scroll);
        self.select(at, cx);
    }

    /// Selects row `at` through `cx`.
    fn select(&mut self, at: usize, cx: &mut Context<'_, Self>) {
        self.selected = Some(at);
        self.lost = false;
        cx.notify();
    }

    /// Links the selected row, unless it is linked already. Answers whether the
    /// dialog is done: not while no row is selected, or a change is on its way.
    fn pick(&self, cx: &mut Context<'_, Self>) -> bool {
        let Some(picked) = self.selected.and_then(|at| self.rows.get(at)) else {
            return false;
        };
        if picked.linked {
            return true;
        }
        let list = {
            let state = self.state.read(cx);
            if state.pending() {
                return false;
            }
            let Some(view) = state.view() else {
                return false;
            };
            links::added(
                view.issue_links.of(self.tracker),
                &picked.choice,
                self.lists.read(cx).offers(self.tracker),
            )
        };
        let tracker = self.tracker;
        self.state.update(cx, |state, cx| {
            state.set_issue_links(tracker, Some(list), cx);
        });
        true
    }

    /// The rows, or one line saying why there are none; `None` when the
    /// accounts that couldn't be read say it instead.
    fn list(&self, cx: &mut Context<'_, Self>) -> Option<AnyElement> {
        let count = self.rows.len();
        if count == 0 {
            return self.status(cx).map(|text| status(text, cx));
        }
        let height = ensemblr_ui::result_list::list_height(count, ROW, VISIBLE);
        let (rows, selected, tracker) = (Rc::clone(&self.rows), self.selected, self.tracker);
        let marks = rows.iter().any(|row| row.linked);
        let this = cx.entity().downgrade();
        let list = uniform_list("issue-links-rows", count, move |range, _, cx| {
            range
                .filter_map(|at| Some((at, rows.get(at)?)))
                .map(|(at, offered)| {
                    let look = Look {
                        marks,
                        selected: selected == Some(at),
                        count,
                    };
                    row(at, offered, tracker, look, &this, cx)
                })
                .collect()
        })
        .h(height)
        .track_scroll(&self.scroll);
        Some(
            div()
                .id("issue-links-list")
                .role(gpui::Role::ListBox)
                .aria_label(words::search(self.tracker))
                .relative()
                .child(list)
                .child(ensemblr_ui::scrollbars::pane_edge(&self.scroll))
                .into_any_element(),
        )
    }

    /// Why the list is empty: still loading, or nothing there or found; `None`
    /// when no account could be read.
    fn status(&self, cx: &App) -> Option<SharedString> {
        let lists = self.lists.read(cx);
        let offers = lists.offers(self.tracker);
        if !offers.choices().is_empty() {
            return Some(words::nothing(self.tracker, true).into());
        }
        if let Some(failure) = lists.failure() {
            return Some(failure.clone());
        }
        if offers.loading() {
            return Some(words::LOADING.into());
        }
        unread(offers, cx)
            .is_none()
            .then(|| words::nothing(self.tracker, false).into())
    }

    /// What stands under the rows, or `alone` in their place: the accounts that
    /// couldn't be read, and that Linear's projects go on.
    fn foot(&self, alone: bool, cx: &App) -> Option<AnyElement> {
        let offers = self.lists.read(cx).offers(self.tracker);
        let unread = unread(offers, cx);
        let cut = offers.cut_short(LinkKind::Project);
        (unread.is_some() || cut).then(|| {
            v_flex()
                .gap_1()
                .when(alone, |foot| foot.pt(px(space::DIALOG)))
                .pb(px(space::DIALOG))
                .children(unread)
                .when(cut, |foot| {
                    foot.child(div().px(px(space::CARD)).child(note(words::CUT_SHORT, cx)))
                })
                .into_any_element()
        })
    }
}

impl Dialog for LinkPicker {
    /// A search has no title: its field says what it is.
    fn title(&self, _: &Context<'_, Self>) -> Option<SharedString> {
        None
    }

    /// Answers the search field's focus handle, read through `cx`.
    fn first(&self, cx: &App) -> Option<FocusHandle> {
        Some(self.search.focus_handle(cx))
    }

    /// Links the selected row through `cx`. Answers whether the dialog closes.
    fn submit(
        &mut self,
        _: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Task<Result<bool, SharedString>> {
        Task::ready(Ok(self.pick(cx)))
    }
}

impl Render for LinkPicker {
    /// Draws the field over the rows and what stands under them.
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let list = self.list(cx);
        let foot = self.foot(list.is_none(), cx);
        v_flex()
            .w_full()
            .gap_2()
            .pt(px(space::DIALOG))
            .px(px(space::DIALOG))
            .capture_action(cx.listener(Self::on_up))
            .capture_action(cx.listener(Self::on_down))
            .child(Input::new(&self.search).prefix(Icon::new(IconName::Search).small()))
            .child(
                v_flex()
                    .child(div().h(px(1.)).mx(px(-space::DIALOG)).bg(cx.theme().border))
                    .children(list.map(ensemblr_ui::result_list::list))
                    .children(foot),
            )
    }
}

/// `text`, one line where the rows go.
fn status(text: SharedString, cx: &App) -> AnyElement {
    h_flex()
        .min_h(px(ROW * 2.))
        .justify_center()
        .text_body()
        .text_color(cx.theme().muted_foreground)
        .child(text)
        .into_any_element()
}

/// The mark of a thing of `kind` of `tracker`: a team's people, a Linear
/// project's box or a Kaneo project's board.
const fn mark(kind: LinkKind, tracker: LinkTracker) -> &'static str {
    match (tracker, kind) {
        (LinkTracker::Linear, LinkKind::Project) => "icons/box.svg",
        (LinkTracker::Linear, LinkKind::Container) => "icons/users.svg",
        (LinkTracker::Kaneo, _) => "icons/square-kanban.svg",
    }
}

/// How a row looks among the others.
#[derive(Debug, Clone, Copy)]
struct Look {
    /// A row of the list has a check, whose place every row keeps free so that
    /// the column before it stays straight.
    marks: bool,
    /// It is the one Enter links.
    selected: bool,
    /// How many rows there are.
    count: usize,
}

/// Row `at` for `offered`, drawn as `look` says: its mark and name, what it is
/// and whose, and a check when it is linked. A click selects it in `this`; a
/// double click links it, as Enter does.
fn row(
    at: usize,
    offered: &Offered,
    tracker: LinkTracker,
    look: Look,
    this: &WeakEntity<LinkPicker>,
    cx: &App,
) -> AnyElement {
    let muted = cx.theme().muted_foreground;
    let pick = this.clone();
    let line = words::choice_line(&offered.choice, tracker);
    let Look {
        marks,
        selected,
        count,
    } = look;
    h_flex()
        .id(SharedString::from(format!("issue-links-{at}")))
        .debug_selector(move || format!("issue-links-row-{at}"))
        .role(gpui::Role::ListBoxOption)
        .aria_label(words::choice(&offered.choice, tracker, offered.linked))
        .aria_selected(selected)
        .aria_position_in_set(at + 1)
        .aria_size_of_set(count)
        .w_full()
        .h(px(ROW))
        .gap_3()
        .px_3()
        .rounded(cx.theme().radius)
        .cursor_pointer()
        .when(selected, |row| row.bg(Fill::Selected.color(cx)))
        .when(!selected, |row| {
            row.hover(|row| row.bg(Fill::Hover.color(cx)))
        })
        .on_click(move |event, window, cx| {
            let _gone = pick.update(cx, |this, cx| {
                this.select(at, cx);
                if event.click_count() >= 2 {
                    dialog::submit(window, cx);
                }
            });
        })
        .child(
            Icon::default()
                .path(mark(offered.choice.kind, tracker))
                .size(px(16.))
                .flex_none()
                .text_color(muted),
        )
        .child(
            div()
                .id(SharedString::from(format!("issue-links-name-{at}")))
                .flex_1()
                .min_w_0()
                .truncate()
                .text_body()
                .child(SharedString::from(offered.choice.name.clone()))
                .tip(SharedString::from(offered.choice.name.clone())),
        )
        .children(line.map(|line| {
            div()
                .flex_none()
                .max_w(relative(LINE_SHARE))
                .truncate()
                .text_small()
                .text_color(muted)
                .child(line)
        }))
        .when(marks, |row| {
            row.child(
                div()
                    .flex_none()
                    .size(px(16.))
                    .children(offered.linked.then(|| {
                        Icon::new(IconName::Check)
                            .size(px(16.))
                            .text_color(cx.theme().foreground)
                    })),
            )
        })
        .into_any_element()
}
