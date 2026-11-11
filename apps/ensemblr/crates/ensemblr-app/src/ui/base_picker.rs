//! The Base branch picker, from the title band's "into <branch>": one
//! search over the Project's branches, the current base checked. Enter or
//! a click sets the one picked as the Workspace's Base branch, what its
//! diff compares against and a new pull request opens into, and closes;
//! the worktree stays as it is. Which rows show is
//! `model::branch_picker`'s; this only shows them.

use std::rc::Rc;

use ensemblr_client::{BranchInfo, ClientError};
use ensemblr_core::WorkspaceId;
use ensemblr_ui::state::Fill;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, AppContext as _, Context, Entity, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, ScrollStrategy, SharedString, StatefulInteractiveElement as _,
    Styled as _, Subscription, UniformListScrollHandle, Window, div, px, uniform_list,
};
use gpui_component::input::{Enter, Input, InputEvent, InputState, MoveDown, MoveUp};
use gpui_component::{ActiveTheme as _, Icon, IconName, Sizable as _, WindowExt as _, h_flex};

use crate::model::branch_picker::{self, BaseChoice};
use crate::state::app::AppState;
use crate::strings::{base_picker as words, failures};
use crate::ui::projects::Loaded;

/// A row's height: one line.
const ROW: f32 = ensemblr_ui::space::rows::ROW;

/// The most rows the list shows at once, each whole.
const VISIBLE: usize = 8;

/// The Base branch picker's view.
pub(crate) struct BasePicker {
    app: Entity<AppState>,
    workspace: WorkspaceId,
    search: Entity<InputState>,
    text: String,
    branches: Loaded<Vec<BranchInfo>>,
    rows: Rc<[BaseChoice]>,
    selected: usize,
    scroll: UniformListScrollHandle,
    /// A base on its way: nothing else is set meanwhile.
    setting: bool,
    _subscriptions: [Subscription; 2],
}

/// Opens the picker on `workspace`'s Project's branches.
pub(crate) fn open(
    app: &Entity<AppState>,
    workspace: WorkspaceId,
    window: &mut Window,
    cx: &mut App,
) -> Entity<BasePicker> {
    let view = cx.new(|cx| BasePicker::new(app.clone(), workspace, window, cx));
    let shown = view.clone();
    // A search over results: its field says what it is, Esc closes it.
    ensemblr_ui::dialog::open(
        ensemblr_ui::dialog::Kind::Search,
        ensemblr_ui::dialog::Size::Medium,
        window,
        cx,
        move |dialog, _, _| {
            (
                SharedString::default(),
                ensemblr_ui::dialog::at_foot(dialog).child(shown.clone()),
            )
        },
    );
    // The dialog takes focus as it opens: the search takes it after.
    let search = view.read(cx).search.clone();
    window.defer(cx, move |window, cx| {
        search.update(cx, |search, cx| search.focus(window, cx));
    });
    view
}

