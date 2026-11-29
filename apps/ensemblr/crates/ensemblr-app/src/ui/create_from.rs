//! Create from… (0.2's guide 05), from a Project header's menu or ⌘⇧N: one
//! search over the Project's open pull requests, its branches or the
//! issues it takes, a tab each, with the Project's picker at the right.
//! The selected row's buttons say what Enter does: Create, or Continue or
//! Open with New branch beside it. What a row does is
//! `model::create_from`'s; this only shows it.

use ensemblr_ui::state::Fill;
use ensemblr_ui::type_ramp::TypeRamp as _;
use std::rc::Rc;

use ensemblr_client::{BranchInfo, ClientError, PullRequestInfo};
use ensemblr_core::integrations::{IssueSource, TrackerIssue};
use ensemblr_core::{ProjectId, WorkspaceId};
use ensemblr_ui::menu::{Menu, Row};
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::refresh::Refresh;
use ensemblr_ui::tooltip::Tipped as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, AppContext as _, Context, Entity, FontWeight, InteractiveElement as _,
    IntoElement, ParentElement as _, Render, ScrollStrategy, SharedString,
    StatefulInteractiveElement as _, Styled as _, Subscription, UniformListScrollHandle, Window,
    div, px, uniform_list,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::input::{Enter, Input, InputEvent, InputState, MoveDown, MoveUp};
use gpui_component::menu::DropdownMenu as _;
use gpui_component::{
    ActiveTheme as _, Disableable as _, Icon, IconName, Selectable as _, Sizable as _,
    WindowExt as _, h_flex, v_flex,
};

use crate::model::View;
use crate::model::create_from::{self, Pick, Tab};
use crate::model::trackers::{self, AssigneeFilter};
use crate::state::app::AppState;
use crate::strings::{create_from as words, failures};
use crate::ui::avatar::project_avatar;
use crate::ui::projects::Loaded;

/// The dialog's padding, which the rule under the tabs crosses: the
/// shell's.
const PADDING: f32 = ensemblr_ui::dialog::PADDING;

/// A row's height.
const ROW: f32 = ensemblr_ui::space::rows::TWO_LINE;

/// The most rows the list shows at once, each whole.
const VISIBLE: usize = 7;

/// The list's frame, for the layout tests.
const LIST: &str = "create-from-list";

/// The search field, for the layout tests.
const SEARCH: &str = "create-from-search";

/// The avatar in the Project's picker.
const AVATAR: f32 = 18.;

/// What a row does when picked.
#[derive(Debug, Clone)]
enum Act {
    /// A branch's or a pull request's.
    Source(Pick),
    /// An issue's: a new Workspace for it.
    Issue(Box<TrackerIssue>),
}

/// One row, as it shows.
#[derive(Clone)]
struct Line {
    /// What it stands for, kept while the rows are worked out again: its
    /// kind and number or name.
    key: SharedString,
    /// Its glyph.
    glyph: Icon,
    /// Its number or identifier, in the code face.
    lead: Option<SharedString>,
    /// Its title or name.
    title: SharedString,
    /// What follows at its end: the author, a pill's words, the project.
    tag: Option<SharedString>,
    /// What picking it does.
    act: Act,
}

/// Create from…'s view.
pub(crate) struct CreateFrom {
    app: Entity<AppState>,
    project: ProjectId,
    tab: Tab,
    search: Entity<InputState>,
    text: String,
    branches: Loaded<Vec<BranchInfo>>,
    pulls: Loaded<Vec<PullRequestInfo>>,
    rows: Rc<[Line]>,
    /// The store's and the Backlog's revisions the rows were made at.
    made_at: (u64, u64),
    selected: usize,
    scroll: UniformListScrollHandle,
    /// The chosen row's Workspace on its way: the row's key and the id
    /// picked for it. Nothing else is made until it shows, then the
    /// dialog closes.
    creating: Option<(SharedString, WorkspaceId)>,
    /// The row whose Workspace couldn't be made, and why: said on the row,
    /// whose button tries again.
    failed: Option<(SharedString, String)>,
    _subscriptions: [Subscription; 3],
}

