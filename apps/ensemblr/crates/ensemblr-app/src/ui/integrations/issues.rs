//! The Issues view: the list and detail of every Tracker account's issues,
//! and the linked-issue label in the title band.

mod detail;
mod pickers;
mod strip;

use ensemblr_client::integrations::{IssueDetail, IssueScope};
use ensemblr_core::integrations::{IssueSource, TrackerIssue, TrackerKey};
use ensemblr_ui::focus::{ArrowKeys as _, Reach as _};
use ensemblr_ui::language::FollowsLanguage as _;
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::refresh::Refresh;
use ensemblr_ui::settings_parts::choices::{Choice, RadioFocus, Radios, segmented};
use ensemblr_ui::settings_parts::note;
use ensemblr_ui::state::Fill;
use ensemblr_ui::tooltip::Tipped as _;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, AppContext as _, Context, Entity, FocusHandle, FontWeight,
    InteractiveElement as _, IntoElement, ParentElement as _, Render, ScrollStrategy, SharedString,
    StatefulInteractiveElement as _, Styled as _, Subscription, UniformListScrollHandle, Window,
    div, px, uniform_list,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::input::{Escape, Input, InputEvent, InputState, TextareaState};
use gpui_component::text::TextViewState;
use gpui_component::{
    ActiveTheme as _, Disableable as _, Icon, IconName, Sizable as _, h_flex, v_flex,
};

use crate::command::integrations::{ISSUES_CONTEXT, IntegrationsCommand};
use crate::model::View;
use crate::model::issue_mark::{of_issue, state_label};
use crate::model::issues::{AssigneeFilter, IssuesModel, IssuesSaved, LinkedIssue};
use crate::state::app::AppState;
use crate::state::layout::Layout;
use crate::strings::integrations::linear as words;
use crate::ui::fixed_top::FixedTop;

use self::strip::FilterStrip;

/// The list's toolbar's height.
const TOOLBAR: f32 = 44.;
const LIST_WIDTH: f32 = 318.;
/// The widest the issue reads, as an answer does.
const READING: f32 = ensemblr_ui::timeline::READING_WIDTH;

/// Below this window width an open issue replaces the list, which a
/// "Back to issues" control brings back; the list and the issue side by
/// side would leave the issue a narrow third column.
const SIDE_BY_SIDE: f32 = 1100.;
/// Whether the issue list shows beside the detail pane at `width`.
fn list_shown(width: f32, open: bool) -> bool {
    !(open && width < SIDE_BY_SIDE)
}

const ROW_HEIGHT: f32 = ensemblr_ui::space::rows::TWO_LINE;

/// Linear's cached centre-region view.
pub(crate) struct IssuesView {
    /// The toolbar and the banners under it.
    top: FixedTop,
    /// The search box over the list.
    search_top: FixedTop,
    /// The way back from an issue that hides the list.
    back_top: FixedTop,
    /// The open issue's identity row with Open in Linear and Edit, and the
    /// room above it.
    head_top: FixedTop,
    app: Entity<AppState>,
    layout: Entity<Layout>,
    fields: Option<EditorFields>,
    /// The search box, made when the view first has a window.
    search: Option<SearchField>,
    /// Where the Find shortcut's context lives: the view takes it each time
    /// it is shown.
    focus: FocusHandle,
    /// The view drew since it was last shown, so it has taken the keyboard.
    shown: bool,
    /// The model's `find` this view last answered.
    found: u64,
    /// The shown description, parsed once per text so a selection holds.
    body: Option<(String, Entity<TextViewState>)>,
    /// The issue list's scroll, which a jump to an issue moves.
    list_scroll: UniformListScrollHandle,
    /// The model's `reveal` this view last scrolled to.
    revealed: u64,
    /// The toolbar's filters, which scroll sideways.
    strip: FilterStrip,
    /// The account filter's keyboard focus: one Tab stop for its segments.
    account_focus: RadioFocus,
    _app: Subscription,
}

struct SearchField {
    input: Entity<InputState>,
    /// Typing moves the app's search on.
    _typed: Subscription,
}

struct EditorFields {
    key: TrackerKey,
    title: Entity<InputState>,
    description: Entity<TextareaState>,
    /// Enter in the title saves it.
    _enter: Subscription,
    /// Typing in either field moves the draft on.
    _changes: [Subscription; 2],
}

