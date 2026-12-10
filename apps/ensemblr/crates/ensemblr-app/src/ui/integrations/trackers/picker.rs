//! New Workspace's Issues tab: repository first, then an independently
//! filtered list of Tracker issues that repository takes.

use ensemblr_core::ProjectId;
use ensemblr_core::integrations::{TrackerIssue, TrackerKey};
use ensemblr_ui::focus::{ArrowKeys as _, Reach as _};
use ensemblr_ui::language::FollowsLanguage as _;
use ensemblr_ui::menu::{Menu, Row};
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::parts::PrimaryAction as _;
use ensemblr_ui::state::Fill;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::base::actions::Confirm;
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
    ActiveTheme as _, Icon, IconName, Sizable as _, WindowExt as _, h_flex, v_flex,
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
    _changed: Subscription,
    _app_changed: Subscription,
}

impl IssuePicker {
    /// Opens the picker for `app`, optionally selecting an issue in `window`.
    fn new(
        app: Entity<AppState>,
        selected: Option<TrackerKey>,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let search = cx.new(|cx| {
            InputState::new(window, cx).placeholder_following(window, cx, || words::PICKER_SEARCH)
        });
        let changed = cx.subscribe(&search, |this, search, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                search.read(cx).value().trim().clone_into(&mut this.text);
                cx.notify();
            }
        });
        let project = super::default_repository(app.read(cx), selected.as_ref());
        let app_changed = cx.observe(&app, |_, _, cx| cx.notify());
        Self {
            app,
            search,
            text: String::new(),
            project,
            assignee: AssigneeFilter::Anyone,
            selected,
            _changed: changed,
            _app_changed: app_changed,
        }
    }

    /// Returns the issues visible under the current repository, search, and assignee filters.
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

    /// Creates from the selected visible row and closes the picker in `window`.
    fn create(&self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let rows = self.rows(cx);
        let (Some(project), Some(issue)) = (
            self.project,
            trackers::visible_selection(&rows, self.selected.as_ref()),
        ) else {
            return;
        };
        crate::state::trackers::create(&self.app, issue, project, Some(window.window_handle()), cx);
        window.close_dialog(cx);
    }

    /// Renders the filtered `rows`, or the `empty` message when there are none.
    /// `cx` routes the dialog's Confirm action to the focused issue row.
    fn issue_list(
        &self,
        rows: Vec<TrackerIssue>,
        empty: &'static str,
        cx: &mut Context<'_, Self>,
    ) -> AnyElement {
        if rows.is_empty() {
            return v_flex()
                .min_h(px(ROW * 2.))
                .justify_center()
                .px_2()
                .text_center()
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
            .arrow_keys()
            .children(rows.into_iter().map(|issue| {
                let key = issue.key.clone();
                let this = this.clone();
                let confirm = this.clone();
                let confirmed_key = key.clone();
                issue_row(&issue, selected.as_ref() == Some(&key), cx)
                    .on_click(move |event, window, cx| {
                        let key = key.clone();
                        let _gone = this.update(cx, |this, cx| {
                            this.selected = Some(key);
                            cx.notify();
                            if super::confirms(event) {
                                this.create(window, cx);
                            }
                        });
                    })
                    .on_action(move |_: &Confirm, window, cx| {
                        let _gone = confirm.update(cx, |picker, cx| {
                            picker.selected = Some(confirmed_key.clone());
                            picker.create(window, cx);
                        });
                    })
                    .reachable()
                    .taking_focus()
            }))
            .into_any_element()
    }

    /// Builds the repository menu for `projects` with `label` on its button.
    /// The checked item is `current` and `cx` routes selection to the picker.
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

    /// Builds the assignee menu for `assignees` with `label` on its button.
    /// The checked filter is `current`; the choices match the Board's. `cx` routes selection.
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

/// Shows and returns the Issues picker for `app` in `window`, with optional
/// `selected` issue. The dialog in `cx` uses Cancel beside Create.
pub(super) fn show(
    app: &Entity<AppState>,
    selected: Option<TrackerKey>,
    window: &mut Window,
    cx: &mut App,
) -> Entity<IssuePicker> {
    let view = cx.new(|cx| IssuePicker::new(app.clone(), selected, window, cx));
    let shown = view.clone();
    ensemblr_ui::dialog::open(
        ensemblr_ui::dialog::Kind::Confirm,
        ensemblr_ui::dialog::Size::Large,
        window,
        cx,
        move |dialog, _, _| (words::PICKER_TITLE.into(), dialog.child(shown.clone())),
    );
    view
}

impl Render for IssuePicker {
    /// Renders the picker, its current filters, and visible rows using `cx`.
    /// The dialog owns the supplied window.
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
        } else if self.text.is_empty() && self.assignee == AssigneeFilter::Anyone {
            words::PICKER_EMPTY
        } else {
            words::PICKER_NO_MATCH
        };
        let can_create = trackers::visible_selection(&rows, self.selected.as_ref()).is_some();
        let list = self.issue_list(rows, empty.get(), cx);
        let project_button = Self::project_button(projects, project_name, self.project, cx);
        let assignee_button =
            Self::assignee_button(assignees, assignee_name, self.assignee.clone(), cx);
        v_flex()
            .w_full()
            .gap_3()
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
                            .primary_action(can_create, cx)
                            .dense()
                            .label(words::PICKER_CREATE)
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.create(window, cx);
                            })),
                    ),
            )
    }
}

/// Renders an issue with its selection state and available assignee and project.
fn issue_row(issue: &TrackerIssue, selected: bool, cx: &App) -> gpui::Stateful<gpui::Div> {
    let detail = [
        issue.assignee.as_ref().map(|person| person.name.as_str()),
        issue.project_name.as_deref(),
    ]
    .into_iter()
    .flatten()
    .filter(|text| !text.is_empty())
    .collect::<Vec<_>>()
    .join(" · ");
    h_flex()
        .id(SharedString::from(format!("pick-{:?}", issue.key)))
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
                .when(!detail.is_empty(), |row| {
                    row.child(
                        div()
                            .truncate()
                            .text_small()
                            .text_color(cx.theme().muted_foreground)
                            .child(detail),
                    )
                }),
        )
}
