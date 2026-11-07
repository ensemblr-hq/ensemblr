//! New Workspace's Issues tab: repository first, then an independently
//! filtered list of Tracker issues that repository takes.

use ensemblr_core::ProjectId;
use ensemblr_core::integrations::{TrackerIssue, TrackerKey};
use ensemblr_ui::focus::{ArrowKeys as _, Reach as _};
use ensemblr_ui::menu::{Menu, Row};
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::state::Fill;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, AppContext as _, Context, Entity, FontWeight, InteractiveElement as _,
    IntoElement, ParentElement as _, Render, SharedString, StatefulInteractiveElement as _,
    Styled as _, Subscription, Window, div, px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::input::{Input, InputEvent, InputState};
use gpui_component::menu::DropdownMenu as _;
use gpui_component::scroll::ScrollableElement as _;
use gpui_component::{
    ActiveTheme as _, Disableable as _, Icon, IconName, Sizable as _, WindowExt as _, h_flex,
    v_flex,
};

use crate::model::trackers::{self, AssigneeFilter};
use crate::state::app::AppState;
use crate::strings::integrations::trackers as words;

const ROW: f32 = ensemblr_ui::space::rows::TWO_LINE;
const LIST_MAX_HEIGHT: f32 = ROW * 8.;

/// The Issues tab's state.
pub(crate) struct IssuePicker {
    app: Entity<AppState>,
    search: Entity<InputState>,
    text: String,
    project: Option<ProjectId>,
    assignee: AssigneeFilter,
    selected: Option<TrackerKey>,
    choosing_repository: bool,
    _changed: Subscription,
}