/// Opens Create from… on `project`'s pull requests, and answers its view.
pub(crate) fn open(
    app: &Entity<AppState>,
    project: ProjectId,
    window: &mut Window,
    cx: &mut App,
) -> Entity<CreateFrom> {
    let view = open_search(
        ensemblr_ui::dialog::Size::Large,
        |view: &CreateFrom| view.search.clone(),
        window,
        cx,
        |window, cx| CreateFrom::new(app.clone(), project, window, cx),
    );
    // Every opening reads Linear's and GitHub's issues again, so the list is
    // never a stale one; what is cached shows meanwhile. Deferred: the
    // caller may hold the app.
    let app = app.clone();
    window.defer(cx, move |window, cx| {
        crate::state::trackers::refresh(&app, Some(window.window_handle()), cx);
    });
    view
}

/// Opens the view `build` makes in a search dialog of `size`, and the
/// field `search` names in it takes focus.
pub(crate) fn open_search<V: Render>(
    size: ensemblr_ui::dialog::Size,
    search: impl FnOnce(&V) -> Entity<InputState>,
    window: &mut Window,
    cx: &mut App,
    build: impl FnOnce(&mut Window, &mut Context<'_, V>) -> V,
) -> Entity<V> {
    let view = cx.new(|cx| build(window, cx));
    let search = search(view.read(cx));
    let shown = view.clone();
    // A search over results: its field says what it is, Esc closes it.
    ensemblr_ui::dialog::open(
        ensemblr_ui::dialog::Kind::Search,
        size,
        window,
        cx,
        // The list runs to the dialog's foot, its own inset the foot's.
        move |dialog, _, _| {
            (
                SharedString::default(),
                ensemblr_ui::dialog::at_foot(dialog).child(shown.clone()),
            )
        },
    );
    // The dialog takes focus as it opens, and a menu it came from gives it
    // back to what it interrupted as it closes, after this step: the
    // search takes it once both are done.
    window.defer(cx, move |window, cx| {
        search.update(cx, |search, cx| search.focus(window, cx));
    });
    view
}

/// Moves `selected` `by` rows through a list of `count`, wrapping at
/// either end, and scrolls the row into view; an empty list stays put.
pub(crate) fn step_through(
    selected: &mut usize,
    by: isize,
    count: usize,
    scroll: &UniformListScrollHandle,
) {
    if count == 0 {
        return;
    }
    *selected = (selected.cast_signed() + by)
        .rem_euclid(count.cast_signed())
        .cast_unsigned();
    scroll.scroll_to_item(*selected, ScrollStrategy::Nearest);
}

impl CreateFrom {
    fn new(
        app: Entity<AppState>,
        project: ProjectId,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        // A Project not on GitHub has no pull requests to start from.
        let tab = if on_github(&app, project, cx) {
            Tab::default()
        } else {
            Tab::Branches
        };
        let search = cx.new(|cx| InputState::new(window, cx).placeholder(words::search(tab)));
        let typed = cx.subscribe(&search, |this, search, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                search.read(cx).value().trim().clone_into(&mut this.text);
                this.refilter(true, cx);
            }
        });
        let language = ensemblr_ui::language::observe_in(window, cx, |this, window, cx| {
            let tab = this.tab;
            this.search.update(cx, |search, cx| {
                search.set_placeholder(words::search(tab), window, cx);
            });
        });
        // The issues and which Workspace has which branch follow the app.
        let followed = cx.observe(&app, |this, _, cx| {
            if revisions(&this.app, cx) == this.made_at {
                // The Backlog's refresh starting or ending changes the bar.
                cx.notify();
            } else {
                this.refilter(false, cx);
            }
        });
        let mut dialog = Self {
            app,
            project,
            tab,
            search,
            text: String::new(),
            branches: Loaded::Loading,
            pulls: Loaded::Loading,
            rows: Rc::from(Vec::new()),
            made_at: (0, 0),
            selected: 0,
            scroll: UniformListScrollHandle::new(),
            creating: None,
            failed: None,
            _subscriptions: [typed, followed, language],
        };
        dialog.load(cx);
        dialog
    }

    /// Asks the daemon for the Project's branches and pull requests.
    fn load(&mut self, cx: &mut Context<'_, Self>) {
        self.branches = Loaded::Loading;
        self.pulls = Loaded::Loading;
        self.refilter(true, cx);
        let app = self.app.read(cx);
        // The clone's own Environment lists its branches and pull requests.
        let env = app.project_key(self.project).env;
        let (Some(client), Some(io)) = (app.client_for(env).cloned(), app.io().cloned()) else {
            let why = failures::of(&ClientError::Disconnected);
            self.branches = Loaded::Failed(why.clone());
            self.pulls = Loaded::Failed(why);
            cx.notify();
            return;
        };
        let project = self.project;
        let github = on_github(&self.app, project, cx);
        let branches = io.run({
            let client = client.clone();
            async move { client.list_branches(project).await }
        });
        if github {
            self.load_pulls(&io, client, cx);
        } else {
            self.pulls = Loaded::Failed(words::NOT_ON_GITHUB.to_string());
        }
        cx.spawn(async move |this, cx| {
            let answer = branches.await.unwrap_or(Err(ClientError::Disconnected));
            let _gone = this.update(cx, |this, cx| {
                if this.project == project {
                    this.branches = loaded(answer);
                    this.refilter(false, cx);
                }
            });
        })
        .detach();
    }

    /// Asks the daemon for the Project's open pull requests, through `gh`.
    fn load_pulls(
        &self,
        io: &crate::runtime::Io,
        client: ensemblr_client::Client,
        cx: &mut Context<'_, Self>,
    ) {
        let project = self.project;
        let pulls = io.run(async move {
            client
                .list_pull_requests(project, false, String::new())
                .await
        });
        cx.spawn(async move |this, cx| {
            let answer = pulls.await.unwrap_or(Err(ClientError::Disconnected));
            let _gone = this.update(cx, |this, cx| {
                if this.project == project {
                    this.pulls = loaded(answer);
                    this.refilter(false, cx);
                }
            });
        })
        .detach();
    }

    /// Works the rows out again; `reset` puts the selection on the first.
    fn refilter(&mut self, reset: bool, cx: &mut Context<'_, Self>) {
        self.made_at = revisions(&self.app, cx);
        let rows = self.lines(cx);
        self.selected = if reset {
            0
        } else {
            self.selected.min(rows.len().saturating_sub(1))
        };
        if reset {
            self.scroll.scroll_to_item(0, ScrollStrategy::Top);
        }
        self.rows = Rc::from(rows);
        cx.notify();
    }

    /// The tab's rows that match what was typed.
    fn lines(&self, cx: &App) -> Vec<Line> {
        let app = self.app.read(cx);
        let (store, project) = (app.store(), self.project);
        match self.tab {
            Tab::PullRequests => ready(&self.pulls)
                .map(|pulls| {
                    create_from::pulls(pulls, &self.text)
                        .into_iter()
                        .filter_map(|at| pulls.get(at))
                        .map(|pull| Line {
                            key: format!("pull-{}", pull.number).into(),
                            glyph: Icon::default().path("icons/git-pull-request.svg"),
                            lead: Some(format!("#{}", pull.number).into()),
                            title: pull.title.clone().into(),
                            tag: Some(if pull.draft {
                                words::author_draft(&pull.author).into()
                            } else {
                                pull.author.clone().into()
                            }),
                            act: Act::Source(create_from::pull_pick(store, project, pull)),
                        })
                        .collect()
                })
                .unwrap_or_default(),
            Tab::Branches => ready(&self.branches)
                .map(|branches| {
                    create_from::branches(branches, &self.text)
                        .into_iter()
                        .filter_map(|at| branches.get(at))
                        .map(|branch| Line {
                            key: format!("branch-{}", branch.name).into(),
                            glyph: Icon::default().path("icons/git-branch.svg"),
                            lead: None,
                            title: branch.name.clone().into(),
                            tag: (!branch.local).then(|| words::REMOTE.into()),
                            act: Act::Source(create_from::branch_pick(store, project, branch)),
                        })
                        .collect()
                })
                .unwrap_or_default(),
            Tab::Issues => {
                let issues = app.trackers.backlog.issues();
                trackers::picker(issues, project, &self.text, &AssigneeFilter::Anyone, &[])
                    .into_iter()
                    .filter_map(|at| issues.get(at))
                    .map(|issue| Line {
                        key: format!("issue-{}", issue.identifier).into(),
                        glyph: if issue.key.source() == IssueSource::Github {
                            Icon::new(IconName::Github)
                        } else {
                            Icon::default().path("icons/linear.svg")
                        },
                        lead: Some(format!("[{}]", issue.identifier).into()),
                        title: issue.title.clone().into(),
                        tag: issue.project_name.clone().map(Into::into),
                        act: Act::Issue(Box::new(issue.clone())),
                    })
                    .collect()
            }
        }
    }

    /// Takes the Project's lists, as a scene gives them, and shows `tab`
    /// with row `selected` picked.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) fn receive(
        &mut self,
        tab: Tab,
        (branches, pulls): (Vec<BranchInfo>, Vec<PullRequestInfo>),
        selected: usize,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        self.branches = Loaded::Ready(branches);
        self.pulls = Loaded::Ready(pulls);
        self.show_tab(tab, window, cx);
        self.refilter(true, cx);
        self.selected = selected;
    }

    /// Shows the selected row's Workspace on its way, or, with `failed`,
    /// why it wasn't made, for the scenes.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) fn show_made(&mut self, failed: Option<&str>, cx: &mut Context<'_, Self>) {
        let Some(key) = self.rows.get(self.selected).map(|line| line.key.clone()) else {
            return;
        };
        match failed {
            None => {
                let id = WorkspaceId::from_uuid(uuid::Uuid::from_u128(0x99));
                self.creating = Some((key, id));
            }
            Some(why) => self.failed = Some((key, why.to_owned())),
        }
        cx.notify();
    }

    /// Shows `tab`, its search kept.
    fn show_tab(&mut self, tab: Tab, window: &mut Window, cx: &mut Context<'_, Self>) {
        if self.tab == tab {
            return;
        }
        self.tab = tab;
        self.search.update(cx, |search, cx| {
            search.set_placeholder(words::search(tab), window, cx);
            search.focus(window, cx);
        });
        self.refilter(true, cx);
    }

    /// Shows `project`'s sources instead.
    fn choose_project(&mut self, project: ProjectId, cx: &mut Context<'_, Self>) {
        // The same Project here is the clone on the Environment this
        // dialog is already working on, when it has one.
        let app = self.app.read(cx);
        let here = app.project_key(self.project).env;
        let project = crate::model::project::merge(app.project_stores())
            .into_iter()
            .find(|held| held.holds(project))
            .map_or(project, |held| {
                held.clone_in(here)
                    .map_or_else(|| held.rep(), |clone| clone.id)
            });
        if self.project != project && self.creating.is_none() {
            self.failed = None;
            self.project = project;
            self.load(cx);
        }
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
        self.act(self.selected, false, window, cx);
    }

    fn step(&mut self, by: isize, cx: &mut Context<'_, Self>) {
        step_through(&mut self.selected, by, self.rows.len(), &self.scroll);
        cx.notify();
    }

    /// Does what row `at` offers: its first button, or with `duplicate`
    /// New branch. Open closes at once; a new Workspace keeps the
    /// dialog with "Creating…" on the row until the Workspace shows, then
    /// closes with it selected, or says on the row why it wasn't made.
    /// Nothing else is made meanwhile.
    fn act(&mut self, at: usize, duplicate: bool, window: &mut Window, cx: &mut Context<'_, Self>) {
        let Some(line) = self.rows.get(at).cloned() else {
            return;
        };
        if self.creating.is_some() {
            return;
        }
        let (app, project) = (self.app.clone(), self.project);
        let handle = window.window_handle();
        let id = WorkspaceId::from_uuid(uuid::Uuid::now_v7());
        let made = match line.act {
            Act::Source(Pick::Fork) => return,
            Act::Source(Pick::Held { workspace, .. }) if !duplicate => {
                app.update(cx, |app, cx| {
                    app.select(workspace, cx);
                    app.show(View::Workspace, cx);
                });
                window.close_dialog(cx);
                return;
            }
            Act::Source(
                Pick::Held {
                    duplicate: source, ..
                }
                | Pick::New { source },
            ) => app.update(cx, |app, cx| {
                app.create_picked(project, (id, source), Some(handle), cx)
            }),
            Act::Source(Pick::Free { adopt, fresh }) => {
                let source = if duplicate { fresh } else { adopt };
                app.update(cx, |app, cx| {
                    app.create_picked(project, (id, source), Some(handle), cx)
                })
            }
            Act::Issue(issue) => {
                let made = crate::state::trackers::create_issue(
                    &app,
                    &issue,
                    (project, Some(id)),
                    Some(handle),
                    cx,
                );
                cx.spawn(async move |_, _| made.await.map(Some))
            }
        };
        self.creating = Some((line.key.clone(), id));
        self.failed = None;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let made = made.await;
            let shown = this.update(cx, |this, cx| {
                this.creating = None;
                match &made {
                    Ok(Some(_)) => {}
                    Ok(None) => this.failed = Some((line.key, words::ONE_AT_A_TIME.to_string())),
                    Err(error) => this.failed = Some((line.key, failures::of(error))),
                }
                cx.notify();
            });
            match (shown, made) {
                // Made and in the store: the dialog goes, the Workspace selected.
                (Ok(()), Ok(Some(_))) => {
                    let _closed = handle.update(cx, |_, window, cx| window.close_dialog(cx));
                }
                // The dialog was closed meanwhile: a toast says why instead.
                (Err(_), Err(error)) => cx.update(|cx| {
                    crate::state::toast::error(handle, failures::of(&error), cx);
                }),
                _ => {}
            }
        })
        .detach();
    }
}

