//! New Workspace's Issues tab: repository first, then an independently
//! filtered list of Tracker issues that repository takes.

use ensemblr_core::ProjectId;
use ensemblr_core::integrations::{TrackerIssue, TrackerKey};
use ensemblr_ui::focus::{ArrowKeys as _, Reach as _};
use ensemblr_ui::language::FollowsLanguage as _;
use ensemblr_ui::menu::{Menu, Row};
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::parts::PrimaryAction as _;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::base::actions::Confirm;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, AppContext as _, Context, Entity, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, SharedString, StatefulInteractiveElement as _, Styled as _,
    Subscription, Window, div, px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::input::{Enter, Input, InputEvent, InputState};
use gpui_component::menu::DropdownMenu as _;
use gpui_component::scroll::ScrollableElement as _;
use gpui_component::{
    ActiveTheme as _, Disableable as _, Icon, IconName, Sizable as _, WindowExt as _, h_flex,
    v_flex,
};

use crate::model::create_from::Tab;
use crate::model::project;
use crate::model::trackers::{self, AssigneeFilter};
use crate::state::app::AppState;
use crate::strings::create_from as lists;
use crate::strings::integrations::trackers as words;
use crate::ui::avatar::project_avatar;
use crate::ui::create_from::{
    AVATAR, Columns, Note, columns, empty_view, held_back, issue_glyph, issue_tag, nothing_waiting,
    widest,
};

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
            InputState::new(window, cx)
                .placeholder_following(window, cx, || lists::search(Tab::Issues))
        });
        let changed = cx.subscribe(&search, |this, search, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                search.read(cx).value().trim().clone_into(&mut this.text);
                this.keep_selection(cx);
                cx.notify();
            }
        });
        let project = super::default_repository(app.read(cx), selected.as_ref());
        if let Some(project) = project {
            crate::state::trackers::retry_backlog_of(&app, project, cx);
        }
        let app_changed = cx.observe(&app, |this, _, cx| {
            if let Some(project) = this.project {
                crate::state::trackers::follow_backlog_of(&this.app.clone(), project, cx);
            }
            this.keep_selection(cx);
            cx.notify();
        });
        let mut picker = Self {
            app,
            search,
            text: String::new(),
            project,
            assignee: AssigneeFilter::Anyone,
            selected,
            _changed: changed,
            _app_changed: app_changed,
        };
        picker.keep_selection(cx);
        picker
    }

    /// Selects the first visible row in `cx` when the selection is empty or
    /// not among the visible rows, so Enter in the search always has a target.
    fn keep_selection(&mut self, cx: &App) {
        self.forget_missing_person(cx);
        let rows = self.rows(cx);
        if trackers::visible_selection(&rows, self.selected.as_ref()).is_none() {
            self.selected = rows.first().map(|issue| issue.key.clone());
        }
    }

    /// A Person filter names someone of one Machine's Backlog: once the shown
    /// repository's Backlog in `cx` is loaded without them, the filter is
    /// Anyone again, as its button already reads.
    fn forget_missing_person(&mut self, cx: &App) {
        let AssigneeFilter::Person(id) = &self.assignee else {
            return;
        };
        let missing = self
            .project
            .and_then(|project| self.app.read(cx).backlog_for(project))
            .is_some_and(|backlog| {
                backlog.loaded
                    && trackers::assignees(backlog.issues())
                        .iter()
                        .all(|person| person.id != *id)
            });
        if missing {
            self.assignee = AssigneeFilter::Anyone;
        }
    }

    /// Creates from the selected visible row when the search field handles Enter.
    fn on_enter(&mut self, _: &Enter, window: &mut Window, cx: &mut Context<'_, Self>) {
        cx.stop_propagation();
        self.create(window, cx);
    }

    /// Returns the issues visible under the current repository, search, and assignee filters.
    fn rows(&self, cx: &App) -> Vec<TrackerIssue> {
        let Some(project) = self.project else {
            return Vec::new();
        };
        let issues = self.app.read(cx).backlog_issues_for(project);
        trackers::picker(issues, project, &self.text, &self.assignee)
            .into_iter()
            .filter_map(|index| issues.get(index).cloned())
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

    /// Renders the filtered `rows`, or what `note` says when there are none.
    /// `cx` routes the dialog's Confirm action to the focused issue row.
    fn issue_list(
        &self,
        rows: Vec<TrackerIssue>,
        note: Note,
        cx: &mut Context<'_, Self>,
    ) -> AnyElement {
        if rows.is_empty() {
            return empty_view(note, ROW * 2., &self.app, self.project, cx);
        }
        let selected = self.selected.clone();
        let multiple = self.project.is_some_and(|project| {
            crate::model::create_from::organizations(crate::ui::create_from::taken(
                self.app.read(cx),
                project,
            ))
            .len()
                >= 2
        });
        let identifiers: Vec<SharedString> = rows
            .iter()
            .map(|issue| issue.identifier.clone().into())
            .collect();
        let widest = widest(&identifiers);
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
                let shown = (selected.as_ref() == Some(&key), multiple);
                issue_row(&issue, widest.clone(), shown, cx)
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

    /// What the list says in `cx` while it has no rows, and the way out.
    fn note(&self, cx: &App) -> Note {
        let Some(project) = self.project else {
            return Note::plain(words::PICKER_NO_PROJECT.to_string());
        };
        let app = self.app.read(cx);
        held_back(app, project).unwrap_or_else(|| {
            if self.text.is_empty() && self.assignee == AssigneeFilter::Anyone {
                nothing_waiting(app, words::PICKER_EMPTY.to_string())
            } else {
                Note::plain(words::PICKER_NO_MATCH.to_string())
            }
        })
    }

    /// The row of `rows` for the repository the picker shows, found in `app`.
    ///
    /// Returns `None` when no row's repository holds the picker's Project.
    /// A row stands for its repository's first clone, so the match is by
    /// repository: the picker's own clone may be another one, and which one
    /// is first changes as Environments connect.
    fn chosen<'a>(
        &self,
        rows: &'a [(ProjectId, SharedString)],
        app: &AppState,
    ) -> Option<&'a (ProjectId, SharedString)> {
        let selected = self.project?;
        let held = project::merge(app.project_stores())
            .into_iter()
            .find(|held| held.holds(selected))?;
        rows.iter().find(|(id, _)| held.holds(*id))
    }

    /// Returns the repository button's words: the `chosen` row's name, else,
    /// while the picker's Machine is away, the name its Store in `app` still
    /// holds.
    fn project_label(
        &self,
        chosen: Option<&(ProjectId, SharedString)>,
        app: &AppState,
    ) -> SharedString {
        chosen.map_or_else(
            || {
                self.project
                    .and_then(|project| app.retained_project(project))
                    .map_or_else(
                        || words::PICKER_NO_PROJECT.into(),
                        |project| project.name.as_str().to_owned().into(),
                    )
            },
            |(_, name)| name.clone(),
        )
    }

    /// Shows the repository of `project` in `cx`; the one already shown
    /// keeps its Machine.
    fn choose_repository(&mut self, project: ProjectId, cx: &mut Context<'_, Self>) {
        let held = self.project.is_some_and(|shown| {
            project::merge(self.app.read(cx).project_stores())
                .iter()
                .any(|held| held.holds(shown) && held.holds(project))
        });
        if !held {
            self.retarget(project, cx);
        }
    }

    /// Shows the clone `project` in `cx`, following its Backlog, and again
    /// if that had failed.
    fn retarget(&mut self, project: ProjectId, cx: &mut Context<'_, Self>) {
        self.project = Some(project);
        crate::state::trackers::retry_backlog_of(&self.app.clone(), project, cx);
        self.keep_selection(cx);
        cx.notify();
    }

    /// Builds the picker of the Machine that makes the Workspace in `cx`,
    /// `None` unless several hold the repository.
    fn machine_picker(&self, cx: &Context<'_, Self>) -> Option<AnyElement> {
        let picker = cx.entity().downgrade();
        crate::ui::environments::picker::of_clones(
            "issue-machine",
            self.app.read(cx),
            self.project?,
            move |clone, cx| {
                let _gone = picker.update(cx, |picker, cx| picker.retarget(clone, cx));
            },
        )
    }

    /// Builds the repository menu for `projects` with `label` and `avatar` on
    /// its button.
    /// The checked item is `current` and `cx` routes selection to the picker.
    fn project_button(
        projects: Vec<(ProjectId, SharedString)>,
        (label, avatar): (SharedString, Option<AnyElement>),
        current: Option<ProjectId>,
        cx: &mut Context<'_, Self>,
    ) -> AnyElement {
        let picker = cx.entity().downgrade();
        Button::new("issue-project")
            .outline()
            .dense()
            .child(h_flex().gap_2().children(avatar).child(label))
            .disabled(projects.is_empty())
            .dropdown_caret(true)
            .dropdown_menu(move |menu, window, cx| {
                projects
                    .iter()
                    .fold(Menu::new(), |rows, (id, name)| {
                        let (id, picker) = (*id, picker.clone());
                        let row = Row::new(name.clone()).checked(current == Some(id));
                        rows.row(row.on_click(move |_, _, cx| {
                            let _gone = picker.update(cx, |picker, cx| {
                                picker.choose_repository(id, cx);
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
                                picker.keep_selection(cx);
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
/// `selected` issue; without one, the first visible row is selected. The
/// dialog in `cx` uses Cancel beside Create, and the search field takes focus.
pub(super) fn show(
    app: &Entity<AppState>,
    selected: Option<TrackerKey>,
    window: &mut Window,
    cx: &mut App,
) -> Entity<IssuePicker> {
    let view = cx.new(|cx| IssuePicker::new(app.clone(), selected, window, cx));
    let search = view.read(cx).search.clone();
    let shown = view.clone();
    ensemblr_ui::dialog::open(
        ensemblr_ui::dialog::Kind::Confirm,
        ensemblr_ui::dialog::Size::Large,
        window,
        cx,
        move |dialog, _, _| (words::PICKER_TITLE.into(), dialog.child(shown.clone())),
    );
    window.defer(cx, move |window, cx| {
        search.update(cx, |search, cx| search.focus(window, cx));
    });
    view
}

impl Render for IssuePicker {
    /// Renders the picker, its current filters, and visible rows using `cx`.
    /// The dialog owns the supplied window.
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let projects = super::repositories(self.app.read(cx), None);
        let chosen = self.chosen(&projects, self.app.read(cx)).cloned();
        let project_name = self.project_label(chosen.as_ref(), self.app.read(cx));
        let assignees = trackers::assignees(self.project.map_or(&[][..], |project| {
            self.app.read(cx).backlog_issues_for(project)
        }));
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
        let note = self.note(cx);
        let can_create = trackers::visible_selection(&rows, self.selected.as_ref()).is_some();
        let list = self.issue_list(rows, note, cx);
        let machine_picker = self.machine_picker(cx);
        let chosen = chosen.map(|(id, _)| id);
        let tinted = chosen.or(self.project).map(|project| {
            let copy = self.app.read(cx).connected_copy(project);
            copy.unwrap_or(project)
        });
        let avatar =
            tinted.map(|project| project_avatar(&self.app.clone(), project, px(AVATAR), cx));
        let project_button = Self::project_button(projects, (project_name, avatar), chosen, cx);
        let assignee_button =
            Self::assignee_button(assignees, assignee_name, self.assignee.clone(), cx);
        v_flex()
            .w_full()
            .gap_3()
            .capture_action(cx.listener(Self::on_enter))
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
                    .children(machine_picker)
                    .child(
                        div()
                            .text_small()
                            .text_color(cx.theme().muted_foreground)
                            .child(words::ASSIGNEE.get()),
                    )
                    .child(assignee_button)
                    .child(div().flex_1())
                    .when(count > 0, |bar| {
                        bar.child(
                            div()
                                .debug_selector(|| "issue-count".to_owned())
                                .text_small()
                                .text_color(cx.theme().muted_foreground)
                                .child(words::picker_count(count)),
                        )
                    }),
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

/// The row of `issue` as Create from… draws it, ending in its assignee's
/// name. `widest` is the list's longest identifier, and `(selected,
/// multiple)` says whether the row is selected and whether several
/// organizations are in play, which is when the organization shows.
fn issue_row(
    issue: &TrackerIssue,
    widest: Option<SharedString>,
    (selected, multiple): (bool, bool),
    cx: &App,
) -> gpui::Stateful<gpui::Div> {
    let contents = Columns {
        glyph: issue_glyph(issue),
        lead: Some(issue.identifier.clone().into()),
        widest,
        title: issue.title.clone().into(),
        tag: issue_tag(issue, multiple),
    };
    let id = SharedString::from(format!("pick-{:?}", issue.key));
    let assignee = issue.assignee.as_ref().map(|person| person.name.clone());
    columns(id, contents, selected, None, cx).when_some(assignee, |row, name| {
        row.child(
            div()
                .flex_none()
                .max_w(px(140.))
                .truncate()
                .text_small()
                .text_color(cx.theme().muted_foreground)
                .child(name),
        )
    })
}

#[cfg(test)]
mod tests {
    use ensemblr_client::integrations::TrackersEvent;
    use ensemblr_core::integrations::{LinearAccountId, TrackerIssue};
    use gpui::{Entity, Focusable as _, TestAppContext, VisualTestContext};
    use serde_json::json;

    use super::IssuePicker;
    use crate::model::workspaces::testing::{project, project_id};
    use crate::state::fake_daemon::{FakeDaemon, done, subscribed};

    /// A daemon with Project 1 that refuses every Workspace it is asked for.
    fn refusing_daemon() -> FakeDaemon {
        FakeDaemon::start(|request| match request["type"].as_str() {
            Some("subscribe_workspaces") => {
                subscribed(&json!([project(1, "concierge")]), &json!([]))
            }
            Some("create_workspace") => json!({"err": {"code": "unsupported"}}),
            _ if request["integrations"] == "overview" => {
                crate::state::fake_daemon::overview(&[(42, "org-acme")], &[])
            }
            _ => done(),
        })
    }

    /// Opens the picker on the long Backlog, each issue read through
    /// `account`, with nothing preselected. Returns the picker, the window
    /// after two frames, and the client's runtime.
    fn opened<'a>(
        fake: &FakeDaemon,
        account: LinearAccountId,
        cx: &'a mut TestAppContext,
    ) -> (
        Entity<IssuePicker>,
        &'a mut VisualTestContext,
        tokio::runtime::Runtime,
    ) {
        let (app, runtime, window) = super::super::connected(fake, cx);
        let picker = window.update(|window, cx| {
            let issues = crate::ui::create_from::testing::long_backlog()
                .into_iter()
                .map(|issue| TrackerIssue {
                    account: Some(account.into()),
                    ..issue
                })
                .collect();
            app.update(cx, |app, cx| {
                crate::state::trackers::receive(
                    &mut app.trackers.backlog,
                    TrackersEvent::Resubscribed {
                        issues,
                        freshness: Vec::new(),
                    },
                );
                cx.notify();
            });
            super::show(&app, None, window, cx)
        });
        window.run_until_parked();
        window.update(|window, cx| window.draw(cx).clear(cx));
        window.update(|window, cx| window.draw(cx).clear(cx));
        (picker, window, runtime)
    }

    /// Checks that the picker opens with the search field focused and the
    /// first visible row selected.
    #[gpui::test]
    fn the_picker_opens_with_the_search_focused_and_the_first_row_selected(
        cx: &mut TestAppContext,
    ) {
        let account = LinearAccountId::from_uuid(uuid::Uuid::from_u128(42));
        let fake = refusing_daemon();
        let (picker, window, _runtime) = opened(&fake, account, cx);
        window.update(|window, cx| {
            let picker = picker.read(cx);
            assert!(picker.search.read(cx).focus_handle(cx).is_focused(window));
            let rows = picker.rows(cx);
            assert!(rows.len() > 1);
            assert_eq!(picker.selected.as_ref(), rows.first().map(|row| &row.key));
        });
    }

    /// Checks that typing an issue's ID moves the selection to its row, and
    /// Enter in the search creates from it.
    #[gpui::test]
    fn typing_an_id_selects_its_row_and_enter_creates_from_it(cx: &mut TestAppContext) {
        let account = LinearAccountId::from_uuid(uuid::Uuid::from_u128(42));
        let fake = refusing_daemon();
        let (picker, window, _runtime) = opened(&fake, account, cx);
        window.simulate_input("AA-205");
        window.run_until_parked();
        window.update(|_, cx| {
            let picker = picker.read(cx);
            let rows = picker.rows(cx);
            assert_eq!(rows.len(), 1);
            assert_eq!(rows[0].identifier, "AA-205");
            assert_eq!(picker.selected.as_ref(), Some(&rows[0].key));
        });

        window.simulate_keystrokes("enter");
        crate::ui::chat::view::tests::settle(window, |_| {
            !fake.requests("create_workspace").is_empty()
        });
        let asked = fake.requests("create_workspace");
        assert_eq!(asked.len(), 1);
        assert_eq!(asked[0]["project"], json!(project_id(1)));
        assert_eq!(
            asked[0]["source"],
            json!({"kind": "linear_issue", "account": account, "issue": "issue-205"})
        );
    }

    /// Checks that a row's tag names the organization only while several
    /// are in play.
    #[test]
    fn a_rows_tag_names_the_organization_only_with_several_connected() {
        let issue = crate::ui::create_from::testing::long_backlog().remove(1);
        let tag = |multiple| crate::ui::create_from::issue_tag(&issue, multiple);
        assert_eq!(tag(true).as_deref(), Some("Acme · Helix"));
        assert_eq!(tag(false).as_deref(), Some("Helix"));
    }

    /// Picking the other Machine lists the Backlog of its clone, and picking
    /// the shown repository again keeps that Machine.
    #[gpui::test]
    fn a_picker_lists_the_backlog_of_the_machine_picked(cx: &mut TestAppContext) {
        use gpui::AppContext as _;

        use crate::state::app::AppState;
        use crate::ui::create_from::testing::long_backlog;

        cx.update(|cx| {
            gpui_component::init(cx);
            ensemblr_ui::theme::init(cx);
        });
        let studio = ensemblr_core::EnvironmentId::from_uuid(uuid::Uuid::from_u128(2));
        let app = cx.new(|_| {
            let app = AppState::two_environments();
            let own = ensemblr_core::EnvironmentId::from_uuid(uuid::Uuid::from_u128(1));
            app.with_backlog_in(own, long_backlog())
                .with_backlog_in(studio, Vec::new())
        });
        let (picker, cx) =
            cx.add_window_view(|window, cx| IssuePicker::new(app.clone(), None, window, cx));
        cx.update(|window, cx| window.draw(cx).clear(cx));
        assert!(cx.debug_bounds("issue-machine").is_some());
        cx.update(|_, cx| {
            picker.update(cx, |picker, cx| {
                assert_ne!(picker.rows(cx), Vec::new());
                picker.retarget(project_id(101), cx);
                picker.choose_repository(project_id(1), cx);
                assert_eq!(picker.project, Some(project_id(101)));
                assert_eq!(picker.rows(cx), Vec::new());
                picker.choose_repository(project_id(102), cx);
            });
        });
        cx.run_until_parked();
        cx.update(|window, cx| window.draw(cx).clear(cx));
        assert!(cx.debug_bounds("issue-machine").is_none());
    }

    /// "Me" in another Machine's Backlog is that Machine's viewer, whether or
    /// not this Machine holds the account.
    #[gpui::test]
    fn me_on_another_machine_is_that_machines_viewer(cx: &mut TestAppContext) {
        use gpui::AppContext as _;

        use crate::model::trackers::AssigneeFilter;
        use crate::state::app::AppState;
        use crate::ui::create_from::testing::long_backlog;

        cx.update(|cx| {
            gpui_component::init(cx);
            ensemblr_ui::theme::init(cx);
        });
        let studio = ensemblr_core::EnvironmentId::from_uuid(uuid::Uuid::from_u128(2));
        let theirs: Vec<TrackerIssue> = long_backlog()
            .into_iter()
            .take(2)
            .enumerate()
            .map(|(n, issue)| TrackerIssue {
                assignee: (n == 0).then(|| ensemblr_core::integrations::Person {
                    id: "user-studio".to_owned(),
                    name: "Ada".to_owned(),
                }),
                viewer: Some("user-studio".to_owned()),
                takers: vec![project_id(101)],
                ..issue
            })
            .collect();
        let app = cx.new(|_| AppState::two_environments().with_backlog_in(studio, theirs));
        let (picker, cx) =
            cx.add_window_view(|window, cx| IssuePicker::new(app.clone(), None, window, cx));
        cx.update(|_, cx| {
            picker.update(cx, |picker, cx| {
                picker.retarget(project_id(101), cx);
                picker.assignee = AssigneeFilter::Me;
                assert_eq!(picker.rows(cx).len(), 1);
            });
        });
    }

    /// A picker opened on 101 while Project 1's computer is away keeps its
    /// name and its check once that computer connects.
    #[gpui::test]
    fn a_picker_keeps_its_repository_when_an_earlier_clone_connects(cx: &mut TestAppContext) {
        use ensemblr_client::WorkspacesEvent;
        use gpui::AppContext as _;

        use crate::state::app::{AppState, Feed};

        cx.update(|cx| {
            gpui_component::init(cx);
            ensemblr_ui::theme::init(cx);
        });
        let app = cx.new(|_| AppState::two_environments());
        app.update(cx, |app, _| {
            app.fold(Feed::Event(WorkspacesEvent::Disconnected));
        });
        let (picker, cx) =
            cx.add_window_view(|window, cx| IssuePicker::new(app.clone(), None, window, cx));
        assert_eq!(
            picker.read_with(cx, |picker, _| picker.project),
            Some(project_id(101))
        );

        let mut mine = project(1, "r");
        mine.origin = Some("github.com/o/r".to_owned());
        app.update(cx, |app, _| {
            app.fold(Feed::Event(WorkspacesEvent::Resubscribed {
                projects: vec![mine],
                workspaces: Vec::new(),
                sessions: Vec::new(),
                harnesses: Vec::new(),
            }));
        });

        picker.read_with(cx, |picker, cx| {
            let app = picker.app.read(cx);
            let rows = super::super::repositories(app, None);
            let chosen = picker.chosen(&rows, app).map(|(id, _)| *id);
            assert_eq!(
                chosen,
                Some(project_id(1)),
                "the row of the shown repository"
            );
        });
    }

    /// Studio dropping out keeps its repository's name and the Machine
    /// picker on the button row.
    #[gpui::test]
    fn a_picker_whose_machine_drops_out_keeps_its_repository_name(cx: &mut TestAppContext) {
        use ensemblr_client::WorkspacesEvent;
        use gpui::AppContext as _;

        use crate::state::app::{AppState, Feed};
        use crate::state::environments::Slot;

        cx.update(|cx| {
            gpui_component::init(cx);
            ensemblr_ui::theme::init(cx);
        });
        let app = cx.new(|_| AppState::two_environments());
        let (picker, cx) =
            cx.add_window_view(|window, cx| IssuePicker::new(app.clone(), None, window, cx));
        cx.update(|_, cx| picker.update(cx, |picker, cx| picker.retarget(project_id(101), cx)));
        cx.update(|_, cx| {
            app.update(cx, |app, cx| {
                app.receive_from(
                    Slot::Other(0),
                    Feed::Event(WorkspacesEvent::Disconnected),
                    cx,
                );
            });
        });
        cx.run_until_parked();
        cx.update(|window, cx| window.draw(cx).clear(cx));
        picker.read_with(cx, |picker, cx| {
            let app = picker.app.read(cx);
            let rows = super::super::repositories(app, None);
            let chosen = picker.chosen(&rows, app);
            assert_eq!(chosen, None);
            assert_eq!(picker.project_label(chosen, app), "r");
        });
        assert!(cx.debug_bounds("issue-machine").is_some());
    }

    /// A list with no rows shows no count, which would claim zero issues
    /// before the Backlog is read.
    #[gpui::test]
    fn the_picker_counts_only_rows_it_lists(cx: &mut TestAppContext) {
        use gpui::AppContext as _;

        use crate::state::app::AppState;
        use crate::ui::create_from::testing::long_backlog;

        cx.update(|cx| {
            gpui_component::init(cx);
            ensemblr_ui::theme::init(cx);
        });
        let own = ensemblr_core::EnvironmentId::from_uuid(uuid::Uuid::from_u128(1));
        for (issues, counted) in [(Vec::new(), false), (long_backlog(), true)] {
            let app = cx.new(|_| AppState::two_environments().with_backlog_in(own, issues));
            let (_, window) =
                cx.add_window_view(|window, cx| IssuePicker::new(app.clone(), None, window, cx));
            window.update(|window, cx| window.draw(cx).clear(cx));
            assert_eq!(window.debug_bounds("issue-count").is_some(), counted);
        }
    }

    /// A picker on Studio's clone lists Studio's Backlog, not this
    /// Machine's, which names this Machine's clones alone.
    #[gpui::test]
    fn a_picker_on_another_machines_clone_lists_that_machines_issues(cx: &mut TestAppContext) {
        use ensemblr_client::WorkspacesEvent;
        use gpui::AppContext as _;

        use crate::state::app::{AppState, Feed};
        use crate::ui::create_from::testing::{long_backlog, mixed_backlog};

        cx.update(|cx| {
            gpui_component::init(cx);
            ensemblr_ui::theme::init(cx);
        });
        let studio = ensemblr_core::EnvironmentId::from_uuid(uuid::Uuid::from_u128(2));
        let mine = ensemblr_core::EnvironmentId::from_uuid(uuid::Uuid::from_u128(1));
        let app = cx.new(|_| {
            AppState::two_environments()
                .with_backlog_in(mine, long_backlog())
                .with_backlog_in(studio, mixed_backlog(project_id(101), (7, 8)))
        });
        app.update(cx, |app, _| {
            app.fold(Feed::Event(WorkspacesEvent::Disconnected));
        });
        let (picker, cx) =
            cx.add_window_view(|window, cx| IssuePicker::new(app.clone(), None, window, cx));
        picker.read_with(cx, |picker, cx| {
            assert_eq!(picker.project, Some(project_id(101)));
            assert_eq!(picker.rows(cx).len(), 8);
        });
    }

    /// A picker whose first subscribe was refused asks again when it is
    /// opened again.
    #[gpui::test]
    fn a_picker_opened_again_retries_a_backlog_that_failed(cx: &mut TestAppContext) {
        use std::sync::atomic::{AtomicBool, Ordering};

        use ensemblr_client::{Client, WorkspacesEvent};
        use gpui::AppContext as _;

        use crate::state::app::{AppState, Feed};
        use crate::ui::create_from::testing::mixed_backlog;

        FakeDaemon::allow(cx);
        cx.update(|cx| {
            gpui_component::init(cx);
            ensemblr_ui::theme::init(cx);
        });
        let issues = serde_json::to_value(mixed_backlog(project_id(101), (7, 8))).unwrap();
        let refused = AtomicBool::new(false);
        let fake = FakeDaemon::start(move |request| match request["integrations"].as_str() {
            Some("subscribe_trackers") if !refused.swap(true, Ordering::Relaxed) => {
                json!({"err": {"code": "unsupported"}})
            }
            Some("subscribe_trackers") => {
                json!({"ok": {"type": "integrations", "integrations": "trackers", "issues": issues, "freshness": []}})
            }
            _ => done(),
        });
        let runtime = crate::runtime::start().expect("the runtime starts");
        let io = crate::runtime::Io::new(runtime.handle().clone());
        let client = runtime
            .block_on(Client::connect(fake.socket(), "picker tests"))
            .expect("the fake answers");
        let studio = ensemblr_core::EnvironmentId::from_uuid(uuid::Uuid::from_u128(2));
        let app = cx.new(|_| {
            AppState::two_environments()
                .with_io(&io)
                .with_environment_client(studio, client)
        });
        app.update(cx, |app, _| {
            app.fold(Feed::Event(WorkspacesEvent::Disconnected));
        });
        let open = |cx: &mut TestAppContext| {
            cx.add_window(|window, cx| IssuePicker::new(app.clone(), None, window, cx))
        };
        let _first = open(cx);
        crate::state::fake_daemon::wait_until(cx, |cx| {
            app.read_with(cx, |app, _| {
                app.backlog_for(project_id(101))
                    .is_some_and(|backlog| backlog.failed)
            })
        });
        let _second = open(cx);
        crate::state::fake_daemon::wait_until(cx, |cx| {
            app.read_with(cx, |app, _| {
                app.backlog_issues_for(project_id(101)).len() == 8
            })
        });
    }

    /// A Person of the repository picked before doesn't keep filtering the
    /// rows of a Machine whose Backlog doesn't hold them.
    #[gpui::test]
    fn a_person_missing_from_the_destinations_backlog_falls_back_to_anyone(
        cx: &mut TestAppContext,
    ) {
        use gpui::AppContext as _;

        use crate::model::trackers::AssigneeFilter;
        use crate::state::app::AppState;
        use crate::ui::create_from::testing::{long_backlog, mixed_backlog};

        cx.update(|cx| {
            gpui_component::init(cx);
            ensemblr_ui::theme::init(cx);
        });
        let studio = ensemblr_core::EnvironmentId::from_uuid(uuid::Uuid::from_u128(2));
        let mine = ensemblr_core::EnvironmentId::from_uuid(uuid::Uuid::from_u128(1));
        let app = cx.new(|_| {
            AppState::two_environments()
                .with_backlog_in(mine, long_backlog())
                .with_backlog_in(studio, mixed_backlog(project_id(101), (7, 8)))
        });
        let (picker, cx) =
            cx.add_window_view(|window, cx| IssuePicker::new(app.clone(), None, window, cx));
        picker.update(cx, |picker, cx| {
            picker.assignee = AssigneeFilter::Person("nobody-on-studio".to_owned());
            picker.project = Some(project_id(101));
            picker.keep_selection(cx);
            assert_eq!(picker.assignee, AssigneeFilter::Anyone);
            assert_eq!(picker.rows(cx).len(), 8);
        });
    }
}
