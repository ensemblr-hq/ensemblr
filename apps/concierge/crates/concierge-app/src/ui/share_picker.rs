//! The Share picker (ADR 0039): what another app sent, at the top, then a
//! search field and the Tasks to put it in, "New Task" among them. It floats
//! where the Quick panel does and works from the keyboard: typing filters,
//! the arrows move, Tab picks a new Task's Project, Enter puts the Share in
//! the Task's Composer and Esc closes the picker. Nothing is sent.

use concierge_core::Share;
use ensemblr_lang::Msg;
use ensemblr_ui::language::FollowsLanguage as _;
use ensemblr_ui::parts::SmallText as _;
use ensemblr_ui::state::Fill;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, AppContext as _, Context, Entity, EventEmitter, FontWeight,
    InteractiveElement as _, IntoElement, KeyDownEvent, MouseButton, ParentElement as _, Render,
    ScrollHandle, StatefulInteractiveElement as _, Styled as _, Subscription, Window,
    WindowBackgroundAppearance, div, px, size,
};
use gpui_component::input::{
    Enter, Escape, IndentInline, Input, InputEvent, InputState, MoveDown, MoveUp, OutdentInline,
};
use gpui_component::{ActiveTheme as _, Icon, IconName, Sizable as _, h_flex, v_flex};

use crate::model::automations::relative;
use crate::model::share::{PickerRow, excerpt, headline, left_out_note, project_name};
use crate::model::tasks::title;
use crate::state::app::AppState;
use crate::state::share::{Picked, SelectionRead, SharePickerState};
use crate::ui::attachments::{ChipAction, attachment_chip};
use crate::ui::overlay::{self, Fallback, Keyboard, Overlay};
use crate::ui::parts::{brand_mark, now_ms};
use crate::ui::window_frame;
use crate::words::{msg, tr, tr_with};

/// The picker's size.
pub(crate) const WIDTH: f32 = 560.;
pub(crate) const HEIGHT: f32 = 480.;

/// The widest the new Task row lets its Project name be before it cuts it short.
const PROJECT_MAX_WIDTH: f32 = 160.;

/// How far down the screen it sits, as a share of the display's height: where
/// the Quick panel sits.
const TOP_FRACTION: f32 = 0.18;

/// Where it sits when the display's height isn't known.
const TOP_FALLBACK: f32 = 160.;

/// How opaque its background is, as the Quick panel's.
const BACKGROUND_OPACITY: f32 = 0.88;

/// How many file chips the preview shows before "and N more".
const SHOWN_FILES: usize = 4;

/// How many links the preview shows before "and N more".
const SHOWN_LINKS: usize = 2;

/// The width of the column before each row's text.
const LEADING_WIDTH: f32 = 18.;

/// The layer-shell namespace, for compositor rules such as Hyprland's
/// `layerrule = blur, concierge-share-picker`.
pub(crate) const NAMESPACE: &str = "concierge-share-picker";

/// What the keys at the foot of the picker do.
const HINT: Msg = msg("sharing-picker-hint");

/// The Share picker's root view.
pub(crate) struct SharePicker {
    state: Entity<SharePickerState>,
    search: Entity<InputState>,
    /// Keeps the selected row in view.
    scroll: ScrollHandle,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<Picked> for SharePicker {}

impl SharePicker {
    /// Where and how the picker floats.
    pub(crate) fn overlay(cx: &App) -> Overlay {
        Overlay {
            namespace: NAMESPACE,
            top: overlay::below_top(cx, TOP_FRACTION, px(TOP_FALLBACK)),
            size: size(px(WIDTH), px(HEIGHT)),
            keyboard: Keyboard::Exclusive,
            background: WindowBackgroundAppearance::Transparent,
            fallback: Fallback::Window,
        }
    }