/// What the dialog draws: its bar, its list and its status line.
impl CreateFrom {
    /// The tabs, then the Project's picker at the right.
    fn bar(&self, cx: &mut Context<'_, Self>) -> AnyElement {
        let tabs = Tab::ALL.map(|tab| {
            Button::new(SharedString::from(format!(
                "create-from-{}",
                words::tab(tab)
            )))
            .ghost()
            .dense()
            .label(words::tab(tab))
            .selected(self.tab == tab)
            .on_click(cx.listener(move |this, _, window, cx| this.show_tab(tab, window, cx)))
        });
        h_flex()
            .w_full()
            .gap_1()
            .children(tabs)
            .child(div().flex_1())
            .children(self.refresh_issues(cx))
            .child(self.project_picker(cx))
            .into_any_element()
    }

    /// The Issues tab's Refresh, whose icon turns while the issues are read
    /// again; the dialog's own opening starts that read.
    fn refresh_issues(&self, cx: &App) -> Option<AnyElement> {
        if self.tab != Tab::Issues {
            return None;
        }
        let app = self.app.clone();
        let refreshing = app.read(cx).trackers.backlog.refreshing;
        Some(
            Refresh::new("create-from-refresh", refreshing)
                .map(|button| {
                    button
                        .ghost()
                        .dense()
                        .tip(crate::strings::integrations::trackers::REFRESH)
                })
                .on_click(move |_, window, cx| {
                    crate::state::trackers::refresh(&app, Some(window.window_handle()), cx);
                })
                .into_any_element(),
        )
    }

