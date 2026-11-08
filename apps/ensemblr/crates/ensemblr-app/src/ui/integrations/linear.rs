//! Linear's list/detail surface, account rows and linked-issue label.

mod detail;
mod pickers;
pub(crate) mod settings;

use ensemblr_client::integrations::{LinearIssueDetail, LinearScope};
use ensemblr_core::integrations::TrackerIssue;
use ensemblr_ui::focus::{ArrowKeys as _, Reach as _};
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::settings_parts::note;
use ensemblr_ui::state::Fill;
use ensemblr_ui::tooltip::Tipped as _;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, Context, Entity, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, ScrollStrategy, SharedString, StatefulInteractiveElement as _,
    Styled as _, Subscription, UniformListScrollHandle, Window, div, px, uniform_list,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::input::{Escape, InputState, TextareaState};
use gpui_component::text::TextViewState;
use gpui_component::{ActiveTheme as _, Disableable as _, IconName, h_flex, v_flex};

use crate::command::integrations::IntegrationsCommand;
use crate::model::View;
use crate::model::issue_mark::{of_issue, state_label};
use crate::model::linear::{AssigneeFilter, LinearModel, LinearSaved, LinkedIssue};
use crate::state::app::AppState;
use crate::state::layout::Layout;
use crate::strings::integrations::linear as words;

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
pub(crate) struct LinearView {
    app: Entity<AppState>,
    layout: Entity<Layout>,
    fields: Option<EditorFields>,
    /// The shown description, parsed once per text so a selection holds.
    body: Option<(String, Entity<TextViewState>)>,
    /// The issue list's scroll, which a jump to an issue moves.
    list_scroll: UniformListScrollHandle,
    /// The model's `reveal` this view last scrolled to.
    revealed: u64,
    _app: Subscription,
}

struct EditorFields {
    identifier: String,
    title: Entity<InputState>,
    description: Entity<TextareaState>,
    /// Enter in the title saves it.
    _enter: Subscription,
    /// Typing in either field moves the draft on.
    _changes: [Subscription; 2],
}

impl std::fmt::Debug for LinearView {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LinearView").finish_non_exhaustive()
    }
}

impl LinearView {
    /// Follows the app model; the command loads rows when the view opens.
    pub(crate) fn new(
        app: Entity<AppState>,
        layout: Entity<Layout>,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let subscription = cx.observe(&app, |_, _, cx| cx.notify());
        let saved = layout.read(cx).saved().linear.clone();
        app.update(cx, |app, cx| app.restore_linear_filters(saved, cx));
        Self {
            app,
            layout,
            fields: None,
            body: None,
            list_scroll: UniformListScrollHandle::new(),
            // A jump made before this view opened still scrolls to its issue.
            revealed: 0,
            _app: subscription,
        }
    }