impl IssuePicker {
    fn new(
        app: Entity<AppState>,
        selected: Option<TrackerKey>,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let search = cx.new(|cx| InputState::new(window, cx).placeholder(words::PICKER_SEARCH));
        let changed = cx.subscribe(&search, |this, search, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                search.read(cx).value().trim().clone_into(&mut this.text);
                cx.notify();
            }
        });
        let project = selected
            .as_ref()
            .and_then(|key| app.read(cx).trackers.backlog.issue(key))
            .and_then(|issue| issue.takers.first().copied())
            .or_else(|| {
                app.read(cx)
                    .store()
                    .projects()
                    .next()
                    .map(|project| project.id)
            });
        let choosing_repository = selected
            .as_ref()
            .and_then(|key| app.read(cx).trackers.backlog.issue(key))
            .is_some_and(|issue| issue.takers.len() > 1);
        Self {
            app,
            search,
            text: String::new(),
            project,
            assignee: AssigneeFilter::Anyone,
            selected,
            choosing_repository,
            _changed: changed,
        }
    }

    fn rows(&self, cx: &App) -> Vec<TrackerIssue> {
        let Some(project) = self.project else {
            return Vec::new();
        };
        let backlog = &self.app.read(cx).trackers.backlog;
        trackers::picker(
            backlog.issues(),
            project,
            &self.text,
            &self.assignee,
            &self.app.read(cx).linear().me(),
        )
        .into_iter()
        .filter_map(|index| backlog.issues().get(index).cloned())
        .collect()
    }

    fn create(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let (Some(project), Some(key)) = (self.project, self.selected.clone()) else {
            return;
        };
        let issue = self.app.read(cx).trackers.backlog.issue(&key).cloned();
        let Some(issue) = issue else {
            return;
        };
        crate::state::trackers::create(
            &self.app,
            &issue,
            project,
            Some(window.window_handle()),
            cx,
        );
        window.close_dialog(cx);
    }

    fn issue_list(
        &self,
        rows: Vec<TrackerIssue>,
        empty: &'static str,
        cx: &mut Context<'_, Self>,
    ) -> AnyElement {
        if rows.is_empty() {
            return h_flex()
                .h(px(ROW * 2.))
                .justify_center()
                .text_body()
                .text_color(cx.theme().muted_foreground)
                .child(empty)
                .into_any_element();
        }
        let selected = self.selected.clone();
        let this = cx.entity().downgrade();
        v_flex()
            .max_h(px(LIST_MAX_HEIGHT))
            .overflow_y_scrollbar()
            // Tab reaches the issues, ↑ ↓ step them, ↵ or Space picks one.
            .arrow_keys()
            .children(rows.into_iter().map(|issue| {
                let key = issue.key.clone();
                let this = this.clone();
                issue_row(&issue, selected.as_ref() == Some(&key), cx)
                    .on_click(move |_, _, cx| {
                        let key = key.clone();
                        let _gone = this.update(cx, |this, cx| {
                            this.selected = Some(key);
                            cx.notify();
                        });
                    })
                    .reachable()
            }))
            .into_any_element()
    }

    fn project_button(
        projects: Vec<(ProjectId, SharedString)>,
        label: SharedString,
        current: Option<ProjectId>,
        cx: &mut Context<'_, Self>,
    ) -> AnyElement {
        let picker = cx.entity().downgrade();
        Button::new("issue-project")
            .outline()
            .dense()
            .label(label)
            .dropdown_caret(true)
            .dropdown_menu(move |menu, window, cx| {
                projects
                    .iter()
                    .fold(Menu::new(), |rows, (id, name)| {
                        let (id, picker) = (*id, picker.clone());
                        let row = Row::new(name.clone()).checked(current == Some(id));
                        rows.row(row.on_click(move |_, _, cx| {
                            let _gone = picker.update(cx, |picker, cx| {
                                picker.project = Some(id);
                                if picker.selected.as_ref().is_some_and(|key| {
                                    picker
                                        .app
                                        .read(cx)
                                        .trackers
                                        .backlog
                                        .issue(key)
                                        .is_none_or(|issue| !issue.takers.contains(&id))
                                }) {
                                    picker.selected = None;
                                }
                                cx.notify();
                            });
                        }))
                    })
                    .build(menu, window, cx)
            })
            .into_any_element()
    }

    fn assignee_button(
        assignees: Vec<ensemblr_core::integrations::Person>,
        label: SharedString,
        current: AssigneeFilter,
        cx: &mut Context<'_, Self>,
    ) -> AnyElement {
        let picker = cx.entity().downgrade();
        Button::new("issue-assignee")
            .outline()
            .dense()
            .label(label)
            .dropdown_caret(true)
            .dropdown_menu(move |menu, window, cx| {
                let item = |label: SharedString, filter: AssigneeFilter| {
                    let picker = picker.clone();
                    Row::new(label)
                        .checked(current == filter)
                        .on_click(move |_, _, cx| {
                            let filter = filter.clone();
                            let _gone = picker.update(cx, |picker, cx| {
                                picker.assignee = filter;
                                cx.notify();
                            });
                        })
                };
                // As the Board's issue view offers them.
                let rows = Menu::new()
                    .row(item(words::ANYONE.into(), AssigneeFilter::Anyone))
                    .row(item(words::ME.into(), AssigneeFilter::Me))
                    .row(item(words::UNASSIGNED.into(), AssigneeFilter::Unassigned))
                    .separator();
                assignees
                    .iter()
                    .fold(rows, |rows, person| {
                        rows.row(item(
                            person.name.clone().into(),
                            AssigneeFilter::Person(person.id.clone()),
                        ))
                    })
                    .build(menu, window, cx)
            })
            .into_any_element()
    }
}

pub(super) fn show(
    app: &Entity<AppState>,
    selected: Option<TrackerKey>,
    window: &mut Window,
    cx: &mut App,
) -> Entity<IssuePicker> {
    let choosing_repository = selected
        .as_ref()
        .and_then(|key| app.read(cx).trackers.backlog.issue(key))
        .is_some_and(|issue| issue.takers.len() > 1);
    let view = cx.new(|cx| IssuePicker::new(app.clone(), selected, window, cx));
    let shown = view.clone();
    // It has Cancel beside Create: no ×.
    ensemblr_ui::dialog::open(
        ensemblr_ui::dialog::Kind::Confirm,
        ensemblr_ui::dialog::Size::Large,
        window,
        cx,
        move |dialog, _, _| {
            let title = if choosing_repository {
                words::CHOOSE_REPOSITORY
            } else {
                words::PICKER_TITLE
            };
            (title.into(), dialog.child(shown.clone()))
        },
    );
    view
}