    /// The Project's avatar and name, which opens a menu of every Project.
    fn project_picker(&self, cx: &mut Context<'_, Self>) -> AnyElement {
        let app = self.app.read(cx);
        // One entry for each Project, whichever Environments hold a clone.
        let projects: Vec<(ProjectId, SharedString)> =
            crate::model::project::merge(app.project_stores())
                .into_iter()
                .map(|project| (project.rep(), project.name.as_str().to_owned().into()))
                .collect();
        let chosen = crate::model::project::merge(app.project_stores())
            .into_iter()
            .find(|project| project.holds(self.project))
            .map_or(self.project, |project| project.rep());
        let name = app
            .store()
            .project(self.project)
            .map(|project| project.name.as_str().to_owned())
            .unwrap_or_default();
        let avatar = project_avatar(&self.app.clone(), self.project, px(AVATAR), cx);
        let (picker, chosen) = (cx.entity().downgrade(), chosen);
        Button::new("create-from-project")
            .ghost()
            .dense()
            .child(
                h_flex()
                    .gap_2()
                    .child(avatar)
                    .child(div().font_weight(FontWeight::MEDIUM).child(name))
                    .child(Icon::new(IconName::ChevronsUpDown).small()),
            )
            .dropdown_menu(move |menu, window, cx| {
                projects
                    .iter()
                    .fold(Menu::new(), |rows, (id, name)| {
                        let (id, picker) = (*id, picker.clone());
                        rows.row(Row::new(name.clone()).checked(id == chosen).on_click(
                            move |_, _, cx| {
                                let _gone =
                                    picker.update(cx, |picker, cx| picker.choose_project(id, cx));
                            },
                        ))
                    })
                    .build(menu, window, cx)
            })
            .into_any_element()
    }

