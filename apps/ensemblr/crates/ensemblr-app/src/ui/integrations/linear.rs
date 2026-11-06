//! Linear's list/detail surface, account rows and linked-issue label.

mod pickers;
pub(crate) mod settings;

use ensemblr_client::integrations::{IssuePatch, LinearFilter, LinearIssueDetail, LinearScope};
use ensemblr_core::integrations::{IssueState, TrackerIssue};
use ensemblr_ui::focus::{ArrowKeys as _, Reach as _};
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::settings_parts::note;
use ensemblr_ui::tooltip::Tipped as _;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, AppContext as _, Context, Entity, FontWeight, InteractiveElement as _,
    IntoElement, ParentElement as _, Render, SharedString, StatefulInteractiveElement as _,
    Styled as _, Subscription, Window, div, img, px, uniform_list,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::input::{Escape, Input, InputEvent, InputState, Textarea, TextareaState};
use gpui_component::scroll::ScrollableElement as _;
use gpui_component::text::{TextView, TextViewState};
use gpui_component::{
    ActiveTheme as _, Disableable as _, Icon, IconName, Sizable as _, h_flex, v_flex,
};

use crate::command::integrations::IntegrationsCommand;
use crate::model::View;
use crate::model::linear::{AssigneeFilter, LinearModel, LinearSaved, LinkedIssue};
use crate::state::app::AppState;
use crate::state::layout::Layout;
use crate::strings::integrations::linear as words;

const TOOLBAR: f32 = 44.;
const LIST_WIDTH: f32 = 318.;
/// The widest the issue reads, as an answer does.
const READING: f32 = ensemblr_ui::timeline::READING_WIDTH;

const EDITOR_WIDTH: f32 = 272.;
const ROW_HEIGHT: f32 = ensemblr_ui::space::rows::TWO_LINE;

/// Linear's cached centre-region view.
pub(crate) struct LinearView {
    app: Entity<AppState>,
    layout: Entity<Layout>,
    fields: Option<EditorFields>,
    /// The shown description, parsed once per text so a selection holds.
    body: Option<(String, Entity<TextViewState>)>,
    _app: Subscription,
}