impl BasePicker {
    fn new(
        app: Entity<AppState>,
        workspace: WorkspaceId,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let search = cx.new(|cx| InputState::new(window, cx).placeholder(words::SEARCH));
        let typed = cx.subscribe(&search, |this, search, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                search.read(cx).value().trim().clone_into(&mut this.text);
                this.refilter(true, cx);
            }
        });
        // The check follows the Workspace's base as the daemon answers.
        let followed = cx.observe(&app, |this, _, cx| this.refilter(false, cx));
        let mut picker = Self {
            app,
            workspace,
            search,
            text: String::new(),
            branches: Loaded::Loading,
            rows: Rc::from(Vec::new()),
            selected: 0,
            scroll: UniformListScrollHandle::new(),
            setting: false,
            _subscriptions: [typed, followed],
        };
        picker.load(cx);
        picker
    }

    /// Asks the daemon for the Project's branches.
    fn load(&mut self, cx: &mut Context<'_, Self>) {
        let app = self.app.read(cx);
        let project = app
            .store()
            .workspace(self.workspace)
            .map(|summary| summary.project);
        let (Some(client), Some(io), Some(project)) =
            (app.client().cloned(), app.io().cloned(), project)
        else {
            self.branches = Loaded::Failed(failures::of(&ClientError::Disconnected));
            cx.notify();
            return;
        };
        let branches = io.run(async move { client.list_branches(project).await });
        cx.spawn(async move |this, cx| {
            let answer = branches.await.unwrap_or(Err(ClientError::Disconnected));
            let _gone = this.update(cx, |this, cx| {
                this.branches = match answer {
                    Ok(listed) => Loaded::Ready(listed),
                    Err(error) => Loaded::Failed(failures::of(&error)),
                };
                this.refilter(true, cx);
            });
        })
        .detach();
    }

    /// Works the rows out again; `reset` puts the selection on the current
    /// base, else the first row.
    fn refilter(&mut self, reset: bool, cx: &mut Context<'_, Self>) {
        let rows = match &self.branches {
            Loaded::Ready(branches) => {
                let app = self.app.read(cx);
                let summary = app.store().workspace(self.workspace);
                let own = summary.map_or("", |summary| summary.branch.as_str());
                let base = summary
                    .and_then(|summary| summary.base.as_ref())
                    .map(ensemblr_core::BaseBranch::as_str);
                branch_picker::base_choices(branches, own, base, &self.text)
            }
            Loaded::Loading | Loaded::Failed(_) => Vec::new(),
        };
        self.selected = if reset {
            rows.iter().position(|row| row.current).unwrap_or(0)
        } else {
            self.selected.min(rows.len().saturating_sub(1))
        };
        if reset {
            self.scroll
                .scroll_to_item(self.selected, ScrollStrategy::Nearest);
        }
        self.rows = Rc::from(rows);
        cx.notify();
    }

    fn on_up(&mut self, _: &MoveUp, _: &mut Window, cx: &mut Context<'_, Self>) {
        cx.stop_propagation();
        self.step(-1, cx);
    }

    fn on_down(&mut self, _: &MoveDown, _: &mut Window, cx: &mut Context<'_, Self>) {
        cx.stop_propagation();
        self.step(1, cx);
    }

    fn on_enter(&mut self, _: &Enter, window: &mut Window, cx: &mut Context<'_, Self>) {
        cx.stop_propagation();
        self.pick(self.selected, window, cx);
    }

    fn step(&mut self, by: isize, cx: &mut Context<'_, Self>) {
        let count = self.rows.len();
        if count == 0 {
            return;
        }
        self.selected = (self.selected.cast_signed() + by)
            .rem_euclid(count.cast_signed())
            .cast_unsigned();
        self.scroll
            .scroll_to_item(self.selected, ScrollStrategy::Nearest);
        cx.notify();
    }

    /// Sets row `at` as the Base branch and closes once the daemon took
    /// it; the current one only closes. A refusal is said in a toast, and
    /// the picker stays to try another.
    fn pick(&mut self, at: usize, window: &mut Window, cx: &mut Context<'_, Self>) {
        let Some(choice) = self.rows.get(at).cloned() else {
            return;
        };
        if self.setting {
            return;
        }
        if choice.current {
            window.close_dialog(cx);
            return;
        }
        let handle = window.window_handle();
        let workspace = self.workspace;
        let set = self.app.update(cx, |app, cx| {
            app.set_base(workspace, choice.name, Some(handle), cx)
        });
        self.setting = true;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let taken = set.await;
            let shown = this.update(cx, |this, cx| {
                this.setting = false;
                cx.notify();
            });
            if taken && shown.is_ok() {
                let _closed = handle.update(cx, |_, window, cx| window.close_dialog(cx));
            }
        })
        .detach();
    }

    /// The rows, or one line saying why there are none.
    fn list(&self, cx: &mut Context<'_, Self>) -> AnyElement {
        let rows = Rc::clone(&self.rows);
        let count = rows.len();
        if count == 0 {
            return status(self.status(), cx);
        }
        let height = ensemblr_ui::dialog::list_height(count, ROW, VISIBLE);
        let (selected, setting) = (self.selected, self.setting);
        let this = cx.entity().downgrade();
        uniform_list("base-picker-rows", count, move |range, _, cx| {
            range
                .filter_map(|at| Some((at, rows.get(at)?)))
                .map(|(at, choice)| row(at, choice, at == selected && !setting, &this, cx))
                .collect()
        })
        .h(height)
        .track_scroll(&self.scroll)
        .into_any_element()
    }

    /// Why the list is empty: still loading, a failure, or nothing.
    fn status(&self) -> String {
        match &self.branches {
            Loaded::Loading => words::LOADING.to_owned(),
            Loaded::Failed(why) => why.clone(),
            Loaded::Ready(_) => words::nothing(!self.text.is_empty()).to_owned(),
        }
    }
}

impl Render for BasePicker {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let list = self.list(cx);
        gpui_component::v_flex()
            .w_full()
            .gap_2()
            .capture_action(cx.listener(Self::on_up))
            .capture_action(cx.listener(Self::on_down))
            .capture_action(cx.listener(Self::on_enter))
            .child(Input::new(&self.search).prefix(Icon::new(IconName::Search).small()))
            .child(
                gpui_component::v_flex()
                    .child(
                        div()
                            .h(px(1.))
                            .mx(px(-ensemblr_ui::dialog::PADDING))
                            .bg(cx.theme().border),
                    )
                    .child(ensemblr_ui::dialog::list(list)),
            )
    }
}

/// One line where the rows go.
fn status(text: String, cx: &App) -> AnyElement {
    h_flex()
        .h(px(ROW * 2.))
        .justify_center()
        .text_body()
        .text_color(cx.theme().muted_foreground)
        .child(text)
        .into_any_element()
}

/// Row `at`: the branch glyph and name, "Remote" for one only the remote
/// has, and a check on the current base. A click selects it; a double
/// click sets it, as Enter does.
fn row(
    at: usize,
    choice: &BaseChoice,
    selected: bool,
    this: &gpui::WeakEntity<BasePicker>,
    cx: &App,
) -> AnyElement {
    let muted = cx.theme().muted_foreground;
    let pick = this.clone();
    h_flex()
        .id(SharedString::from(format!("base-picker-{at}")))
        .debug_selector(move || format!("base-picker-row-{at}"))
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
                this.selected = at;
                cx.notify();
                if event.click_count() >= 2 {
                    this.pick(at, window, cx);
                }
            });
        })
        .child(
            Icon::default()
                .path("icons/git-branch.svg")
                .size(px(16.))
                .text_color(muted),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .font_family(cx.theme().mono_font_family.clone())
                .text_body()
                .child(SharedString::from(choice.name.clone())),
        )
        .when(choice.remote_only, |row| {
            row.child(
                div()
                    .flex_none()
                    .text_small()
                    .text_color(muted)
                    .child(words::REMOTE),
            )
        })
        .when(choice.current, |row| {
            row.child(
                Icon::new(IconName::Check)
                    .size(px(16.))
                    .text_color(cx.theme().foreground),
            )
        })
        .into_any_element()
}