    /// The rows, or one line saying why there are none.
    fn list(&self, cx: &mut Context<'_, Self>) -> AnyElement {
        let rows = Rc::clone(&self.rows);
        let count = rows.len();
        if count == 0 {
            return status(self.status(cx), cx);
        }
        let height = ensemblr_ui::dialog::list_height(count, ROW, VISIBLE);
        let selected = self.selected;
        let this = cx.entity().downgrade();
        let (creating, failed) = (
            self.creating.as_ref().map(|(key, _)| key.clone()),
            self.failed.clone(),
        );
        let list = uniform_list("create-from-rows", count, move |range, _, cx| {
            range
                .filter_map(|at| Some((at, rows.get(at)?)))
                .map(|(at, line)| {
                    let shown = Shown {
                        selected: at == selected,
                        creating: creating.as_ref().map(|key| *key == line.key),
                        failed: failed
                            .as_ref()
                            .filter(|(key, _)| *key == line.key)
                            .map(|(_, why)| why.as_str()),
                    };
                    row(at, line, &shown, &this, cx)
                })
                .collect()
        })
        .h(height)
        .track_scroll(&self.scroll);
        div()
            .relative()
            .child(list)
            .child(ensemblr_ui::scrollbars::pane_edge(&self.scroll))
            .into_any_element()
    }