struct EditorFields {
    identifier: String,
    title: Entity<InputState>,
    description: Entity<TextareaState>,
    /// Enter in the title saves it.
    _enter: Subscription,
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
            _app: subscription,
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
            .child(self.assignee_filter(model))
            .child(div().flex_1())
            .child(
                Button::new("linear-reset")
                    .ghost()
                    .dense()
                    .label(words::RESET_FILTERS)
                    .disabled(
                        model.filter == LinearFilter::default()
                            && model.assignee == AssigneeFilter::All,
                    )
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
        let open = model
            .detail
            .as_ref()
            .map(|detail| detail.issue.identifier.clone());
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
                    let starts_group = index == 0
                        || issues.get(index - 1).is_none_or(|previous| {
                            previous.state != issue.state
                                || previous.project_name != issue.project_name
                        });
                    let selected = open.as_ref() == Some(&issue.identifier);
                    Some(issue_row(issue, (starts_group, selected), &app, cx))
                })
                .collect::<Vec<_>>()
        })
        .size_full()
        .arrow_keys()
        .into_any_element()
    }

    fn detail(&mut self, model: &LinearModel, cx: &mut Context<'_, Self>) -> AnyElement {
        let Some(detail) = &model.detail else {
            return quiet(words::PICK, cx);
        };
        let description = description_of(detail);
        let markdown = match &self.body {
            Some((text, state)) if text == description => state.clone(),
            _ => {
                let state = cx.new(|cx| TextViewState::markdown(description, cx));
                self.body = Some((description.to_owned(), state.clone()));
                state
            }
        };
        let app = self.app.clone();
        v_flex()
            .id("linear-issue-detail")
            .size_full()
            .overflow_y_scrollbar()
            .px_6()
            .py_4()
            .gap_6()
            // The issue reads in the answers' column, centred in a wide pane.
            .items_center()
            .child(
                v_flex()
                    .w_full()
                    .max_w(px(READING))
                    .gap_1()
                    .child(
                        h_flex()
                            .gap_2()
                            .child(tag(detail.issue.identifier.clone(), cx))
                            .child(state_name(detail.issue.state)),
                    )
                    .child(
                        div()
                            .text_title()
                            .child(detail.issue.title.clone()),
                    )
                    .child(
                        h_flex()
                            .gap_2()
                            .text_small()
                            .text_color(ensemblr_ui::ink::meta(cx))
                            .children(detail.issue.organization_name.clone())
                            .children(detail.issue.project_name.clone()),
                    ),
            )
            .child(
                v_flex()
                    .w_full()
                    .max_w(px(READING))
                    .gap_2()
                    .child(section_title(words::DESCRIPTION))
                    .child(
                        div()
                            .text_reading()
                            .child(TextView::new(&markdown).plugin(ensemblr_ui::markdown::Answer)),
                    )
                    .when(description.contains("uploads.linear.app"), |body| {
                        let images = model.assets.values().map(|path| {
                            img(path.clone())
                                .w_full()
                                .max_h(px(360.))
                                .rounded_lg()
                                .into_any_element()
                        });
                        if model.assets.is_empty() {
                            body.child(image_placeholder(cx))
                        } else {
                            body.children(images)
                        }
                    }),
            )
            .child(
                v_flex()
                    .w_full()
                    .max_w(px(READING))
                    .gap_2()
                    .child(section_title(words::COMMENTS))
                    .children(detail.comments.iter().map(|comment| {
                        v_flex()
                            .gap_1()
                            .py_2()
                            .border_t_1()
                            .border_color(cx.theme().border)
                            .child(
                                div().text_small().font_weight(FontWeight::MEDIUM).child(
                                    comment
                                        .author
                                        .clone()
                                        .unwrap_or_else(|| "Linear".to_owned()),
                                ),
                            )
                            .child(div().text_reading().child(comment.body.clone()))
                    })),
            )
            // The editor beside it is the Edit button's whole effect.
            .when(!model.editing, |detail| {
                detail.child(
                    h_flex().w_full().max_w(px(READING)).child(
                        Button::new("linear-edit")
                            .secondary()
                            .dense()
                            .label(words::EDIT)
                            .on_click(move |_, _, cx| {
                                app.update(cx, |app, cx| app.edit_linear(true, cx));
                            }),
                    ),
                )
            })
            .into_any_element()
    }

    fn editor(
        &mut self,
        detail: Option<&LinearIssueDetail>,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> AnyElement {
        let Some(detail) = detail else {
            return div().into_any_element();
        };
        let (title_field, description_field) = {
            let fields = self.editor_fields(detail, window, cx);
            (fields.title.clone(), fields.description.clone())
        };
        let metadata = detail
            .issue
            .account
            .and_then(|account| self.app.read(cx).linear().metadata.get(&account).cloned());
        let metadata = metadata.as_ref();
        let closing = self.app.clone();
        v_flex()
            .id("linear-editor")
            .w(px(EDITOR_WIDTH))
            .h_full()
            // A short window would cut the last pickers off.
            .overflow_y_scrollbar()
            // Esc in either field closes the editor, as its × does.
            .capture_action(move |_: &Escape, _, cx| {
                closing.update(cx, |app, cx| app.edit_linear(false, cx));
            })
            .flex_none()
            .border_l_1()
            .border_color(cx.theme().border)
            .bg(cx.theme().background)
            .px_4()
            .py_4()
            .gap_4()
            .child(self.editor_header())
            .child(self.title_editor(&title_field, cx))
            .child(self.description_editor(&description_field, cx))
            .child(labelled(
                words::STATE,
                pickers::state(&self.app, detail, metadata),
                cx,
            ))
            .child(labelled(
                words::ASSIGNEE,
                pickers::assignee(&self.app, detail, metadata),
                cx,
            ))
            .child(labelled(
                words::PRIORITY,
                pickers::priority(&self.app, detail.issue.priority),
                cx,
            ))
            .into_any_element()
    }

    fn editor_header(&self) -> AnyElement {
        let app = self.app.clone();
        h_flex()
            .child(div().font_weight(FontWeight::SEMIBOLD).child(words::EDIT))
            .child(div().flex_1())
            .child(
                Button::new("linear-editor-close")
                    .ghost()
                    .dense()
                    .icon(IconName::Close)
                    .tip(words::CLOSE_EDITOR)
                    .on_click(move |_, _, cx| {
                        app.update(cx, |app, cx| app.edit_linear(false, cx));
                    }),
            )
            .into_any_element()
    }

    fn title_editor(&self, field: &Entity<InputState>, cx: &App) -> AnyElement {
        let app = self.app.clone();
        let value = field.clone();
        v_flex()
            .gap_1()
            .child(note(words::TITLE, cx))
            .child(Input::new(field).dense())
            .child(
                Button::new("linear-save-title")
                    .secondary()
                    .dense()
                    .label(words::SAVE_TITLE)
                    .on_click(move |_, _, cx| {
                        let title = value.read(cx).value().to_string();
                        app.update(cx, |app, cx| {
                            app.update_linear_issue(
                                IssuePatch {
                                    title: Some(title),
                                    ..IssuePatch::default()
                                },
                                cx,
                            );
                        });
                    }),
            )
            .into_any_element()
    }

    fn description_editor(&self, field: &Entity<TextareaState>, cx: &App) -> AnyElement {
        let app = self.app.clone();
        let value = field.clone();
        v_flex()
            .gap_1()
            .child(note(words::DESCRIPTION, cx))
            .child(Textarea::new(field).h(px(92.)))
            .child(
                Button::new("linear-save-description")
                    .secondary()
                    .dense()
                    .label(words::SAVE_DESCRIPTION)
                    .on_click(move |_, _, cx| {
                        let description = value.read(cx).value().to_string();
                        app.update(cx, |app, cx| {
                            app.update_linear_issue(
                                IssuePatch {
                                    description: Some(description),
                                    ..IssuePatch::default()
                                },
                                cx,
                            );
                        });
                    }),
            )
            .into_any_element()
    }

    fn editor_fields(
        &mut self,
        detail: &LinearIssueDetail,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> &EditorFields {
        let current = self
            .fields
            .as_ref()
            .is_some_and(|fields| fields.identifier == detail.issue.identifier);
        if !current {
            self.fields = None;
        }
        let app = self.app.clone();
        self.fields.get_or_insert_with(|| {
            let title =
                cx.new(|cx| InputState::new(window, cx).default_value(detail.issue.title.clone()));
            let description = cx.new(|cx| TextareaState::new(window, cx).submit_on_enter(false));
            description.update(cx, |input, cx| {
                input.set_value(detail.description.clone().unwrap_or_default(), window, cx);
            });
            let enter = cx.subscribe(&title, move |_, field, event: &InputEvent, cx| {
                if matches!(event, InputEvent::PressEnter { .. }) {
                    let title = field.read(cx).value().to_string();
                    app.update(cx, |app, cx| {
                        app.update_linear_issue(
                            IssuePatch {
                                title: Some(title),
                                ..IssuePatch::default()
                            },
                            cx,
                        );
                    });
                }
            });
            EditorFields {
                identifier: detail.issue.identifier.clone(),
                title,
                description,
                _enter: enter,
            }
        })
    }
}

impl Render for LinearView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let model = self.app.read(cx).linear().clone();
        let editor_hides_list = model.editing && window.viewport_size().width.as_f32() < 1280.;
        let failure = model.failure.clone().map(|failure| {
            div()
                .px_3()
                .py_2()
                .border_b_1()
                .border_color(cx.theme().danger.opacity(0.3))
                .bg(cx.theme().danger.opacity(0.08))
                .text_body()
                .child(failure)
        });
        let notice = model
            .notice
            .clone()
            .or_else(|| model.narrowed_message())
            .map(|notice| {
                div()
                    .px_3()
                    .py_2()
                    .border_b_1()
                    .border_color(cx.theme().border)
                    .bg(cx.theme().secondary.opacity(0.45))
                    .text_body()
                    .child(notice)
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
                    .when(!editor_hides_list, |row| {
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
                        div()
                            .flex_1()
                            .min_w_0()
                            .h_full()
                            .child(self.detail(&model, cx)),
                    )
                    .when(model.editing, |row| {
                        row.child(self.editor(model.detail.as_ref(), window, cx))
                    }),
            )
    }
}

fn issue_row(
    issue: &TrackerIssue,
    (starts_group, selected): (bool, bool),
    app: &Entity<AppState>,
    cx: &App,
) -> AnyElement {
    let identifier = issue.identifier.clone();
    let account = issue.account;
    let app = app.clone();
    let muted = ensemblr_ui::ink::meta(cx);
    // The title takes the row's width; the number, state, Project and
    // organisation share one quiet line under it.
    let facts = [
        Some(identifier.clone()),
        starts_group.then(|| state_name(issue.state).to_string()),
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
    v_flex()
        .id(SharedString::from(format!("linear-issue-{identifier}")))
        .h(px(ROW_HEIGHT))
        .w_full()
        .px_3()
        .justify_center()
        .gap_1()
        .border_b_1()
        .border_color(cx.theme().border)
        .cursor_pointer()
        .when(selected, |row| row.bg(cx.theme().secondary))
        .hover(|row| row.bg(cx.theme().secondary.opacity(0.7)))
        .child(
            div()
                .truncate()
                .text_body()
                .font_weight(FontWeight::MEDIUM)
                .child(issue.title.clone()),
        )
        .child(div().truncate().text_small().text_color(muted).child(facts))
        .on_click(move |_, _, cx| {
            let identifier = identifier.clone();
            app.update(cx, |app, cx| {
                app.open_linear_issue(account, identifier, cx);
            });
        })
        .reachable()
        .into_any_element()
}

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

fn state_name(state: IssueState) -> &'static str {
    match state {
        IssueState::Triage => "Triage",
        IssueState::Backlog => "Backlog",
        IssueState::Unstarted => "Unstarted",
        IssueState::Started => "Started",
        IssueState::Completed => "Completed",
        IssueState::Canceled => "Canceled",
        IssueState::Open => "Open",
    }
}

fn keep_filters(app: &Entity<AppState>, layout: &Entity<Layout>, cx: &mut App) {
    let state = app.read(cx);
    let shown = state.linear();
    let saved = LinearSaved {
        filter: shown.filter.clone(),
        assignee: shown.assignee,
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
        .child(control)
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

fn image_placeholder(cx: &App) -> AnyElement {
    h_flex()
        .h(px(116.))
        .w_full()
        .items_center()
        .justify_center()
        .gap_2()
        .rounded_lg()
        .border_1()
        .border_dashed()
        .border_color(cx.theme().input)
        .text_body()
        .text_color(cx.theme().muted_foreground)
        .child(Icon::new(IconName::File).small())
        .child(words::IMAGE)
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
                    app.open_linear_issue(account, identifier, cx);
                }),
                Some(LinkedIssue::Web { url, .. }) => cx.open_url(&url),
                None => {}
            }
        }
        _ => {}
    }
}

/// An issue's description, or the line saying it has none.
fn description_of(detail: &LinearIssueDetail) -> &str {
    detail
        .description
        .as_deref()
        .unwrap_or(words::NO_DESCRIPTION)
}