    /// A picker for `share`, which also reads the selected text once it has
    /// the keyboard when `for_selection`.
    pub(crate) fn new(
        app: Entity<AppState>,
        share: Share,
        for_selection: bool,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let state = cx.new(|cx| SharePickerState::new(app, share, for_selection, cx));
        let search = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder_following(window, cx, || tr("sharing-picker-find-a-task"))
        });
        let subscriptions = vec![
            cx.observe(&state, |_, _, cx| cx.notify()),
            cx.subscribe(&state, |_, _, picked: &Picked, cx| cx.emit(*picked)),
            cx.subscribe(&search, |this, search, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    let query = search.read(cx).value().to_string();
                    this.state
                        .update(cx, |state, cx| state.set_query(&query, cx));
                }
            }),
            // On Wayland the selection reaches only the client with the
            // keyboard, so it is read once the picker has it.
            cx.observe_window_activation(window, |this, window, cx| {
                if window.is_window_active() {
                    this.state.update(cx, SharePickerState::read_selection);
                }
            }),
        ];
        search.update(cx, |search, cx| search.focus(window, cx));
        if window.is_window_active() {
            state.update(cx, SharePickerState::read_selection);
        }
        Self {
            state,
            search,
            scroll: ScrollHandle::new(),
            _subscriptions: subscriptions,
        }
    }

    /// Adds what another app shared while the picker is open.
    pub(crate) fn add(&self, share: Share, cx: &mut Context<'_, Self>) {
        self.state.update(cx, |state, cx| state.add(share, cx));
    }

    /// Says why a Share came back to the picker.
    pub(crate) fn refuse(&self, problem: String, cx: &mut Context<'_, Self>) {
        self.state.update(cx, |state, cx| state.refuse(problem, cx));
    }

    /// The picker's view model.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) const fn state(&self) -> &Entity<SharePickerState> {
        &self.state
    }

    /// Puts `query` in the search field as if typed, for the snapshots. A
    /// value set from code doesn't report a change, so the state hears of it
    /// here.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) fn type_query(&self, query: &str, window: &mut Window, cx: &mut Context<'_, Self>) {
        self.search.update(cx, |search, cx| {
            search.set_value(query.to_owned(), window, cx);
        });
        self.state
            .update(cx, |state, cx| state.set_query(query, cx));
    }

    /// Reads the selection again, for a second press of its shortcut.
    pub(crate) fn read_selection_again(&self, window: &Window, cx: &mut Context<'_, Self>) {
        self.state
            .update(cx, SharePickerState::read_selection_again);
        if window.is_window_active() {
            self.state.update(cx, SharePickerState::read_selection);
        }
    }

    fn move_selection(&self, delta: isize, cx: &mut Context<'_, Self>) {
        self.state
            .update(cx, |state, cx| state.move_selection(delta, cx));
        let state = self.state.read(cx);
        self.scroll
            .scroll_to_item(state.selected(state.rows(cx).len()));
        cx.stop_propagation();
    }

    fn cycle_project(&self, step: isize, cx: &mut Context<'_, Self>) {
        self.state
            .update(cx, |state, cx| state.cycle_project(step, cx));
        cx.stop_propagation();
    }

    fn pick(&self, cx: &mut Context<'_, Self>) {
        self.state.update(cx, SharePickerState::pick_selected);
        cx.stop_propagation();
    }

    fn on_up(&mut self, _: &MoveUp, _: &mut Window, cx: &mut Context<'_, Self>) {
        self.move_selection(-1, cx);
    }

    fn on_down(&mut self, _: &MoveDown, _: &mut Window, cx: &mut Context<'_, Self>) {
        self.move_selection(1, cx);
    }

    fn on_tab(&mut self, _: &IndentInline, _: &mut Window, cx: &mut Context<'_, Self>) {
        self.cycle_project(1, cx);
    }

    fn on_shift_tab(&mut self, _: &OutdentInline, _: &mut Window, cx: &mut Context<'_, Self>) {
        self.cycle_project(-1, cx);
    }

    fn on_enter(&mut self, _: &Enter, _: &mut Window, cx: &mut Context<'_, Self>) {
        self.pick(cx);
    }

    #[expect(
        clippy::unused_self,
        reason = "a listener, which `cx.listener` hands the view"
    )]
    fn on_escape(&mut self, _: &Escape, window: &mut Window, cx: &mut Context<'_, Self>) {
        cx.stop_propagation();
        window.remove_window();
    }

    /// The keys a binding didn't already take.
    fn on_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<'_, Self>) {
        let shift = event.keystroke.modifiers.shift;
        match event.keystroke.key.as_str() {
            "up" => self.move_selection(-1, cx),
            "down" => self.move_selection(1, cx),
            "tab" => self.cycle_project(if shift { -1 } else { 1 }, cx),
            "enter" => self.pick(cx),
            "escape" => {
                cx.stop_propagation();
                window.remove_window();
            }
            _ => {}
        }
    }

    /// What is being shared: the files as chips, then the title, the links
    /// and the start of the text.
    fn preview(&self, cx: &Context<'_, Self>) -> AnyElement {
        let state = self.state.read(cx);
        let share = state.share();
        let reading = state.selection() == SelectionRead::Waiting;
        let files = share.files();
        let more_files = files.len().saturating_sub(SHOWN_FILES);
        let links = share.links();
        let more_links = links.len().saturating_sub(SHOWN_LINKS);
        let text = (!share.text().is_empty()).then(|| excerpt(share.text()));
        v_flex()
            .id("share-preview")
            .gap_1()
            .p_3()
            .rounded_lg()
            .border_1()
            .border_color(cx.theme().border)
            .bg(cx.theme().secondary.opacity(0.6))
            .text_body()
            .when(reading, |preview| {
                preview.child(
                    div()
                        .text_color(cx.theme().muted_foreground)
                        .child(tr("sharing-picker-reading")),
                )
            })
            .when(!files.is_empty(), |preview| {
                preview.child(
                    h_flex()
                        .flex_wrap()
                        .gap_2()
                        .children(files.iter().take(SHOWN_FILES).enumerate().map(
                            |(index, path)| {
                                attachment_chip(("share-file", index), path, ChipAction::Show, cx)
                            },
                        ))
                        .when(more_files > 0, |row| {
                            row.child(
                                div()
                                    .text_small()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(tr_with(
                                        "sharing-picker-more-files",
                                        &[("count", more_files.into())],
                                    )),
                            )
                        }),
                )
            })
            .children(share.title().map(|title| {
                div()
                    .font_weight(FontWeight::MEDIUM)
                    .truncate()
                    .child(title.to_owned())
            }))
            .children(links.iter().take(SHOWN_LINKS).map(|link| {
                div()
                    .text_small()
                    .text_color(cx.theme().muted_foreground)
                    .truncate()
                    .child(link.clone())
            }))
            .when(more_links > 0, |preview| {
                preview.child(
                    div()
                        .text_small()
                        .text_color(cx.theme().muted_foreground)
                        .child(tr_with(
                            "sharing-picker-more-links",
                            &[("count", more_links.into())],
                        )),
                )
            })
            .children(text.map(|text| {
                div()
                    .text_color(cx.theme().foreground.opacity(0.85))
                    .line_clamp(3)
                    .child(text)
            }))
            .children(left_out_note(share).map(|note| {
                div()
                    .text_small()
                    .text_color(cx.theme().warning)
                    .child(note)
            }))
            .into_any_element()
    }

    /// The rows, the selected one marked.
    fn rows(&self, cx: &Context<'_, Self>) -> AnyElement {
        let state = self.state.read(cx);
        let rows = state.rows(cx);
        let selected = state.selected(rows.len());
        let view = cx.entity().downgrade();
        let items: Vec<AnyElement> = rows
            .iter()
            .enumerate()
            .map(|(index, row)| {
                let content = match row {
                    PickerRow::NewTask => self.new_task_row(cx),
                    PickerRow::Task(task) => task_row(state.app(), *task, cx),
                };
                let view = view.clone();
                let row = *row;
                h_flex()
                    .id(("share-row", index))
                    .w_full()
                    .gap_2()
                    .px_2()
                    .py_2()
                    .rounded_md()
                    .cursor_pointer()
                    .when(index == selected, |item| item.bg(Fill::Selected.color(cx)))
                    .when(index != selected, |item| {
                        item.hover(|style| style.bg(Fill::Hover.color(cx)))
                    })
                    .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                        cx.stop_propagation();
                        window.prevent_default();
                        let _gone = view.update(cx, |this, cx| {
                            this.state.update(cx, |state, cx| state.pick(row, cx));
                        });
                    })
                    .child(content)
                    .into_any_element()
            })
            .collect();
        v_flex()
            .id("share-rows")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .children(items)
            .into_any_element()
    }

    /// "New Task", and the Project it goes in.
    fn new_task_row(&self, cx: &Context<'_, Self>) -> AnyElement {
        let state = self.state.read(cx);
        let project = state
            .project()
            .and_then(|id| state.app().read(cx).projects().get(id))
            .map_or_else(
                || tr("sharing-picker-no-project").to_owned(),
                |project| {
                    tr_with(
                        "sharing-picker-in-project",
                        &[("project", project.name.as_str().into())],
                    )
                },
            );
        h_flex()
            .flex_1()
            .min_w_0()
            .gap_2()
            .text_body()
            .child(leading(Some(IconName::Plus), cx))
            .child(
                div()
                    .flex_1()
                    .font_weight(FontWeight::MEDIUM)
                    .child(tr("sharing-picker-new-task")),
            )
            .child(
                h_flex()
                    .min_w_0()
                    .gap_1()
                    .text_small()
                    .text_color(cx.theme().muted_foreground)
                    .child(
                        div()
                            .min_w_0()
                            .max_w(px(PROJECT_MAX_WIDTH))
                            .truncate()
                            .child(project),
                    )
                    .child(
                        div()
                            .flex_none()
                            .child(ensemblr_ui::parts::keycap("Tab", cx)),
                    ),
            )
            .into_any_element()
    }
}