    /// Why the list is empty: still loading, a failure, or nothing.
    fn status(&self, cx: &App) -> String {
        let waiting = match self.tab {
            Tab::PullRequests => waiting(&self.pulls),
            Tab::Branches => waiting(&self.branches),
            // The Backlog answers through its own feed; until it has, the
            // list is loading, not empty.
            Tab::Issues => {
                let app = self.app.read(cx);
                // A refresh under way may still add rows, so it isn't "nothing".
                let backlog = &app.trackers.backlog;
                (app.client().is_some() && (!backlog.loaded || backlog.refreshing))
                    .then(|| words::LOADING.to_string())
            }
        };
        let typed = !self.text.is_empty();
        // Like Pull requests, Issues says why a Project off GitHub lists none.
        if self.tab == Tab::Issues && !typed && !on_github(&self.app, self.project, cx) {
            return waiting.unwrap_or_else(|| words::NO_ISSUES_OFF_GITHUB.to_string());
        }
        waiting.unwrap_or_else(|| words::nothing(self.tab, typed).to_owned())
    }
}

impl Render for CreateFrom {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let bar = self.bar(cx);
        let list = self.list(cx);
        v_flex()
            .w_full()
            .gap_2()
            .capture_action(cx.listener(Self::on_up))
            .capture_action(cx.listener(Self::on_down))
            .capture_action(cx.listener(Self::on_enter))
            .child(
                div()
                    .debug_selector(|| SEARCH.to_owned())
                    .child(Input::new(&self.search).prefix(Icon::new(IconName::Search).small())),
            )
            .child(bar)
            .child(
                v_flex()
                    .child(div().h(px(1.)).mx(px(-PADDING)).bg(cx.theme().border))
                    .child(ensemblr_ui::dialog::list(list).debug_selector(|| LIST.to_owned())),
            )
    }
}

