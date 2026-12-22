//! Create from… (0.2's guide 05), from a Project header's menu or ⌘⇧N: one
//! search over the Project's open pull requests, its branches or the
//! issues it takes, a tab each, with the Project's picker at the right.
//! The selected row's buttons say what Enter does: Create, or Continue or
//! Open with New branch beside it. What a row does is
//! `model::create_from`'s; this only shows it.

use std::rc::Rc;

use ensemblr_client::{BranchInfo, ClientError, PullRequestInfo, SourceRequest};
use ensemblr_core::forge::Forge;
use ensemblr_core::integrations::{TrackerIssue, TrackerKey};
use ensemblr_core::{EnvironmentId, ProjectId, WorkspaceId};
use ensemblr_ui::menu::{Menu, Row};
use ensemblr_ui::parts::{Dense as _, MenuCaret as _};
use ensemblr_ui::tooltip::Tipped as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, AnyWindowHandle, App, AppContext as _, Context, Entity, FontWeight,
    InteractiveElement as _,
    IntoElement, ParentElement as _, Render, ScrollStrategy, SharedString, Styled as _,
    Subscription, UniformListScrollHandle, Window, div, px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::input::{Enter, Input, InputEvent, InputState, MoveDown, MoveUp};
use gpui_component::menu::DropdownMenu as _;
use gpui_component::{
    ActiveTheme as _, Disableable as _, Icon, IconName, Selectable as _, Sizable as _,
    WindowExt as _, h_flex, v_flex,
};

use crate::model::View;
use crate::model::create_from::{IssueOrganization, Pick, Tab, organizations};
use crate::model::environment::At;
use crate::model::trackers::{Backlog, Standing};
use crate::state::app::AppState;
use crate::strings::{create_from as words, failures};
use crate::ui::avatar::project_avatar;
use crate::ui::projects::Loaded;

mod empty;
mod filters;
mod making;
mod rows;

pub(crate) use empty::{Note, held_back, nothing_waiting, view as empty_view};
pub(crate) use filters::{issue_tag, taken};
pub(crate) use making::{Own, clone_then_make, close_on_made, make};
pub(crate) use rows::{Columns, columns, creating, enter_mark, issue_glyph, widest};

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
pub(crate) const AVATAR: f32 = 18.;

/// What a row does when picked.
#[derive(Debug, Clone)]
enum Act {
    /// A branch's or a pull request's.
    Source(Pick),
    /// An issue's: a new Workspace for it.
    Issue(Box<TrackerIssue>),
}

/// A row's identity across search and refresh.
#[derive(Clone, Debug, PartialEq, Eq)]
enum RowKey {
    Source(SharedString),
    Issue(TrackerKey),
}

/// What Enter targets. First applies only while a newly opened list loads.
enum Selection {
    First,
    Key(RowKey),
    None,
}

/// The cache inputs for the displayed rows: store, Backlog and organization scope.
type Revisions = (u64, u64, bool, Option<IssueOrganization>);

/// One row, as it shows.
#[derive(Clone)]
struct Line {
    key: RowKey,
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
    /// The Environment of the clone the dialog opened on, preferred when
    /// another repository is chosen.
    opened_on: EnvironmentId,
    tab: Tab,
    search: Entity<InputState>,
    text: String,
    branches: Loaded<Vec<BranchInfo>>,
    pulls: Loaded<Vec<PullRequestInfo>>,
    rows: Rc<[Line]>,
    made_at: Revisions,
    selected: Selection,
    scroll: UniformListScrollHandle,
    /// The chosen row's Workspace on its way: the row's key and the id
    /// picked for it. Nothing else is made until it shows, then the
    /// dialog closes.
    creating: Option<(RowKey, WorkspaceId)>,
    /// The Machine the user picked for the Workspace; `None` while the
    /// dialog's own clone decides.
    machine: Option<EnvironmentId>,
    /// The Machine the repository is being cloned to before the Workspace
    /// is made.
    cloning: Option<EnvironmentId>,
    /// The row whose Workspace couldn't be made, and why: said on the row,
    /// whose button tries again.
    failed: Option<(RowKey, String)>,
    /// The failure didn't fit its row, so it is said under the list.
    cut: bool,
    /// The list moved to another copy by itself, so the row picked stays the
    /// one Enter acts on until the user picks or narrows again.
    held: bool,
    /// The window the dialog is in, for a failure no row is left to hold.
    window: AnyWindowHandle,
    /// The dialog this view is in.
    own: Own,
    _subscriptions: [Subscription; 3],
}