    /// Scrolls the list to the open issue after each jump, until the list
    /// the jump asked for has answered: an issue that loads first sits
    /// pinned in the older list, and the new one moves it. A jump with no
    /// issue left to show, closed or failed, gives up.
    fn reveal(&mut self, model: &LinearModel) {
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

    fn toolbar(&self, model: &LinearModel, cx: &App) -> AnyElement {
        let app = self.app.clone();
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
                    .text_body()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(words::ISSUES),
            )
            .child(self.account_filter(model))
            .child(self.team_filter(model))
            .child(self.scope_filter(model))
            .child(self.state_filter(model))
            .child(self.assignee_filter(model))
            .child(div().flex_1())
            .child(
                Button::new("linear-reset")
                    .ghost()
                    .dense()
                    .label(words::RESET_FILTERS)
                    .disabled(!model.filtered())
                    .on_click(move |_, _, cx| {
                        app.update(cx, |app, cx| {
                            app.reset_linear_filters(cx);
                        });
                        keep_filters(&app, &reset_layout, cx);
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

    fn account_filter(&self, model: &LinearModel) -> impl IntoElement {
        pickers::picker(
            "linear-account-filter",
            model.account_label().to_owned(),
            model.account_options(),
            Some(model.filter.account),
            self.setter(AppState::set_linear_account),
        )
    }

    fn team_filter(&self, model: &LinearModel) -> impl IntoElement {
        pickers::picker(
            "linear-team-filter",
            model.team_label().to_owned(),
            model.team_options(),
            Some(model.filter.team.clone()),
            self.setter(AppState::set_linear_team),
        )
    }

    fn scope_filter(&self, model: &LinearModel) -> impl IntoElement {
        let scopes = [
            LinearScope::Window,
            LinearScope::Started,
            LinearScope::Unstarted,
        ];
        pickers::picker(
            "linear-scope-filter",
            model.scope_label(),
            scopes
                .into_iter()
                .map(|scope| (scope, words::scope(scope).to_owned()))
                .collect(),
            Some(model.filter.scope),
            self.setter(AppState::set_linear_scope),
        )
    }

    fn state_filter(&self, model: &LinearModel) -> impl IntoElement {
        pickers::picker(
            "linear-state-filter",
            model.state_label().to_owned(),
            model.state_options(),
            Some(model.state.clone()),
            self.setter(AppState::set_linear_state),
        )
    }

    fn assignee_filter(&self, model: &LinearModel) -> impl IntoElement {
        pickers::picker(
            "linear-assignee",
            model.assignee.label(),
            AssigneeFilter::ALL
                .into_iter()
                .map(|filter| (filter, filter.label().to_owned()))
                .collect(),
            Some(model.assignee),
            self.setter(AppState::set_linear_assignee),
        )
    }

    fn list(&self, model: &LinearModel, cx: &App) -> AnyElement {
        let issues: Vec<_> = model.shown().into_iter().cloned().collect();
        let app = self.app.clone();
        let open = model.open.clone();
        if model.loading && issues.is_empty() {
            return quiet(words::LOADING, cx);
        }
        if issues.is_empty() {
            return quiet(words::EMPTY, cx);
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
}

impl Render for LinearView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let model = self.app.read(cx).linear().clone();
        self.reveal(&model);
        let width = window.viewport_size().width.as_f32();
        let shows_list = list_shown(width, model.detail.is_some());
        // Only a narrow window hides the list to read; it offers the way back.
        let back = (model.detail.is_some() && width < SIDE_BY_SIDE).then(|| {
            let app = self.app.clone();
            h_flex().px_3().pt_2().child(
                Button::new("linear-back")
                    .ghost()
                    .dense()
                    .icon(IconName::ChevronLeft)
                    .label(words::BACK)
                    .on_click(move |_, _, cx| app.update(cx, AppState::close_linear_issue)),
            )
        });
        // While editing, the editor's foot says it instead.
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
        // What didn't load says so first, with the way to load it again.
        let narrowed = !model.narrowed.is_empty();
        let retry = self.app.clone();
        let notice = model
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
                    .when(narrowed, |strip| {
                        strip.child(
                            Button::new("linear-retry")
                                .outline()
                                .dense()
                                .label(words::RETRY)
                                .on_click(move |_, _, cx| {
                                    retry.update(cx, AppState::refresh_linear);
                                }),
                        )
                    })
            });
        v_flex()
            .size_full()
            .child(self.toolbar(&model, cx))
            .children(failure)
            .children(notice)
            .child(
                h_flex()
                    .flex_1()
                    .min_h_0()
                    .when(shows_list, |row| {
                        row.child(
                            div()
                                .w(px(LIST_WIDTH))
                                .h_full()
                                .flex_none()
                                .border_r_1()
                                .border_color(cx.theme().border)
                                .child(self.list(&model, cx)),
                        )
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
                        // Esc in a field closes editing, as Cancel.
                        row.capture_action(move |_: &Escape, _, cx| {
                            closing.update(cx, |app, cx| app.edit_linear(false, cx));
                        })
                    }),
            )
    }
}

fn issue_row(issue: &TrackerIssue, selected: bool, app: &Entity<AppState>, cx: &App) -> AnyElement {
    let identifier = issue.identifier.clone();
    let account = issue.account;
    let app = app.clone();
    let muted = ensemblr_ui::ink::meta(cx);
    // Three columns that hold down the list: the state's mark, then the
    // title over the number, then Project and organisation as quiet text.
    let place = [
        Some(
            issue
                .project_name
                .clone()
                .unwrap_or_else(|| words::NO_PROJECT.to_owned()),
        ),
        issue.organization_name.clone(),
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
    // An inset tile with no rule under it, as the sidebar's rows: the room
    // around the words, not a line, keeps one issue from the next.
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
            h_flex().items_center().child(mark).child(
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
            ),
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
            let identifier = identifier.clone();
            app.update(cx, |app, cx| {
                app.open_linear_issue(account, identifier, cx);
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

/// The leading slot a row's state mark sits in: the mark and the gap to the
/// title.
const MARK_SLOT: f32 = ensemblr_ui::status_mark::SIZE + ensemblr_ui::space::INLINE;

/// The least room an issue's number takes, so Project starts on one edge
/// down the list ("TSC-1234" at the small size).
const ID_SLOT: f32 = 64.;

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

fn keep_filters(app: &Entity<AppState>, layout: &Entity<Layout>, cx: &mut App) {
    let state = app.read(cx);
    let shown = state.linear();
    let saved = LinearSaved {
        filter: shown.filter.clone(),
        assignee: shown.assignee,
        state: shown.state.clone(),
    };
    layout.update(cx, |layout, cx| {
        layout.update(|layout| layout.linear = saved, cx);
    });
}

/// A field's `label` over its `control`.
fn labelled(label: &'static str, control: impl IntoElement, cx: &App) -> AnyElement {
    v_flex()
        .gap_1()
        .items_start()
        .child(note(label, cx))
        // The ghost picker's words, not its padding, sit under the label.
        .child(div().ml(px(-ensemblr_ui::space::INLINE)).child(control))
        .into_any_element()
}

fn section_title(title: &'static str) -> AnyElement {
    div()
        .text_body()
        .font_weight(FontWeight::SEMIBOLD)
        .child(title)
        .into_any_element()
}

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
    let tooltip = format!("{} · {}", linked.label(), linked.title());
    let button = Button::new("linked-issue")
        .ghost()
        .dense()
        .icon(IconName::ExternalLink)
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
            app.show(View::Linear, cx);
            app.refresh_linear(cx);
        }),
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
                    app.show(View::Linear, cx);
                    app.reveal_linear_issue(account, identifier, cx);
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
fn description_of(detail: &LinearIssueDetail) -> Option<&str> {
    detail
        .description
        .as_deref()
        .filter(|text| !text.trim().is_empty())
}

#[cfg(test)]
mod tests {
    use super::{description_of, list_shown};

    #[gpui::test]
    fn a_jump_scrolls_the_list_to_the_open_issue(cx: &mut gpui::TestAppContext) {
        use ensemblr_core::integrations::{
            IssueState, LinearIssueId, LinearOrganizationId, TrackerIssue, TrackerKey,
        };
        use gpui::AppContext as _;

        use super::LinearView;
        use crate::model::linear::{LinearModel, OpenIssue};
        use crate::state::app::AppState;
        use crate::state::layout::Layout;

        cx.update(|cx| {
            ensemblr_ui::theme::init_with(ensemblr_ui::theme::Look::Ensemblr, cx);
        });
        let row = |n: usize| TrackerIssue {
            key: TrackerKey::Linear {
                organization: LinearOrganizationId::new("o"),
                issue: LinearIssueId::new(format!("i-{n}")),
            },
            identifier: format!("ENG-{n}"),
            title: format!("Issue {n}"),
            url: String::new(),
            team: None,
            project_name: None,
            priority: 0,
            state: IssueState::Started,
            state_name: "In Progress".to_owned(),
            assignee: None,
            organization_name: None,
            account: None,
            takers: Vec::new(),
            updated_at: format!("2026-01-01T00:00:{:02}Z", 59 - n),
        };
        // The jump's issue answers first, on a cold start: pinned alone in
        // the list, whose own request (1) hasn't answered yet.
        let jumped = |issues: Vec<TrackerIssue>, listed: u64| LinearModel {
            issues,
            open: Some(OpenIssue {
                account: None,
                identifier: "ENG-50".to_owned(),
            }),
            detail: Some(ensemblr_client::integrations::LinearIssueDetail {
                issue: row(50),
                state_id: "started".to_owned(),
                state_name: "In Progress".to_owned(),
                description: None,
                comments: Vec::new(),
                cycle: None,
                branch_name: None,
            }),
            reveal: 1,
            reveal_list: 1,
            listed,
            ..LinearModel::default()
        };
        let app = cx.new(|_| AppState::offline());
        app.update(cx, |app, cx| {
            app.set_linear_fixture(jumped(Vec::new(), 0), cx);
        });
        let layout = cx.new(|_| Layout::in_memory());
        let (view, cx) =
            cx.add_window_view(|_, cx| LinearView::new(app.clone(), layout.clone(), cx));
        cx.simulate_resize(gpui::size(gpui::px(1440.), gpui::px(900.)));
        cx.run_until_parked();
        view.read_with(cx, |view, _| {
            assert_eq!(view.revealed, 0, "the jump waits for its list");
        });

        // Then the list answers with the issue sixty rows down.
        app.update(cx, |app, cx| {
            app.set_linear_fixture(jumped((0..60).map(row).collect(), 1), cx);
        });
        cx.run_until_parked();
        view.read_with(cx, |view, _| {
            assert_eq!(view.revealed, 1, "the jump is settled");
            let scroll = view.list_scroll.0.borrow();
            let top = -scroll.base_handle.offset().y;
            let row = gpui::px(super::ROW_HEIGHT);
            // Centred, ENG-50 sits mid-list: at least 30 rows went past.
            assert!(top > row * 30., "the list scrolled toward ENG-50: {top:?}");
        });
    }

    #[test]
    fn a_narrow_window_reads_the_open_issue_in_place_of_the_list() {
        assert!(!list_shown(960., true));
        assert!(list_shown(960., false));
        assert!(list_shown(1200., true));
        assert!(list_shown(1440., true));
    }

    #[test]
    fn a_blank_description_is_no_description() {
        use ensemblr_core::integrations::{
            IssueState, LinearIssueId, LinearOrganizationId, TrackerIssue, TrackerKey,
        };
        let mut detail = ensemblr_client::integrations::LinearIssueDetail {
            issue: TrackerIssue {
                key: TrackerKey::Linear {
                    organization: LinearOrganizationId::new("o"),
                    issue: LinearIssueId::new("i"),
                },
                identifier: "AA-100".to_owned(),
                title: "Scan weho.org for business pages".to_owned(),
                url: "https://linear.app/aa/issue/AA-100".to_owned(),
                team: None,
                project_name: None,
                priority: 0,
                state: IssueState::Canceled,
                state_name: String::new(),
                assignee: None,
                organization_name: None,
                account: None,
                takers: Vec::new(),
                updated_at: String::new(),
            },
            state_id: "canceled".to_owned(),
            state_name: "Canceled".to_owned(),
            description: None,
            comments: Vec::new(),
            cycle: None,
            branch_name: None,
        };
        assert_eq!(description_of(&detail), None);
        detail.description = Some(" \n".to_owned());
        assert_eq!(description_of(&detail), None);
        detail.description = Some("## Goal".to_owned());
        assert_eq!(description_of(&detail), Some("## Goal"));
    }
}