impl std::fmt::Debug for IssuesView {
    /// Writes a redacted view summary to `f`, returning its formatting result.
    /// # Errors
    /// Returns an error when the formatter refuses the output.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("IssuesView").finish_non_exhaustive()
    }
}

impl IssuesView {
    /// How far down Linear's fixed top reaches in a window `width` wide,
    /// read with `cx`: its toolbar, the banners under it and then, while the
    /// list shows, the search box over it, else the way back and the open
    /// issue's actions. None until each of those has drawn. A toast floats
    /// below it.
    pub(crate) fn top_height(&self, width: f32, cx: &App) -> Option<f32> {
        let model = self.app.read(cx).issues();
        let open = model.detail.is_some();
        let under = if !list_shown(width, open) {
            self.back_top.height()? + self.head_top.height()?
        } else if model.offers_in_view(|capabilities| capabilities.search) {
            self.search_top.height()?
        } else {
            0.
        };
        Some(self.top.height()? + under)
    }

    /// Follows the app model; the command loads rows when the view opens.
    ///
    /// `revealed` starts at none, so a jump made before this view opened still
    /// scrolls to its issue.
    pub(crate) fn new(
        app: Entity<AppState>,
        layout: Entity<Layout>,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let subscription = cx.observe(&app, |this, app, cx| {
            if app.read(cx).view() != View::Issues {
                this.shown = false;
            }
            cx.notify();
        });
        let saved = layout.read(cx).saved().issues.clone();
        let found = app.read(cx).issues().find;
        app.update(cx, |app, cx| app.restore_issues_filters(saved, cx));
        Self {
            top: FixedTop::default(),
            search_top: FixedTop::default(),
            back_top: FixedTop::default(),
            head_top: FixedTop::default(),
            app,
            layout,
            fields: None,
            search: None,
            focus: cx.focus_handle(),
            shown: false,
            found,
            body: None,
            list_scroll: UniformListScrollHandle::new(),
            revealed: 0,
            strip: FilterStrip::new(cx),
            account_focus: RadioFocus::new(cx),
            _app: subscription,
        }
    }

    /// Scrolls the list to the open issue after each jump, until the list
    /// the jump asked for has answered: an issue that loads first sits
    /// pinned in the older list, and the new one moves it. A jump with no
    /// issue left to show, closed or failed, gives up.
    fn reveal(&mut self, model: &IssuesModel) {
        if model.reveal == self.revealed {
            return;
        }
        match model.open_index() {
            Some(index) => {
                self.list_scroll
                    .scroll_to_item(index, ScrollStrategy::Center);
                if model.listed_for_reveal() {
                    self.revealed = model.reveal;
                }
            }
            None if model.open.is_none() || model.failure.is_some() => {
                self.revealed = model.reveal;
            }
            None => {}
        }
    }