impl Render for IssuePicker {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let projects: Vec<(ProjectId, SharedString)> = self
            .app
            .read(cx)
            .store()
            .projects()
            .map(|project| (project.id, project.name.as_str().to_owned().into()))
            .collect();
        let project_name = self
            .project
            .and_then(|selected| projects.iter().find(|(id, _)| *id == selected))
            .map_or_else(|| words::PICKER_NO_PROJECT.into(), |(_, name)| name.clone());
        let assignees = trackers::assignees(self.app.read(cx).trackers.backlog.issues());
        let assignee_name: SharedString = match &self.assignee {
            AssigneeFilter::Anyone => words::ANYONE.into(),
            AssigneeFilter::Me => words::ME.into(),
            AssigneeFilter::Unassigned => words::UNASSIGNED.into(),
            AssigneeFilter::Person(id) => assignees
                .iter()
                .find(|person| person.id == *id)
                .map_or_else(|| words::ANYONE.into(), |person| person.name.clone().into()),
        };
        let rows = self.rows(cx);
        let count = rows.len();
        let empty = if self.project.is_none() {
            words::PICKER_NO_PROJECT
        } else if self.text.is_empty() {
            words::PICKER_EMPTY
        } else {
            words::PICKER_NO_MATCH
        };
        let list = self.issue_list(rows, empty, cx);
        let can_create = self.project.is_some()
            && self.selected.as_ref().is_some_and(|key| {
                self.app
                    .read(cx)
                    .trackers
                    .backlog
                    .issue(key)
                    .is_some_and(|issue| self.project.is_some_and(|id| issue.takers.contains(&id)))
            });
        let project_button = Self::project_button(projects, project_name, self.project, cx);
        let assignee_button =
            Self::assignee_button(assignees, assignee_name, self.assignee.clone(), cx);
        v_flex()
            .w_full()
            .gap_3()
            .when(self.choosing_repository, |dialog| {
                dialog.child(
                    div()
                        .text_body()
                        .text_color(cx.theme().muted_foreground)
                        .child(words::CHOOSE_REPOSITORY_WHY),
                )
            })
            .child(
                h_flex()
                    .gap_2()
                    .child(
                        div()
                            .text_small()
                            .text_color(cx.theme().muted_foreground)
                            .child(words::PICKER_REPOSITORY),
                    )
                    .child(project_button)
                    .child(assignee_button)
                    .child(div().flex_1())
                    .child(
                        div()
                            .text_small()
                            .text_color(cx.theme().muted_foreground)
                            .child(words::picker_count(count)),
                    ),
            )
            .child(Input::new(&self.search).prefix(Icon::new(IconName::Search).small()))
            .child(list)
            .child(
                h_flex()
                    .justify_end()
                    .gap_2()
                    .child(
                        Button::new("issue-cancel")
                            .ghost()
                            .dense()
                            .label(words::PICKER_CANCEL)
                            .on_click(|_, window, cx| window.close_dialog(cx)),
                    )
                    .child(
                        Button::new("issue-create")
                            .primary()
                            .dense()
                            .label(words::PICKER_CREATE)
                            .disabled(!can_create)
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.create(window, cx);
                            })),
                    ),
            )
    }
}

fn issue_row(issue: &TrackerIssue, selected: bool, cx: &App) -> gpui::Stateful<gpui::Div> {
    h_flex()
        .id(SharedString::from(format!("pick-{}", issue.identifier)))
        .h(px(ROW))
        .gap_3()
        .px_2()
        .rounded_md()
        .cursor_pointer()
        .when(selected, |row| row.bg(Fill::Selected.color(cx)))
        .when(!selected, |row| {
            row.hover(|style| style.bg(Fill::Hover.color(cx)))
        })
        .child(
            div()
                .flex_none()
                .font_family(cx.theme().mono_font_family.clone())
                .text_small()
                .text_color(cx.theme().link)
                .child(issue.identifier.clone()),
        )
        .child(
            v_flex()
                .min_w_0()
                .flex_1()
                .gap_1()
                .child(
                    div()
                        .truncate()
                        .text_body()
                        .font_weight(FontWeight::MEDIUM)
                        .child(issue.title.clone()),
                )
                .child(
                    div()
                        .truncate()
                        .text_small()
                        .text_color(cx.theme().muted_foreground)
                        .child(issue.project_name.clone().unwrap_or_else(|| {
                            issue
                                .assignee
                                .as_ref()
                                .map_or_else(|| words::UNASSIGNED.to_owned(), |p| p.name.clone())
                        })),
                ),
        )
}
