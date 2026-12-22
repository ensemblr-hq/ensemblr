//! New Workspace's Issues tab: repository first, then an independently
//! filtered list of Tracker issues that repository takes.

use ensemblr_core::integrations::{TrackerIssue, TrackerKey};
use ensemblr_core::{EnvironmentId, ProjectId, WorkspaceId};
use ensemblr_ui::focus::{ArrowKeys as _, Reach as _};
use ensemblr_ui::language::FollowsLanguage as _;
use ensemblr_ui::menu::{Menu, Row};
use ensemblr_ui::parts::PrimaryAction as _;
use ensemblr_ui::parts::{Dense as _, MenuCaret as _};
use ensemblr_ui::tooltip::Tipped as _;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::base::actions::Confirm;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, AnyWindowHandle, App, AppContext as _, Context, Entity, InteractiveElement as _,
    IntoElement, ParentElement as _, Render, SharedString, StatefulInteractiveElement as _,
    Styled as _, Subscription, Window, div, px,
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
use crate::model::environment::At;
use crate::model::project;
use crate::model::trackers::{self, AssigneeFilter, Standing};
use crate::state::app::AppState;
use crate::strings::create_from as lists;
use crate::strings::integrations::trackers as words;
use crate::ui::avatar::project_avatar;
use crate::ui::create_from::{
    AVATAR, Columns, Note, Own, clone_then_make, close_on_made, columns, creating, empty_view,
    enter_mark, held_back, issue_glyph, issue_tag, make, nothing_waiting, widest,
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
    /// The Machine the user picked for the Workspace; `None` while the
    /// picker's own clone decides.
    machine: Option<EnvironmentId>,
    /// The Environment of the clone the picker opened on, preferred when
    /// another repository is chosen; `None` when it opened on none.
    opened_on: Option<EnvironmentId>,
    /// The rows as they were when Create was pressed, while the Workspace is
    /// on its way: nothing else is made or filtered until it shows, and then
    /// the picker closes.
    making: Option<Vec<TrackerIssue>>,
    /// The Machine the repository is being cloned to before the Workspace
    /// is made.
    cloning: Option<EnvironmentId>,
    /// The issue whose Workspace couldn't be made, and why.
    failed: Option<(TrackerKey, String)>,
    /// The list moved to another copy by itself, so the issue picked stays the
    /// one Enter acts on until the user picks or narrows again.
    held: bool,
    /// The window the picker is in, for a failure no row is left to hold.
    window: AnyWindowHandle,
    /// The dialog the picker is in.
    own: Own,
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
                this.held = false;
                this.keep_selection(cx);
                cx.notify();
            }
        });
        let project = super::default_repository(app.read(cx), selected.as_ref());
        if let Some(project) = project {
            crate::state::trackers::retry_backlog_of(&app, project, cx);
        }
        let opened_on = project.map(|project| app.read(cx).project_key(project).env);
        let app_changed = cx.observe(&app, |this, _, cx| {
            this.follow_listing(cx);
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
            machine: None,
            opened_on,
            making: None,
            cloning: None,
            failed: None,
            held: false,
            window: window.window_handle(),
            own: Own::default(),
            _changed: changed,
            _app_changed: app_changed,
        };
        picker.keep_selection(cx);
        picker
    }

    /// Selects the first visible row in `cx` when the selection is empty or
    /// not among the visible rows, so Enter in the search always has a target.
    /// After the list moved by itself the issue picked stays picked. Does
    /// nothing while a Workspace is being made.
    fn keep_selection(&mut self, cx: &mut App) {
        if self.making.is_some() {
            return;
        }
        self.forget_missing_person(cx);
        let rows = self.rows(cx);
        if (!self.held || self.selected.is_none())
            && trackers::visible_selection(&rows, self.selected.as_ref()).is_none()
        {
            self.selected = rows.first().map(|issue| issue.key.clone());
        }
        if self.held {
            self.say_lost_failure(cx);
        }
    }

    /// Says the failure shown in a toast, and drops it, once the Backlog of
    /// the shown repository in `cx` holds no row for it. A list that moved by
    /// itself says nothing until it has been read, and a search or a filter
    /// that hides the row is no reason.
    fn say_lost_failure(&mut self, cx: &mut App) {
        let (Some((key, _)), Some(project)) = (&self.failed, self.project) else {
            return;
        };
        let app = self.app.read(cx);
        if self.held && app.backlog_standing(project) != Standing::Ready {
            return;
        }
        let issues = app.backlog_issues_for(project);
        let listed = trackers::picker(issues, project, "", &AssigneeFilter::Anyone)
            .into_iter()
            .any(|index| issues.get(index).is_some_and(|issue| issue.key == *key));
        if listed {
            return;
        }
        if let Some((_, why)) = self.failed.take() {
            crate::state::toast::error(self.window, why, cx);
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

    /// Shows the selected issue's Workspace on `machine` failed with `why`,
    /// for the scenes.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(super) fn show_failed(
        &mut self,
        machine: EnvironmentId,
        why: String,
        cx: &mut Context<'_, Self>,
    ) {
        self.choose_machine(machine, cx);
        self.failed = self.selected.clone().map(|key| (key, why));
        cx.notify();
    }

    /// Shows a Workspace of the selected issue waiting for the clone to
    /// `machine`, for the scenes.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(super) fn show_cloning(&mut self, machine: EnvironmentId, cx: &mut Context<'_, Self>) {
        self.choose_machine(machine, cx);
        self.making = Some(self.rows(cx));
        self.cloning = Some(machine);
        cx.notify();
    }

    /// Creates from the selected visible row when the search field handles Enter.
    fn on_enter(&mut self, _: &Enter, window: &mut Window, cx: &mut Context<'_, Self>) {
        cx.stop_propagation();
        self.create(window, cx);
    }

    /// Returns the issues visible under the current repository, search, and
    /// assignee filters, or those held while a Workspace is being made.
    fn rows(&self, cx: &App) -> Vec<TrackerIssue> {
        if let Some(held) = &self.making {
            return held.clone();
        }
        let Some(project) = self.project else {
            return Vec::new();
        };
        let issues = self.app.read(cx).backlog_issues_for(project);
        trackers::picker(issues, project, &self.text, &self.assignee)
            .into_iter()
            .filter_map(|index| issues.get(index).cloned())
            .collect()
    }

    /// Who the Assignee menu offers: the people of the shown repository's
    /// Backlog in `cx`, or, while a Workspace is made, of the rows held, so
    /// the filter keeps the name it had.
    fn people(&self, cx: &App) -> Vec<ensemblr_core::integrations::Person> {
        let listed = match &self.making {
            Some(held) => held.as_slice(),
            None => self.project.map_or(&[][..], |project| {
                self.app.read(cx).backlog_issues_for(project)
            }),
        };
        trackers::assignees(listed)
    }

    /// Once the Machine that listed the picker's clone has dropped out,
    /// lists a connected copy, so long as a Machine is picked and nothing is
    /// being made. The destination stays, and so do the issue picked and a
    /// failure shown.
    fn follow_listing(&mut self, cx: &mut Context<'_, Self>) {
        let Some(machine) = self.machine.filter(|_| self.making.is_none()) else {
            return;
        };
        let app = self.app.read(cx);
        if let Some(listing) = self
            .project
            .and_then(|project| app.listing_after_drop(project, machine))
        {
            let failed = self.failed.take();
            let selected = self.selected.take();
            self.retarget(listing, cx);
            self.failed = failed;
            self.selected = selected;
            self.held = true;
            self.keep_selection(cx);
        }
    }

    /// Makes a Workspace from the selected visible row on the destination
    /// Machine, cloning the repository there first when it has none. The
    /// picker in `window` stays open until it is made, and says in place why
    /// it wasn't. Does nothing while one is on its way.
    fn create(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let rows = self.rows(cx);
        let (false, Some(project), Some(issue)) = (
            self.making.is_some(),
            self.project,
            trackers::visible_selection(&rows, self.selected.as_ref()),
        ) else {
            return;
        };
        let (issue, key) = (issue.clone(), issue.key.clone());
        let destination = self.destination(project, self.app.read(cx));
        let handle = window.window_handle();
        let id = WorkspaceId::from_uuid(uuid::Uuid::now_v7());
        let source = Err(Box::new(issue));
        let own = self.own.clone();
        let made = if let Some(there) = self.app.read(cx).clone_on(project, destination) {
            let at = At::new(destination, there);
            make(&self.app, (source, None), (at, id), handle, cx)
        } else {
            self.cloning = Some(destination);
            clone_then_make(
                &self.app,
                source,
                (project, destination, id),
                (handle, own.clone()),
                |this: &mut Self| this.cloning = None,
                cx,
            )
        };
        self.making = Some(rows);
        self.failed = None;
        cx.notify();
        close_on_made(
            made,
            (handle, own),
            move |this: &mut Self, why, cx| {
                this.making = None;
                this.cloning = None;
                this.failed = Some((key, why));
                this.follow_listing(cx);
                this.keep_selection(cx);
                this.say_lost_failure(cx);
            },
            cx,
        );
    }

    /// The Environment that makes a Workspace of `project`: the one picked,
    /// else the one that holds the clone, as `app` says.
    fn destination(&self, project: ProjectId, app: &AppState) -> EnvironmentId {
        self.machine.unwrap_or_else(|| app.project_key(project).env)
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
        let busy = self.making.is_some();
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
                let shown = (selected.as_ref() == Some(&key), multiple, busy);
                issue_row(&issue, widest.clone(), shown, cx)
                    .on_click(move |event, window, cx| {
                        let key = key.clone();
                        let _gone = this.update(cx, |this, cx| {
                            if this.making.is_some() {
                                return;
                            }
                            this.held = false;
                            this.selected = Some(key);
                            cx.notify();
                            if super::confirms(event) {
                                this.create(window, cx);
                            }
                        });
                    })
                    .on_action(move |_: &Confirm, window, cx| {
                        let _gone = confirm.update(cx, |picker, cx| {
                            if picker.making.is_some() {
                                return;
                            }
                            picker.held = false;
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
    /// keeps its clone. The Machine picked stays while it can take it.
    fn choose_repository(&mut self, project: ProjectId, cx: &mut Context<'_, Self>) {
        let app = self.app.read(cx);
        let shown = self.project.is_some_and(|shown| {
            project::merge(app.project_stores())
                .iter()
                .any(|held| held.holds(shown) && held.holds(project))
        });
        if shown || self.making.is_some() {
            return;
        }
        let default = self
            .opened_on
            .unwrap_or_else(|| app.project_key(project).env);
        let (listing, machine) = app.listing_for(project, self.machine, default);
        self.machine = machine;
        self.retarget(listing, cx);
    }

    /// Makes the Workspace on `env`, from `cx`. With a clone there the list
    /// follows it; without one it stays as it is, unless the Machine that
    /// listed it has dropped out, and Create clones first. Does nothing while
    /// a Workspace is being made.
    fn choose_machine(&mut self, env: EnvironmentId, cx: &mut Context<'_, Self>) {
        if self.making.is_some() {
            return;
        }
        self.machine = Some(env);
        self.failed = None;
        self.held = false;
        let listed = self.project;
        let app = self.app.read(cx);
        let listing = listed.and_then(|project| {
            app.clone_on(project, env)
                .or_else(|| app.connected_copy(project))
        });
        match listing {
            Some(clone) if Some(clone) != listed => self.retarget(clone, cx),
            _ => cx.notify(),
        }
    }

    /// Shows the clone `project` in `cx`, following its Backlog, and again
    /// if that had failed.
    fn retarget(&mut self, project: ProjectId, cx: &mut Context<'_, Self>) {
        self.project = Some(project);
        self.failed = None;
        self.held = false;
        crate::state::trackers::retry_backlog_of(&self.app.clone(), project, cx);
        self.keep_selection(cx);
        cx.notify();
    }

    /// Builds the picker of the Machine that makes the Workspace in `cx`,
    /// `None` while the app has only one. It is off while one is made.
    fn machine_picker(&self, cx: &Context<'_, Self>) -> Option<AnyElement> {
        let picker = cx.entity().downgrade();
        let (app, project) = (self.app.read(cx), self.project?);
        Some(crate::ui::environments::picker::for_new(
            "issue-machine",
            app.machines(project, self.destination(project, app))?,
            (self.making.is_some(), |button| button.outline()),
            move |env, cx| {
                let _gone = picker.update(cx, |picker, cx| picker.choose_machine(env, cx));
            },
        ))
    }

    /// Builds the repository menu for `projects` with `label` and `avatar` on
    /// its button.
    /// The checked item is `current`, it is off while `making`, and `cx`
    /// routes selection to the picker.
    fn project_button(
        projects: Vec<(ProjectId, SharedString)>,
        (label, avatar): (SharedString, Option<AnyElement>),
        (current, making): (Option<ProjectId>, bool),
        cx: &mut Context<'_, Self>,
    ) -> AnyElement {
        let picker = cx.entity().downgrade();
        Button::new("issue-project")
            .outline()
            .dense()
            .child(h_flex().gap_2().children(avatar).child(label))
            .disabled(projects.is_empty() || making)
            .tip(crate::strings::create_from::REPOSITORY_TIP)
            .menu_caret(projects.is_empty() || making)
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
        (current, making): (AssigneeFilter, bool),
        cx: &mut Context<'_, Self>,
    ) -> AnyElement {
        let picker = cx.entity().downgrade();
        Button::new("issue-assignee")
            .outline()
            .dense()
            .label(label)
            .disabled(making)
            .menu_caret(making)
            .dropdown_menu(move |menu, window, cx| {
                let item = |label: SharedString, filter: AssigneeFilter| {
                    let picker = picker.clone();
                    Row::new(label)
                        .checked(current == filter)
                        .on_click(move |_, _, cx| {
                            let filter = filter.clone();
                            let _gone = picker.update(cx, |picker, cx| {
                                picker.assignee = filter;
                                picker.held = false;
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
    let own = view.read(cx).own.clone();
    let closing = own.clone();
    ensemblr_ui::dialog::open(
        ensemblr_ui::dialog::Kind::Confirm,
        ensemblr_ui::dialog::Size::Large,
        window,
        cx,
        move |dialog, _, _| {
            let closing = closing.clone();
            (
                words::PICKER_TITLE.into(),
                dialog
                    .child(shown.clone())
                    .on_close(move |_, _, _| closing.dismiss()),
            )
        },
    );
    own.hold_newest();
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
        let assignees = self.people(cx);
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
        let can_create = self.making.is_none()
            && trackers::visible_selection(&rows, self.selected.as_ref()).is_some();
        let list = self.issue_list(rows, note, cx);
        let machine_picker = self.machine_picker(cx);
        let chosen = chosen.map(|(id, _)| id);
        let tinted = chosen.or(self.project).map(|project| {
            let copy = self.app.read(cx).connected_copy(project);
            copy.unwrap_or(project)
        });
        let avatar =
            tinted.map(|project| project_avatar(&self.app.clone(), project, px(AVATAR), cx));
        let project_button = Self::project_button(
            projects,
            (project_name, avatar),
            (chosen, self.making.is_some()),
            cx,
        );
        let assignee_button = Self::assignee_button(
            assignees,
            assignee_name,
            (self.assignee.clone(), self.making.is_some()),
            cx,
        );
        v_flex()
            .w_full()
            .gap_3()
            .capture_action(cx.listener(Self::on_enter))
            .child(
                h_flex()
                    .gap_2()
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
            .child(
                Input::new(&self.search)
                    .disabled(self.making.is_some())
                    .prefix(Icon::new(IconName::Search).small()),
            )
            .child(list)
            .child(self.footer(can_create, cx))
    }
}

impl IssuePicker {
    /// The footer's status: the clone being waited for, or why the selected
    /// issue's Workspace couldn't be made. `cx` supplies the Machine's name
    /// and the theme.
    fn status_line(&self, cx: &App) -> gpui::Div {
        let line = h_flex().flex_1().min_w_0().gap_2().text_small();
        if let Some(env) = self.cloning {
            let machine = self.app.read(cx).machine_name(env);
            return line
                .debug_selector(|| "issue-cloning".to_owned())
                .text_color(cx.theme().muted_foreground)
                .child(
                    div()
                        .min_w_0()
                        .child(crate::strings::picker::cloning(&machine)),
                );
        }
        match self
            .failed
            .as_ref()
            .filter(|(key, _)| Some(key) == self.selected.as_ref())
        {
            Some((_, why)) => line
                .debug_selector(|| "issue-failed".to_owned())
                .text_color(cx.theme().danger)
                .child(div().min_w_0().child(SharedString::from(why.clone()))),
            None => line,
        }
    }

    /// The foot: the status line, Cancel and Create, which takes the press
    /// only while `can_create`. `cx` wires both buttons.
    fn footer(&self, can_create: bool, cx: &mut Context<'_, Self>) -> gpui::Div {
        h_flex()
            .gap_2()
            .child(self.status_line(cx))
            .child(
                Button::new("issue-cancel")
                    .debug_selector(|| "issue-cancel".to_owned())
                    .ghost()
                    .dense()
                    .label(words::PICKER_CANCEL)
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.own.dismiss();
                        window.close_dialog(cx);
                    })),
            )
            .child(if self.making.is_some() {
                creating("issue-create")
            } else {
                Button::new("issue-create")
                    .primary_action(can_create, cx)
                    .dense()
                    .label(lists::CREATE)
                    .when(can_create, |button| button.child(enter_mark()))
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.create(window, cx);
                    }))
                    .into_any_element()
            })
    }
}

/// The row of `issue` as Create from… draws it, ending in its assignee's
/// name. `widest` is the list's longest identifier, and `(selected,
/// multiple, busy)` says whether the row is selected, whether several
/// organizations are in play, which is when the organization shows, and
/// whether a Workspace is being made.
fn issue_row(
    issue: &TrackerIssue,
    widest: Option<SharedString>,
    (selected, multiple, busy): (bool, bool, bool),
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
    columns(id, contents, (selected, busy), None, cx).when_some(assignee, |row, name| {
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
mod tests;