    /// The search box, made on first use with what the app already holds.
    fn search_input(
        &mut self,
        model: &IssuesModel,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Entity<InputState> {
        let held = model.search.clone();
        self.search
            .get_or_insert_with(|| {
                let input = cx.new(|cx| {
                    InputState::new(window, cx)
                        .placeholder_following(window, cx, || words::SEARCH)
                        .default_value(held)
                });
                let typed = cx.subscribe(&input, |this, input, event: &InputEvent, cx| {
                    if matches!(event, InputEvent::Change) {
                        let text = input.read(cx).value().to_string();
                        this.app
                            .update(cx, |app, cx| app.set_issues_search(&text, cx));
                    }
                });
                SearchField {
                    input,
                    _typed: typed,
                }
            })
            .input
            .clone()
    }

    /// The Find shortcut, asked since this view last drew: the search box
    /// takes the keyboard once the frame is done.
    fn take_find(
        &mut self,
        model: &IssuesModel,
        search: &Entity<InputState>,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        if model.find == self.found {
            return;
        }
        self.found = model.find;
        let search = search.clone();
        cx.defer_in(window, move |_, window, cx| {
            search.update(cx, |input, cx| input.focus(window, cx));
        });
    }

    /// Empties the search box, and with it the search.
    fn clear_search(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        if let Some(field) = &self.search {
            field
                .input
                .update(cx, |input, cx| input.set_value("", window, cx));
        }
        self.app.update(cx, |app, cx| app.set_issues_search("", cx));
    }

    /// Escape in the box clears what it holds; empty, it goes on to close
    /// whatever else Escape closes.
    fn on_escape(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        if self.app.read(cx).issues().search.is_empty() {
            cx.propagate();
        } else {
            self.clear_search(window, cx);
        }
    }

    /// The search box over the list it narrows. Escape clears what it holds.
    fn search_row(search: &Entity<InputState>, cx: &mut Context<'_, Self>) -> AnyElement {
        div()
            .flex_none()
            .px_3()
            .py_2()
            .debug_selector(|| "issues-search".to_owned())
            .capture_action(cx.listener(|this, _: &Escape, window, cx| {
                this.on_escape(window, cx);
            }))
            .child(
                Input::new(search)
                    .dense()
                    .cleanable(true)
                    .prefix(Icon::new(IconName::Search).small()),
            )
            .into_any_element()
    }

    /// The filters and the two actions; `compact` drops Reset's words so
    /// the actions stay in reach in a narrow window.
    ///
    /// The filters sit in a strip that scrolls sideways, so a language whose
    /// filter words run long never pushes the actions off the window.
    fn toolbar(&self, model: &IssuesModel, compact: bool, window: &Window, cx: &App) -> AnyElement {
        let app = self.app.clone();
        let reload = self.app.clone();
        let reset_layout = self.layout.clone();
        h_flex()
            .h(px(TOOLBAR))
            .flex_none()
            .px_3()
            .gap_2()
            .border_b_1()
            .border_color(cx.theme().border)
            .child(
                div()
                    .flex_none()
                    .text_body()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(words::ISSUES),
            )
            .child(
                self.strip.render([
                    model
                        .offers_account_filter()
                        .then(|| self.account_filter(model, window, cx)),
                    model
                        .offers_in_view(|capabilities| capabilities.container_filter)
                        .then(|| self.team_filter(model).into_any_element()),
                    Some(self.scope_filter(model).into_any_element()),
                    Some(self.state_filter(model).into_any_element()),
                    model
                        .offers_in_view(|capabilities| capabilities.assignee_filter)
                        .then(|| self.assignee_filter(model).into_any_element()),
                ]),
            )
            .child(
                Button::new("linear-reset")
                    .ghost()
                    .dense()
                    .when(compact, |button| {
                        button.icon(IconName::Undo2).tip(words::RESET_FILTERS)
                    })
                    .when(!compact, |button| button.label(words::RESET_FILTERS))
                    .disabled(!model.filtered())
                    .on_click(move |_, _, cx| {
                        app.update(cx, |app, cx| {
                            app.reset_issues_filters(cx);
                        });
                        keep_filters(&app, &reset_layout, cx);
                    }),
            )
            .child(
                Refresh::new("linear-refresh", model.refreshing)
                    .map(|button| button.ghost().dense().tip(words::REFRESH))
                    .on_click(move |_, _, cx| {
                        reload.update(cx, AppState::reload_issues);
                    }),
            )
            .into_any_element()
    }

    /// Runs `set` on the app, then keeps the filters in the layout.
    fn setter<T: 'static>(
        &self,
        set: fn(&mut AppState, T, &mut Context<'_, AppState>),
    ) -> impl Fn(T, &mut App) + 'static {
        let (app, layout) = (self.app.clone(), self.layout.clone());
        move |value, cx| {
            app.update(cx, |app, cx| set(app, value, cx));
            keep_filters(&app, &layout, cx);
        }
    }

    /// The account filter: every account's issues, or one account's, as
    /// segments of one track. Picking the one chosen writes nothing.
    ///
    /// `window` and `cx` are the ones the toolbar draws in.
    fn account_filter(&self, model: &IssuesModel, window: &Window, cx: &App) -> AnyElement {
        let (accounts, choices): (Vec<_>, Vec<_>) = model
            .account_options()
            .into_iter()
            .map(|(account, label)| {
                let choice = Choice {
                    label: label.into(),
                    detail: SharedString::default(),
                    enabled: true,
                };
                (account, choice)
            })
            .unzip();
        let chosen = model.account_position();
        let pick = self.setter(AppState::set_issues_account);
        segmented(
            Radios {
                id: "issues-account-filter",
                focus: &self.account_focus,
                chosen: Some(chosen),
                locked: false,
            },
            choices,
            move |index, _, cx| {
                if index != chosen
                    && let Some(account) = accounts.get(index)
                {
                    pick(*account, cx);
                }
            },
            window,
            cx,
        )
    }