/// A Task's row: its Title, then its Project and when it was last active.
fn task_row(app: &Entity<AppState>, task: concierge_core::TaskId, cx: &App) -> AnyElement {
    let app = app.read(cx);
    let Some(info) = app.tasks().get(task) else {
        return div().into_any_element();
    };
    let when = relative(info.last_activity, now_ms(cx));
    // A Task in no Project shows only when it was last active.
    let meta = project_name(info, app.projects())
        .map_or_else(|| when.clone(), |project| format!("{project} · {when}"));
    h_flex()
        .flex_1()
        .min_w_0()
        .gap_2()
        .text_body()
        .child(leading(None, cx))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .child(title(info).to_owned()),
        )
        .child(
            div()
                .flex_none()
                .text_small()
                .text_color(cx.theme().muted_foreground)
                .child(meta),
        )
        .into_any_element()
}

/// The column before a row's text: `icon`, or the room for one, so every
/// row's text starts in the same place.
fn leading(icon: Option<IconName>, cx: &App) -> impl IntoElement {
    div()
        .flex_none()
        .w(px(LEADING_WIDTH))
        .children(icon.map(|icon| {
            Icon::new(icon)
                .small()
                .text_color(cx.theme().muted_foreground)
        }))
}

impl Render for SharePicker {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let state = self.state.read(cx);
        let problem = state.problem().map(str::to_owned);
        let shared = headline(state.share());
        v_flex()
            .id("share-picker")
            .size_full()
            .p_3()
            .gap_2()
            .rounded(window_frame::RADIUS)
            .border_1()
            .border_color(cx.theme().window_border)
            .bg(window_frame::see_through(
                cx.theme().background.opacity(BACKGROUND_OPACITY),
                cx,
            ))
            .text_color(cx.theme().foreground)
            .capture_action(cx.listener(Self::on_up))
            .capture_action(cx.listener(Self::on_down))
            .capture_action(cx.listener(Self::on_tab))
            .capture_action(cx.listener(Self::on_shift_tab))
            .capture_action(cx.listener(Self::on_enter))
            .capture_action(cx.listener(Self::on_escape))
            .capture_key_down(cx.listener(Self::on_key))
            .child(
                h_flex()
                    .gap_2()
                    .child(brand_mark(px(20.)))
                    .child(
                        div()
                            .flex_1()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(tr("sharing-picker-title")),
                    )
                    .child(
                        div()
                            .text_small()
                            .text_color(cx.theme().muted_foreground)
                            .child(shared),
                    ),
            )
            .child(self.preview(cx))
            .child(
                Input::new(&self.search)
                    .prefix(
                        Icon::new(IconName::Search)
                            .small()
                            .text_color(cx.theme().muted_foreground),
                    )
                    .small(),
            )
            .child(self.rows(cx))
            .children(problem.map(|problem| {
                div()
                    .text_small()
                    .text_color(cx.theme().danger)
                    .child(problem)
            }))
            .child(
                v_flex()
                    .gap_1()
                    .text_small()
                    .text_color(cx.theme().muted_foreground)
                    .child(HINT)
                    .child(tr("sharing-picker-nothing-sent")),
            )
    }
}