/// Opens Create from… for `project` in `app`'s last-used tab, or on Branches
/// if the last tab was Pull requests and the Project has no known forge.
/// Returns the view in `window`. Defers refreshing cached issues through `cx`
/// until the caller has released the app entity.
pub(crate) fn open(
    app: &Entity<AppState>,
    project: ProjectId,
    window: &mut Window,
    cx: &mut App,
) -> Entity<CreateFrom> {
    let view = open_search(
        ensemblr_ui::dialog::Size::Large,
        |view: &CreateFrom| (view.search.clone(), view.own.clone()),
        window,
        cx,
        |window, cx| CreateFrom::new(app.clone(), project, window, cx),
    );
    let app = app.clone();
    window.defer(cx, move |window, cx| {
        let env = app.read(cx).project_key(project).env;
        crate::state::trackers::refresh_in(&app, env, Some(window.window_handle()), cx);
    });
    view
}

/// Opens the view `build` makes in a search dialog of `size`, and the
/// field `parts` names in it takes focus. The [`Own`] it names learns which
/// dialog this is and when the user dismisses it.
///
/// # Remarks
///
/// A search over results: its field says what it is, Esc closes it, and the
/// list runs to the dialog's foot. The dialog takes focus as it opens, and a
/// menu it came from gives it back to what it interrupted as it closes, after
/// this step, so the search takes focus once both are done.
pub(crate) fn open_search<V: Render>(
    size: ensemblr_ui::dialog::Size,
    parts: impl FnOnce(&V) -> (Entity<InputState>, Own),
    window: &mut Window,
    cx: &mut App,
    build: impl FnOnce(&mut Window, &mut Context<'_, V>) -> V,
) -> Entity<V> {
    let view = cx.new(|cx| build(window, cx));
    let (search, own) = parts(view.read(cx));
    let shown = view.clone();
    let closing = own.clone();
    ensemblr_ui::dialog::open(
        ensemblr_ui::dialog::Kind::Search,
        size,
        window,
        cx,
        move |dialog, _, _| {
            let closing = closing.clone();
            (
                SharedString::default(),
                ensemblr_ui::dialog::at_foot(dialog)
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
    /// Builds the dialog for `project` in `app`, preparing the search in `window`
    /// and subscribing to changes in `cx`. Off GitHub and GitLab, the pull
    /// request tab falls back to Branches.
    fn new(
        app: Entity<AppState>,
        project: ProjectId,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let tab = match app.read(cx).create_from.tab {
            Tab::PullRequests if forge_of(&app, project, cx).is_none() => Tab::Branches,
            tab => tab,
        };
        let search = cx.new(|cx| InputState::new(window, cx).placeholder(words::search(tab)));
        let typed = cx.subscribe(&search, |this, search, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                search.read(cx).value().trim().clone_into(&mut this.text);
                this.held = false;
                this.refilter(this.tab != Tab::Issues, cx);
            }
        });
        let language = ensemblr_ui::language::observe_in(window, cx, |this, window, cx| {
            let tab = this.tab;
            this.search.update(cx, |search, cx| {
                search.set_placeholder(words::search(tab), window, cx);
            });
        });
        let followed = cx.observe(&app, |this, _, cx| {
            this.follow_listing(cx);
            this.follow_backlog(cx);
            if !this.held && revisions(&this.app, this.project, cx) == this.made_at {
                cx.notify();
            } else {
                this.refilter(false, cx);
            }
        });
        let opened_on = app.read(cx).project_key(project).env;
        let mut dialog = Self {
            app,
            project,
            opened_on,
            tab,
            search,
            text: String::new(),
            branches: Loaded::Loading,
            pulls: Loaded::Loading,
            rows: Rc::from(Vec::new()),
            made_at: Revisions::default(),
            selected: Selection::First,
            scroll: UniformListScrollHandle::new(),
            creating: None,
            machine: None,
            cloning: None,
            failed: None,
            cut: false,
            held: false,
            window: window.window_handle(),
            own: Own::default(),
            _subscriptions: [typed, followed, language],
        };
        dialog.load(cx);
        dialog
    }

    /// Once the Machine that listed the dialog's clone has dropped out,
    /// lists a connected copy, so long as a Machine is picked and nothing is
    /// being made. The destination stays, and so do the row picked and a
    /// failure shown.
    fn follow_listing(&mut self, cx: &mut Context<'_, Self>) {
        let Some(machine) = self.machine.filter(|_| self.creating.is_none()) else {
            return;
        };
        let app = self.app.read(cx);
        if let Some(listing) = app.listing_after_drop(self.project, machine) {
            let failed = self.failed.take();
            let selected = std::mem::replace(&mut self.selected, Selection::First);
            self.retarget(listing, cx);
            self.failed = failed;
            self.selected = selected;
            self.held = true;
            self.refilter(false, cx);
        }
    }

    /// Follows the Backlog of the Environment that holds the dialog's clone
    /// when nothing has yet, so a destination on another Machine lists that
    /// Machine's issues, and again after that Environment reconnects.
    fn follow_backlog(&self, cx: &mut Context<'_, Self>) {
        crate::state::trackers::follow_backlog_of(&self.app.clone(), self.project, cx);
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
        let on_forge = forge_of(&self.app, project, cx).is_some();
        let branches = io.run({
            let client = client.clone();
            async move { client.list_branches(project).await }
        });
        if on_forge {
            self.load_pulls(&io, client, cx);
        } else {
            self.pulls = Loaded::Failed(words::NOT_ON_FORGE.to_string());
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

    /// Asks the daemon for the Project's open pull or merge requests,
    /// through `gh` or `glab`.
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

    /// Rebuilds the rows, preserving the selected key if it is still visible.
    /// A new source or destination (`reset`) starts at the first row. On
    /// Issues, a selection that is not among the rows moves to the first row,
    /// so typing an ID and pressing Enter acts on the match, unless the list
    /// moved by itself. While a Workspace is made the rows hold still, the one
    /// asked for among them.
    fn refilter(&mut self, reset: bool, cx: &mut Context<'_, Self>) {
        if self.creating.is_some() {
            cx.notify();
            return;
        }
        self.made_at = revisions(&self.app, self.project, cx);
        self.forget_missing_project(cx);
        let rows = self.lines(&self.text, cx);
        if reset {
            self.held = false;
            self.selected = Selection::First;
            self.scroll.scroll_to_item(0, ScrollStrategy::Top);
        }
        if let Selection::Key(key) = &self.selected {
            match rows.iter().position(|row| row.key == *key) {
                Some(index) => {
                    if self.rows.get(index).is_none_or(|row| row.key != *key) {
                        self.scroll.scroll_to_item(index, ScrollStrategy::Nearest);
                    }
                }
                None if self.held => {}
                None if self.tab == Tab::Issues => self.selected = Selection::First,
                None => self.selected = Selection::None,
            }
        }
        if matches!(self.selected, Selection::First)
            && let Some(first) = rows.first()
        {
            self.selected = Selection::Key(first.key.clone());
            self.scroll.scroll_to_item(0, ScrollStrategy::Top);
        }
        self.rows = Rc::from(rows);
        if self.held {
            self.say_lost_failure(cx);
        }
        cx.notify();
    }

    /// Says the failure shown in a toast, and drops it, once the list holds no
    /// row for it. A list that moved by itself says nothing until it has been
    /// read, and a search that hides the row is no reason.
    fn say_lost_failure(&mut self, cx: &mut Context<'_, Self>) {
        let Some((key, _)) = &self.failed else {
            return;
        };
        let unread = self.held && !self.rows_read(cx);
        if unread || self.lines("", cx).iter().any(|line| line.key == *key) {
            return;
        }
        if let Some((_, why)) = self.failed.take() {
            crate::state::toast::error(self.window, why, cx);
        }
    }

    /// Whether the rows of the tab shown have been read, so a row they lack is
    /// gone.
    fn rows_read(&self, cx: &App) -> bool {
        match self.tab {
            Tab::PullRequests => matches!(self.pulls, Loaded::Ready(_)),
            Tab::Branches => matches!(self.branches, Loaded::Ready(_)),
            Tab::Issues => self.app.read(cx).backlog_standing(self.project) == Standing::Ready,
        }
    }

    /// The currently selected row's key, if Enter has a target.
    fn selected_key(&self) -> Option<&RowKey> {
        match &self.selected {
            Selection::Key(key) => Some(key),
            Selection::First | Selection::None => None,
        }
    }

    /// Shows the fixture's `branches` and `pulls` on `tab` with row `selected`
    /// picked, using `window` and `cx` to update search focus.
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
        self.selected = self
            .rows
            .get(selected)
            .map_or(Selection::None, |row| Selection::Key(row.key.clone()));
    }

    /// Shows the selected row's Workspace on its way, or, with `failed`,
    /// why it wasn't made, for the scenes.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) fn show_made(&mut self, failed: Option<&str>, cx: &mut Context<'_, Self>) {
        let Some(key) = self.selected_key().cloned() else {
            return;
        };
        match failed {
            None => {
                let id = WorkspaceId::from_uuid(uuid::Uuid::from_u128(0x99));
                self.creating = Some((key, id));
            }
            Some(why) => {
                self.failed = Some((key, why.to_owned()));
                self.cut = false;
            }
        }
        cx.notify();
    }

    /// Shows the selected row's Workspace on `machine`, which has no clone:
    /// waiting for the clone, or, with `failed`, why it wasn't made, for the
    /// scenes.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) fn show_clone(
        &mut self,
        machine: EnvironmentId,
        failed: Option<&str>,
        cx: &mut Context<'_, Self>,
    ) {
        self.choose_machine(machine, cx);
        self.show_made(failed, cx);
        self.cloning = failed.is_none().then_some(machine);
    }

    /// Switches to `tab`, remembers it in the app, and refocuses the existing
    /// search in `window` through `cx`. Does nothing while a Workspace is
    /// being made.
    fn show_tab(&mut self, tab: Tab, window: &mut Window, cx: &mut Context<'_, Self>) {
        if self.creating.is_some() {
            return;
        }
        self.app.update(cx, |app, _| app.create_from.tab = tab);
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

    /// The Environment that makes the Workspace: the one picked, else the
    /// one that holds the listed clone.
    fn destination(&self, app: &AppState) -> EnvironmentId {
        self.machine
            .unwrap_or_else(|| app.project_key(self.project).env)
    }

    /// Makes the Workspace on `env`, from `cx`. With a clone there the lists
    /// follow it; without one they stay as they are, unless the Machine that
    /// listed them has dropped out, and Create clones first. Does nothing
    /// while a Workspace is being made.
    fn choose_machine(&mut self, env: EnvironmentId, cx: &mut Context<'_, Self>) {
        if self.creating.is_some() {
            return;
        }
        self.machine = Some(env);
        self.failed = None;
        self.held = false;
        let app = self.app.read(cx);
        let listing = app
            .clone_on(self.project, env)
            .or_else(|| app.connected_copy(self.project));
        match listing {
            Some(clone) if clone != self.project => self.retarget(clone, cx),
            _ => self.refilter(false, cx),
        }
    }

    /// Shows the repository of `project` in `cx`. The Machine picked stays
    /// while it can take it; else the dialog lists the clone of the Machine
    /// it opened on when that holds one, else the first. The repository
    /// already shown keeps its clone.
    fn choose_project(&mut self, project: ProjectId, cx: &mut Context<'_, Self>) {
        let app = self.app.read(cx);
        let shown = crate::model::project::merge(app.project_stores())
            .into_iter()
            .any(|held| held.holds(project) && held.holds(self.project));
        if shown || self.creating.is_some() {
            return;
        }
        let (listing, machine) = app.listing_for(project, self.machine, self.opened_on);
        self.machine = machine;
        self.retarget(listing, cx);
    }

    /// Shows the sources of the clone `project` in `cx`. Its Backlog is
    /// followed, and followed again if it had failed; nothing is forced.
    /// Does nothing while a Workspace is being made.
    fn retarget(&mut self, project: ProjectId, cx: &mut Context<'_, Self>) {
        if self.project != project && self.creating.is_none() {
            self.failed = None;
            self.project = project;
            self.load(cx);
            crate::state::trackers::retry_backlog_of(&self.app.clone(), project, cx);
        }
    }

    /// Moves to the previous row when the search field handles Up.
    fn on_up(&mut self, _: &MoveUp, _: &mut Window, cx: &mut Context<'_, Self>) {
        cx.stop_propagation();
        self.step(-1, cx);
    }

    /// Moves to the next row when the search field handles Down.
    fn on_down(&mut self, _: &MoveDown, _: &mut Window, cx: &mut Context<'_, Self>) {
        cx.stop_propagation();
        self.step(1, cx);
    }

    /// Runs the selected row's primary action when the search field handles Enter.
    fn on_enter(&mut self, _: &Enter, window: &mut Window, cx: &mut Context<'_, Self>) {
        cx.stop_propagation();
        if let Some(key) = self.selected_key().cloned() {
            self.act(&key, false, window, cx);
        }
    }

    /// Moves `by` rows, beginning at the nearest end when nothing is selected.
    fn step(&mut self, by: isize, cx: &mut Context<'_, Self>) {
        let count = self.rows.len();
        if count == 0 || self.creating.is_some() {
            return;
        }
        let current = self
            .selected_key()
            .and_then(|key| self.rows.iter().position(|row| row.key == *key));
        let mut next = current.unwrap_or(if by < 0 { 0 } else { count - 1 });
        step_through(&mut next, by, count, &self.scroll);
        if let Some(row) = self.rows.get(next) {
            self.held = false;
            self.selected = Selection::Key(row.key.clone());
            cx.notify();
        }
    }

    /// Runs the row identified by `key` using `cx`. When `duplicate` is set,
    /// cuts a new branch. Acts on at most one create at a time and keeps
    /// the dialog in `window` open until the Workspace appears or fails.
    /// If the user already closed it, a toast reports any failure.
    fn act(
        &mut self,
        key: &RowKey,
        duplicate: bool,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        if revisions(&self.app, self.project, cx) != self.made_at {
            self.refilter(false, cx);
        }
        let Some(line) = self.rows.iter().find(|line| line.key == *key).cloned() else {
            return;
        };
        if self.creating.is_some() {
            return;
        }
        let (app, project) = (self.app.clone(), self.project);
        let handle = window.window_handle();
        let id = WorkspaceId::from_uuid(uuid::Uuid::now_v7());
        let source: Result<SourceRequest, Box<TrackerIssue>> = match line.act {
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
            ) => Ok(source),
            Act::Source(Pick::Free { adopt, fresh }) => Ok(if duplicate { fresh } else { adopt }),
            Act::Issue(issue) => Err(issue),
        };
        let destination = self.destination(app.read(cx));
        let own = self.own.clone();
        let made = if let Some(there) = app.read(cx).clone_on(project, destination) {
            let at = At::new(destination, there);
            make(&app, (source, None), (at, id), handle, cx)
        } else {
            self.cloning = Some(destination);
            clone_then_make(
                &app,
                source,
                (project, destination, id),
                (handle, own.clone()),
                |this: &mut Self| this.cloning = None,
                cx,
            )
        };
        self.creating = Some((line.key.clone(), id));
        self.failed = None;
        cx.notify();
        close_on_made(
            made,
            (handle, own),
            move |this: &mut Self, why, cx| {
                this.creating = None;
                this.cloning = None;
                this.failed = Some((line.key, why));
                this.cut = false;
                this.follow_listing(cx);
                this.refilter(false, cx);
                this.say_lost_failure(cx);
            },
            cx,
        );
    }
}

/// The repositories of `app` as the destination menu lists them: each once,
/// whichever Machines hold a clone.
fn repository_choices(app: &AppState) -> Vec<(ProjectId, SharedString)> {
    crate::model::project::merge(app.project_stores())
        .into_iter()
        .map(|project| (project.rep(), project.name.as_str().to_owned().into()))
        .collect()
}

/// What the dialog draws: its bar, its list and its status line.
impl CreateFrom {
    /// Builds the source tabs and destination Project picker in `cx`.
    fn bar(&self, cx: &mut Context<'_, Self>) -> AnyElement {
        let forge = forge_of(&self.app, self.project, cx);
        let tabs = Tab::ALL.map(|tab| {
            Button::new(SharedString::from(format!("create-from-{tab:?}")))
                .ghost()
                .dense()
                .label(words::tab(tab, forge))
                .selected(self.tab == tab)
                .disabled(self.creating.is_some() && self.tab != tab)
                .on_click(cx.listener(move |this, _, window, cx| this.show_tab(tab, window, cx)))
        });
        h_flex()
            .w_full()
            .gap_1()
            .children(tabs)
            .child(div().flex_1())
            .child(self.project_picker(cx))
            .children(self.machine_picker(cx))
            .into_any_element()
    }

    /// Builds the picker of the Machine that makes the Workspace in `cx`,
    /// `None` while the app has only one. It is off while one is made.
    fn machine_picker(&self, cx: &Context<'_, Self>) -> Option<AnyElement> {
        let picker = cx.entity().downgrade();
        let app = self.app.read(cx);
        Some(crate::ui::environments::picker::for_new(
            "create-from-machine",
            app.machines(self.project, self.destination(app))?,
            (self.creating.is_some(), |button| button.ghost()),
            move |env, cx| {
                let _gone = picker.update(cx, |picker, cx| picker.choose_machine(env, cx));
            },
        ))
    }

    /// Builds the destination button and menu in `cx`, listing each Project
    /// once even when several Environments hold a clone.
    fn project_picker(&self, cx: &mut Context<'_, Self>) -> AnyElement {
        let app = self.app.read(cx);
        let projects = repository_choices(app);
        let chosen = crate::model::project::merge(app.project_stores())
            .into_iter()
            .find(|project| project.holds(self.project))
            .map_or(self.project, |project| project.rep());
        let name = app
            .retained_project(self.project)
            .map(|project| project.name.as_str().to_owned())
            .unwrap_or_default();
        let tinted = app.connected_copy(chosen).unwrap_or(chosen);
        let avatar = project_avatar(&self.app.clone(), tinted, px(AVATAR), cx);
        let (picker, chosen) = (cx.entity().downgrade(), chosen);
        let held = self.creating.is_some();
        Button::new("create-from-project")
            .ghost()
            .dense()
            .disabled(held)
            .tip(words::REPOSITORY_TIP)
            .child(
                h_flex()
                    .gap_2()
                    .child(avatar)
                    .child(div().font_weight(FontWeight::MEDIUM).child(name)),
            )
            .menu_caret(held)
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

    /// Returns why the list is empty, and the way out, using the source
    /// state in `cx`. Only a search narrows a list to nothing: a filter is
    /// offered and kept only while an issue is under it.
    fn status(&self, cx: &App) -> Note {
        let narrowed = !self.text.is_empty();
        let forge = forge_of(&self.app, self.project, cx);
        let nothing = || words::nothing(self.tab, narrowed, forge);
        let waiting = match self.tab {
            Tab::PullRequests => waiting(&self.pulls),
            Tab::Branches => waiting(&self.branches),
            Tab::Issues => {
                let app = self.app.read(cx);
                return held_back(app, self.project).unwrap_or_else(|| {
                    if narrowed {
                        Note::plain(nothing())
                    } else {
                        nothing_waiting(app, nothing())
                    }
                });
            }
        };
        Note::plain(waiting.unwrap_or_else(nothing))
    }
}

impl Render for CreateFrom {
    /// Renders the dialog body with its search actions wired through `cx`.
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let bar = self.bar(cx);
        let list = self.list(cx);
        let cut_failure = self.cut_failure(cx);
        v_flex()
            .w_full()
            .gap_2()
            .capture_action(cx.listener(Self::on_up))
            .capture_action(cx.listener(Self::on_down))
            .capture_action(cx.listener(Self::on_enter))
            .child(
                div().debug_selector(|| SEARCH.to_owned()).child(
                    Input::new(&self.search)
                        .disabled(self.creating.is_some())
                        .prefix(Icon::new(IconName::Search).small()),
                ),
            )
            .child(bar)
            .when(self.tab == Tab::Issues, |view| {
                view.child(self.issue_toolbar(cx))
            })
            .child(
                v_flex()
                    .child(div().h(px(1.)).mx(px(-PADDING)).bg(cx.theme().border))
                    .child(ensemblr_ui::dialog::list(list).debug_selector(|| LIST.to_owned())),
            )
            .children(cut_failure)
    }
}

/// The inputs the rows follow: the Store's and the destination Backlog's
/// revisions, whether the repository's issues are of two organizations or
/// more, and the remembered organization when it is among them.
fn revisions(app: &Entity<AppState>, project: ProjectId, cx: &App) -> Revisions {
    let app = app.read(cx);
    let organizations = organizations(taken(app, project));
    let multiple = organizations.len() >= 2;
    let organization = app.create_from.organization.as_ref().filter(|selected| {
        multiple
            && organizations
                .iter()
                .any(|(organization, _)| organization == *selected)
    });
    (
        app.store().revision(),
        app.backlog_for(project).map_or(0, Backlog::revision),
        multiple,
        organization.cloned(),
    )
}

/// The forge `project` is on, which pull and merge requests need: the one
/// the daemon decided; `None` when it has not decided (a remote alone does
/// not make a Project GitHub's).
fn forge_of(app: &Entity<AppState>, project: ProjectId, cx: &App) -> Option<Forge> {
    let project = app.read(cx).store().project(project)?;
    project.forge.as_ref().map(|info| info.forge)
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

#[cfg(any(test, feature = "ui-snapshots"))]
pub(crate) mod testing;

#[cfg(test)]
mod tests;