    /// Builds the container picker from `model` and returns its element.
    fn team_filter(&self, model: &IssuesModel) -> impl IntoElement {
        pickers::picker(
            "linear-team-filter",
            model.team_label(),
            model.team_options(),
            Some(model.filter.team.clone()),
            self.setter(AppState::set_issues_team),
        )
    }

    /// Builds the scope picker from `model` and returns its element.
    fn scope_filter(&self, model: &IssuesModel) -> impl IntoElement {
        let scopes = [
            IssueScope::Window,
            IssueScope::Started,
            IssueScope::Unstarted,
        ];
        pickers::picker(
            "linear-scope-filter",
            model.scope_label(),
            scopes
                .into_iter()
                .map(|scope| (scope, words::scope(scope).to_owned()))
                .collect(),
            Some(model.filter.scope),
            self.setter(AppState::set_issues_scope),
        )
    }

    /// Builds the state picker from `model` and returns its element.
    fn state_filter(&self, model: &IssuesModel) -> impl IntoElement {
        pickers::picker(
            "linear-state-filter",
            model.state_label().to_owned(),
            model.state_options(),
            Some(model.state.clone()),
            self.setter(AppState::set_issues_state),
        )
    }

    /// Builds the assignee picker from `model` and returns its element.
    fn assignee_filter(&self, model: &IssuesModel) -> impl IntoElement {
        pickers::picker(
            "linear-assignee",
            model.assignee.label(),
            AssigneeFilter::ALL
                .into_iter()
                .map(|filter| (filter, filter.label().to_owned()))
                .collect(),
            Some(model.assignee),
            self.setter(AppState::set_issues_assignee),
        )
    }

    /// What the list says when the search leaves nothing: Linear still
    /// answering, or that nothing matches, with the way to clear it.
    fn no_match(model: &IssuesModel, cx: &mut Context<'_, Self>) -> AnyElement {
        if model.searching {
            return quiet(words::SEARCHING.get(), cx);
        }
        v_flex()
            .size_full()
            .items_center()
            .justify_center()
            .gap_3()
            .p_6()
            .text_body()
            .text_color(cx.theme().muted_foreground)
            .child(
                div()
                    .text_center()
                    .child(words::no_match(model.search_text())),
            )
            .child(
                Button::new("linear-clear-search")
                    .outline()
                    .dense()
                    .label(words::CLEAR_SEARCH)
                    .on_click(cx.listener(|this, _, window, cx| this.clear_search(window, cx))),
            )
            .into_any_element()
    }

    /// The search box over the list, with the rule between it and the detail.
    fn list_column(
        &self,
        model: &IssuesModel,
        search: &Entity<InputState>,
        cx: &mut Context<'_, Self>,
    ) -> AnyElement {
        div()
            .w(px(LIST_WIDTH))
            .h_full()
            .flex_none()
            .border_r_1()
            .border_color(cx.theme().border)
            .child(
                v_flex()
                    .size_full()
                    .when(
                        model.offers_in_view(|capabilities| capabilities.search),
                        |column| {
                            let row = Self::search_row(search, cx);
                            column.child(self.search_top.measure(row, cx))
                        },
                    )
                    .child(div().flex_1().min_h_0().child(self.list(model, cx))),
            )
            .into_any_element()
    }

    /// Renders `model`’s visible issues using `cx` and returns the list element.
    fn list(&self, model: &IssuesModel, cx: &mut Context<'_, Self>) -> AnyElement {
        let issues: Vec<_> = model.shown().into_iter().cloned().collect();
        let app = self.app.clone();
        let open = model.open.clone();
        if model.loading && issues.is_empty() {
            return quiet(words::LOADING.get(), cx);
        }
        if issues.is_empty() {
            return if model.search_text().is_empty() {
                quiet(words::EMPTY.get(), cx)
            } else {
                Self::no_match(model, cx)
            };
        }
        uniform_list("linear-issues", issues.len(), move |range, _, cx| {
            range
                .filter_map(|index| {
                    let issue = issues.get(index)?;
                    let selected = open.as_ref().is_some_and(|open| open.is(issue));
                    Some(issue_row(issue, selected, &app, cx))
                })
                .collect::<Vec<_>>()
        })
        .track_scroll(&self.list_scroll)
        .size_full()
        .py_2()
        .arrow_keys()
        .into_any_element()
    }