/// The store's and the Backlog's revisions: what the rows follow.
fn revisions(app: &Entity<AppState>, cx: &App) -> (u64, u64) {
    let app = app.read(cx);
    (app.store().revision(), app.trackers.backlog.revision())
}

/// Whether `project` has a GitHub remote, which pull requests need.
fn on_github(app: &Entity<AppState>, project: ProjectId, cx: &App) -> bool {
    app.read(cx)
        .store()
        .project(project)
        .is_some_and(|project| project.remote.is_some())
}

/// A list's answer, as the dialog keeps it.
fn loaded<T>(answer: Result<T, ClientError>) -> Loaded<T> {
    match answer {
        Ok(listed) => Loaded::Ready(listed),
        Err(error) => Loaded::Failed(failures::of(&error)),
    }
}

/// The list, once answered.
const fn ready<T>(loaded: &Loaded<T>) -> Option<&T> {
    match loaded {
        Loaded::Ready(listed) => Some(listed),
        Loaded::Loading | Loaded::Failed(_) => None,
    }
}

/// What the list says instead of rows while `loaded` has none: loading,
/// or why it failed.
fn waiting<T>(loaded: &Loaded<T>) -> Option<String> {
    match loaded {
        Loaded::Loading => Some(words::LOADING.to_string()),
        Loaded::Ready(_) => None,
        Loaded::Failed(why) => Some(why.clone()),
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

/// How a row shows besides its line.
struct Shown<'a> {
    /// The keyboard's row.
    selected: bool,
    /// While a Workspace is made: whether it is this row's.
    creating: Option<bool>,
    /// Why this row's Workspace couldn't be made.
    failed: Option<&'a str>,
}

/// Row `at`: its glyph, number, title and tag, and, selected, its buttons;
/// its Workspace on its way, "Creating…" whether selected or not; why it
/// couldn't be made under its title, with Try again.
fn row(
    at: usize,
    line: &Line,
    shown: &Shown<'_>,
    this: &gpui::WeakEntity<CreateFrom>,
    cx: &App,
) -> AnyElement {
    let selected = shown.selected;
    let muted = cx.theme().muted_foreground;
    let pick = this.clone();
    h_flex()
        .id(SharedString::from(format!("create-from-{at}")))
        .debug_selector(move || format!("create-from-row-{at}"))
        .w_full()
        .h(px(ROW))
        .gap_3()
        .px_3()
        .rounded(cx.theme().radius)
        .cursor_pointer()
        .when(selected, |row| row.bg(Fill::Selected.color(cx)))
        // The pointer's row a step lighter than the keyboard's, so only one
        // row ever reads as selected.
        .when(!selected, |row| {
            row.hover(|row| row.bg(Fill::Hover.color(cx)))
        })
        .on_click(move |event, window, cx| {
            let _gone = pick.update(cx, |this, cx| {
                this.selected = at;
                cx.notify();
                // A double click does what Enter does on the row.
                if event.click_count() >= 2 {
                    this.act(at, false, window, cx);
                }
            });
        })
        .child(line.glyph.clone().size(px(16.)).text_color(muted))
        .when_some(line.lead.clone(), |row, lead| {
            row.child(
                div()
                    .flex_none()
                    .font_family(cx.theme().mono_font_family.clone())
                    .text_small()
                    .text_color(muted)
                    .child(lead),
            )
        })
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .child(div().truncate().text_body().child(line.title.clone()))
                .when_some(shown.failed, |title, why| {
                    title.child(
                        div()
                            .debug_selector(move || format!("create-from-failed-{at}"))
                            .truncate()
                            .text_small()
                            .text_color(cx.theme().danger)
                            .child(SharedString::from(why.to_owned())),
                    )
                }),
        )
        .when_some(line.tag.clone(), |row, tag| {
            row.child(
                div()
                    .flex_none()
                    .max_w(px(160.))
                    .truncate()
                    .px_2()
                    .py_1()
                    .rounded_full()
                    .border_1()
                    .border_color(cx.theme().border)
                    .text_small()
                    .text_color(muted)
                    .child(tag),
            )
        })
        .map(|row| match shown.creating {
            Some(true) => row.child(creating()),
            Some(false) if selected => row.child(buttons(at, &line.act, (true, false), this, cx)),
            _ if selected => {
                let failed = shown.failed.is_some();
                row.child(buttons(at, &line.act, (false, failed), this, cx))
            }
            _ => row,
        })
        .into_any_element()
}