    /// Renders the list notice for `model` using `cx`, with the actions that
    /// apply to its failure causes.
    fn notice(&self, model: &IssuesModel, cx: &App) -> Option<impl IntoElement> {
        let reconnect = model.narrowed.iter().any(|failure| {
            failure.problem == ensemblr_client::integrations::TrackerProblem::ReconnectRequired
        });
        let retryable = model.narrowed.iter().any(|failure| {
            failure.problem != ensemblr_client::integrations::TrackerProblem::ReconnectRequired
        });
        let retry = self.app.clone();
        model
            .narrowed_message()
            .or_else(|| model.notice.clone())
            .map(|notice| {
                h_flex()
                    .px_3()
                    .py_1()
                    .gap_3()
                    .border_b_1()
                    .border_color(cx.theme().border)
                    .bg(cx.theme().secondary.opacity(0.45))
                    .text_body()
                    .child(div().flex_1().min_w_0().py_1().child(notice))
                    .when(reconnect, |strip| {
                        strip.child(
                            Button::new("linear-open-integrations")
                                .outline()
                                .dense()
                                .label(words::OPEN_INTEGRATIONS)
                                .on_click(|_, window, cx| {
                                    window.dispatch_action(
                                        Box::new(crate::command::settings::OpenSettingsPane {
                                            pane: ensemblr_core::setup::SettingsPane::Integrations,
                                        }),
                                        cx,
                                    );
                                }),
                        )
                    })
                    .when(retryable, |strip| {
                        strip.child(
                            Button::new("linear-retry")
                                .outline()
                                .dense()
                                .label(words::RETRY)
                                .on_click(move |_, _, cx| {
                                    retry.update(cx, AppState::refresh_issues);
                                }),
                        )
                    })
            })
    }
}

impl Render for IssuesView {
    /// Draws Linear in `window` with `cx` and returns its element tree.
    ///
    /// Shown, the view takes the keyboard, so Cmd/Ctrl+F finds at once. Only a
    /// narrow window hides the list to read an issue, and offers the way back.
    /// A failure is said here except while editing, when the editor's foot says
    /// it. What didn't load says so first, with the way to load it again. While
    /// editing, Esc in a field closes editing, as Cancel.
    fn render(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let model = self.app.read(cx).issues().clone();
        self.reveal(&model);
        self.strip.follow_focus(window, cx);
        let search = self.search_input(&model, window, cx);
        if !self.shown && self.app.read(cx).view() == View::Issues {
            self.shown = true;
            if !self.focus.contains_focused(window, cx) {
                let focus = self.focus.clone();
                cx.defer_in(window, move |_, window, cx| focus.focus(window, cx));
            }
        }
        self.take_find(&model, &search, window, cx);
        let width = window.viewport_size().width.as_f32();
        let shows_list = list_shown(width, model.detail.is_some());
        let back = (model.detail.is_some() && width < SIDE_BY_SIDE).then(|| {
            let app = self.app.clone();
            let row = h_flex().px_3().pt_2().child(
                Button::new("linear-back")
                    .ghost()
                    .dense()
                    .icon(IconName::ChevronLeft)
                    .label(words::BACK)
                    .on_click(move |_, _, cx| app.update(cx, AppState::close_linear_issue)),
            );
            self.back_top.measure(row, cx)
        });
        let failure = model
            .failure
            .clone()
            .filter(|_| !model.editing)
            .map(|failure| {
                div()
                    .px_3()
                    .py_2()
                    .border_b_1()
                    .border_color(cx.theme().danger.opacity(0.3))
                    .bg(cx.theme().danger.opacity(0.08))
                    .text_body()
                    .child(failure)
            });
        let top = v_flex()
            .child(self.toolbar(&model, width < SIDE_BY_SIDE, window, cx))
            .children(failure)
            .children(self.notice(&model, cx));
        v_flex()
            .size_full()
            .key_context(ISSUES_CONTEXT)
            .track_focus(&self.focus)
            .child(self.top.measure(top, cx))
            .child(
                h_flex()
                    .flex_1()
                    .min_h_0()
                    .when(shows_list, |row| {
                        row.child(self.list_column(&model, &search, cx))
                    })
                    .child(
                        v_flex().flex_1().min_w_0().h_full().children(back).child(
                            div()
                                .flex_1()
                                .min_h_0()
                                .child(self.detail(&model, window, cx)),
                        ),
                    )
                    .when(model.editing, |row| {
                        let closing = self.app.clone();
                        row.capture_action(move |_: &Escape, _, cx| {
                            closing.update(cx, |app, cx| app.edit_linear(false, cx));
                        })
                    }),
            )
    }
}

/// Renders `issue` using `selected`, `app` and `cx`; returns its interactive list row.
fn issue_row(issue: &TrackerIssue, selected: bool, app: &Entity<AppState>, cx: &App) -> AnyElement {
    let identifier = issue.identifier.clone();
    let reference = crate::model::issues::OpenIssue::reference(issue);
    let account = issue.account;
    let app = app.clone();
    let muted = ensemblr_ui::ink::meta(cx);
    let place = [
        Some(
            issue
                .project_name
                .clone()
                .unwrap_or_else(|| words::NO_PROJECT.to_string()),
        ),
        issue.owner.as_ref().map(|owner| owner.name.clone()),
    ]
    .into_iter()
    .flatten()
    .collect::<Vec<_>>()
    .join(" · ");
    let mark = div()
        .id(SharedString::from(format!("linear-state-{identifier}")))
        .flex_none()
        .w(px(MARK_SLOT))
        .tip(state_label(issue).to_owned())
        .child(ensemblr_ui::status_mark::issue_mark(of_issue(issue), cx));
    let tile = v_flex()
        .id(SharedString::from(format!("linear-issue-{identifier}")))
        .size_full()
        .px_3()
        .justify_center()
        .rounded_md()
        .cursor_pointer()
        .when(selected, |row| row.bg(Fill::Selected.color(cx)))
        .when(!selected, |row| {
            row.hover(|row| row.bg(Fill::Hover.color(cx)))
        })
        .child(
            h_flex()
                .items_center()
                .child(mark)
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_body()
                        .font_weight(if selected {
                            FontWeight::SEMIBOLD
                        } else {
                            FontWeight::MEDIUM
                        })
                        .text_color(cx.theme().foreground)
                        .child(issue.title.clone()),
                )
                .child(account_mark(issue, muted)),
        )
        .child(
            h_flex()
                .pl(px(MARK_SLOT))
                .gap_2()
                .text_small()
                .text_color(muted)
                .child(
                    div()
                        .flex_none()
                        .min_w(px(ID_SLOT))
                        .child(identifier.clone()),
                )
                .child(div().flex_1().min_w_0().truncate().child(place)),
        )
        .on_click(move |_, _, cx| {
            let reference = reference.clone();
            app.update(cx, |app, cx| {
                app.open_linear_issue(account, reference, cx);
            });
        })
        .reachable();
    div()
        .h(px(ROW_HEIGHT))
        .w_full()
        .px_2()
        .child(tile)
        .into_any_element()
}

/// The mark of the account `issue` belongs to, at the row's end: the
/// tracker's icon, which Linear's accounts draw as Linear's.
fn account_mark(issue: &TrackerIssue, ink: gpui::Hsla) -> AnyElement {
    let icon = match issue.key.source() {
        IssueSource::Linear => Icon::default().path("icons/linear.svg"),
        IssueSource::Kaneo => Icon::default().path("icons/kaneo.svg"),
        IssueSource::Github => {
            crate::ui::forge_mark::forge_icon(Some(ensemblr_core::forge::Forge::Github))
        }
        IssueSource::Gitlab => {
            crate::ui::forge_mark::forge_icon(Some(ensemblr_core::forge::Forge::Gitlab))
        }
    };
    div()
        .id(SharedString::from(format!(
            "issue-account-mark-{}",
            issue.identifier
        )))
        .flex_none()
        .pl_2()
        .text_color(ink)
        .child(icon.small())
        .into_any_element()
}

/// The leading slot a row's state mark sits in: the mark and the gap to the
/// title.
const MARK_SLOT: f32 = ensemblr_ui::status_mark::SIZE + ensemblr_ui::space::INLINE;

/// The least room an issue's number takes, so Project starts on one edge
/// down the list ("TSC-1234" at the small size).
const ID_SLOT: f32 = 64.;

/// Renders `text` as a compact tag using `cx` and returns its element.
fn tag(text: impl Into<SharedString>, cx: &App) -> AnyElement {
    div()
        .px_2()
        .py_1()
        .rounded_sm()
        .bg(cx.theme().secondary)
        .font_family(cx.theme().mono_font_family.clone())
        .text_small()
        .child(text.into())
        .into_any_element()
}