/// The chosen row's button while its Workspace is made: a spinner and
/// "Creating…", which takes no press.
fn creating() -> AnyElement {
    // Loading is as inert as disabled, and keeps the button's colours.
    Button::new("create-from-creating")
        .primary()
        .dense()
        .icon(Icon::default().path("icons/loader-circle.svg"))
        .loading(true)
        .label(words::CREATING)
        .into_any_element()
}

/// The selected row's buttons: what Enter does, with ↵ in it, and New
/// branch beside Open or Continue; none pressable while another row's
/// Workspace is made (`busy`), and Try again on a one-button row whose
/// Workspace couldn't be made (`failed`).
fn buttons(
    at: usize,
    act: &Act,
    (busy, failed): (bool, bool),
    this: &gpui::WeakEntity<CreateFrom>,
    cx: &App,
) -> AnyElement {
    let button = |id: &'static str, label: &'static str, enter: bool, duplicate: bool| {
        let this = this.clone();
        let one_button = matches!(act, Act::Source(Pick::New { .. }) | Act::Issue(_));
        let label = if failed && enter && one_button {
            words::TRY_AGAIN.get()
        } else {
            label
        };
        let button = Button::new(id)
            .dense()
            .label(label)
            .disabled(busy)
            .on_click(move |_, window, cx| {
                let _gone = this.update(cx, |this, cx| this.act(at, duplicate, window, cx));
            });
        if enter {
            button.primary().child(div().ml_1().opacity(0.6).child("↵"))
        } else {
            button.outline()
        }
    };
    let new_branch = || {
        button(
            "create-from-duplicate",
            words::NEW_BRANCH.get(),
            false,
            true,
        )
        .tip(words::NEW_BRANCH_TIP)
    };
    let row = h_flex().flex_none().gap_2();
    match act {
        Act::Source(Pick::Fork) => row
            .text_small()
            .text_color(cx.theme().muted_foreground)
            .child(words::FROM_A_FORK),
        Act::Source(Pick::Held { .. }) => row.child(new_branch()).child(button(
            "create-from-open",
            words::OPEN.get(),
            true,
            false,
        )),
        Act::Source(Pick::Free { .. }) => row.child(new_branch()).child(
            button("create-from-continue", words::CONTINUE.get(), true, false)
                .tip(words::CONTINUE_TIP),
        ),
        Act::Source(Pick::New { .. }) | Act::Issue(_) => row.child(button(
            "create-from-create",
            words::CREATE.get(),
            true,
            false,
        )),
    }
    .into_any_element()
}

#[cfg(any(test, feature = "ui-snapshots"))]
pub(crate) mod testing;

#[cfg(test)]
mod tests;