/// Saves `app`’s issue filters in `layout` through `cx`.
fn keep_filters(app: &Entity<AppState>, layout: &Entity<Layout>, cx: &mut App) {
    let state = app.read(cx);
    let shown = state.issues();
    let saved = IssuesSaved {
        filter: shown.filter.clone(),
        assignee: shown.assignee,
        state: shown.state.clone(),
    };
    layout.update(cx, |layout, cx| {
        layout.update(|layout| layout.issues = saved, cx);
    });
}

/// A field's `label` over its `control`.
fn labelled(label: &'static str, control: impl IntoElement, cx: &App) -> AnyElement {
    v_flex()
        .gap_1()
        .items_start()
        .child(note(label, cx))
        .child(div().ml(px(-ensemblr_ui::space::INLINE)).child(control))
        .into_any_element()
}

/// Renders `title` as a section heading and returns its element.
fn section_title(title: &'static str) -> AnyElement {
    div()
        .text_body()
        .font_weight(FontWeight::SEMIBOLD)
        .child(title)
        .into_any_element()
}

/// Renders centered `text` using `cx` and returns its element.
fn quiet(text: &'static str, cx: &App) -> AnyElement {
    v_flex()
        .size_full()
        .items_center()
        .justify_center()
        .p_6()
        .text_body()
        .text_color(cx.theme().muted_foreground)
        .child(text)
        .into_any_element()
}

/// The selected Workspace's linked issue in the title band.
pub(crate) fn linked_issue(app: &Entity<AppState>, cx: &App) -> Option<AnyElement> {
    let linked = app.read(cx).linked_issue(cx)?;
    let in_app = matches!(&linked, LinkedIssue::Linear { .. });
    let destination = if in_app {
        words::OPEN_IN_ISSUES_VIEW
    } else {
        words::OPEN_IN_BROWSER
    };
    let tooltip = format!(
        "{} · {} · {}",
        destination.get(),
        linked.label(),
        linked.title()
    );
    let button = Button::new("linked-issue")
        .ghost()
        .dense()
        .when_else(
            in_app,
            |button| button.icon(Icon::default().path("icons/linear.svg")),
            |button| button.icon(IconName::ExternalLink),
        )
        .label(linked.label().to_owned())
        .tip(tooltip);
    Some(match linked {
        LinkedIssue::Linear { .. } => button
            .on_click(|_, window, cx| {
                window.dispatch_action(
                    crate::command::integrations::action(IntegrationsCommand::OpenLinkedIssue),
                    cx,
                );
            })
            .into_any_element(),
        LinkedIssue::Web { url, .. } => button
            .on_click(move |_, _, cx| cx.open_url(&url))
            .into_any_element(),
    })
}

/// Shows Linear, starts sign-in, or opens the selected Workspace's issue.
pub(crate) fn run(
    id: IntegrationsCommand,
    app: &Entity<AppState>,
    window: &mut Window,
    cx: &mut App,
) {
    match id {
        IntegrationsCommand::ShowLinear => app.update(cx, |app, cx| {
            app.show(View::Issues, cx);
            app.refresh_issues(cx);
        }),
        IntegrationsCommand::FindIssues => app.update(cx, AppState::find_issues),
        IntegrationsCommand::ConnectLinear => app.update(cx, |app, cx| {
            app.connect_linear(Some(window.window_handle()), cx);
        }),
        IntegrationsCommand::OpenLinkedIssue => {
            let linked = app.read(cx).linked_issue(cx);
            match linked {
                Some(LinkedIssue::Linear {
                    account,
                    identifier,
                    ..
                }) => app.update(cx, |app, cx| {
                    app.show(View::Issues, cx);
                    app.reveal_issue(account, identifier, cx);
                }),
                Some(LinkedIssue::Web { url, .. }) => cx.open_url(&url),
                None => {}
            }
        }
        _ => {}
    }
}

/// An issue's description, or the line saying it has none.
/// The issue's description, when it has one with anything in it.
fn description_of(detail: &IssueDetail) -> Option<&str> {
    detail
        .description
        .as_deref()
        .filter(|text| !text.trim().is_empty())
}

#[cfg(test)]
mod filter_tests;
#[cfg(test)]
mod tests;
