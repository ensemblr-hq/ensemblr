//! The dock's GPUI state (phase 9, Builder C): which tab each Workspace has
//! open (`SavedLayout::dock_tabs`), and which terminal is on screen, the
//! only one subscribed: the window open, its Workspace selected, the dock
//! open and its tab selected.
//!
//! It folds the selected Workspace's detail into [`DockFacts`], which
//! `AppState` keeps for the commands' availability, and starts the Shell
//! behind the default Terminal tab the first time that tab shows (phase 9
//! Q3). It opens the dock where the user is needed: on a script that waits
//! for a password, and on the terminal an agent asked to bring forward. The
//! requests the dock and its commands make go through [`request`], which
//! says a refusal in the window.

#[cfg(any(test, feature = "ui-snapshots"))]
use std::collections::HashMap;

use ensemblr_client::{Client, ClientError, StartTerminal, TerminalInfo, WorkspaceSummary};
use ensemblr_core::terminal::{TerminalId, TerminalKind};
use ensemblr_core::{WorkspaceId, WorktreeId};
use gpui::{AnyWindowHandle, App, AppContext as _, Context, Entity, Subscription};
use gpui_component::WindowExt as _;
use gpui_component::notification::Notification;

use crate::model::dock::{self, DockFacts, DockTab, Shown};
#[cfg(any(test, feature = "ui-snapshots"))]
use crate::model::terminal::fixtures::Output;
use crate::model::{Connection, View};
use crate::state::app::AppState;
use crate::state::layout::Layout;
use crate::state::terminal::TerminalModel;
use crate::state::workspace::WorkspaceModel;
use crate::strings::failures;

/// What happens once a terminal has started.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum After {
    /// Nothing: the tab it has shows when its turn comes.
    Nothing,
    /// Its tab is selected.
    Select,
    /// Its tab is selected and the dock opens.
    Show,
}

/// The terminal that should be on screen.
#[derive(Debug, Clone, Copy)]
struct Wanted {
    terminal: TerminalId,
    /// Its kind takes typing: a Shell.
    takes_input: bool,
    /// Its program has ended.
    ended: bool,
}

/// The dock's state, one per Main window.
pub(crate) struct DockState {
    app: Entity<AppState>,
    layout: Entity<Layout>,
    /// Where refusals are said; none offline.
    window: Option<AnyWindowHandle>,
    /// The Workspace model whose detail is folded.
    following: Option<(WorkspaceId, Subscription)>,
    /// The terminal on screen.
    shown: Option<Entity<TerminalModel>>,
    /// The client [`Self::shown`] follows its terminal on.
    client: Option<Client>,
    /// The Workspace a Shell was started in for its default Terminal tab.
    starting: Option<WorkspaceId>,
    /// The selected Workspace's Shells when last seen, so losing the last
    /// one closes the dock.
    shells: Option<(WorkspaceId, usize)>,
    /// The user started a terminal: the view gives it the keyboard when it
    /// shows.
    focus_next: bool,
    /// The visit it last saw ([`AppState::visits`]).
    visit: u64,
    /// The terminal that waited for a password when last seen: the dock opens
    /// once for each prompt, so closing it over one holds.
    waited: Option<TerminalId>,
    /// No daemon: snapshots and view tests feed it.
    offline: bool,
    /// What each terminal shows, offline.
    #[cfg(any(test, feature = "ui-snapshots"))]
    outputs: HashMap<TerminalId, Output>,
    _subscriptions: Vec<Subscription>,
}

impl std::fmt::Debug for DockState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DockState")
            .field("offline", &self.offline)
            .field("starting", &self.starting)
            .field("shown", &self.shown.as_ref().map(Entity::entity_id))
            .finish_non_exhaustive()
    }
}

impl DockState {
    /// The dock of `app`'s Workspace on screen, laid out by `layout`, its
    /// refusals said in `window`. Returns it in step with both; `cx` is its
    /// own.
    pub(crate) fn new(
        app: Entity<AppState>,
        layout: Entity<Layout>,
        window: Option<AnyWindowHandle>,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let subscriptions = vec![
            cx.observe(&app, |this, _, cx| this.sync(cx)),
            cx.observe(&layout, |this, _, cx| this.sync(cx)),
        ];
        let mut state = Self {
            app,
            layout,
            window,
            following: None,
            shown: None,
            client: None,
            starting: None,
            shells: None,
            focus_next: false,
            visit: 0,
            waited: None,
            offline: window.is_none(),
            #[cfg(any(test, feature = "ui-snapshots"))]
            outputs: HashMap::new(),
            _subscriptions: subscriptions,
        };
        state.sync(cx);
        state
    }

    /// Shows `facts` as the dock on screen, each terminal's output from
    /// `outputs`: the snapshots' and view tests' way in.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) fn show_offline(
        &mut self,
        facts: DockFacts,
        outputs: Vec<(TerminalId, Output)>,
        cx: &mut Context<'_, Self>,
    ) {
        self.offline = true;
        self.outputs = outputs.into_iter().collect();
        self.app.update(cx, |app, cx| app.set_dock(Some(facts), cx));
        self.sync(cx);
    }

    /// The terminal on screen.
    pub(crate) const fn shown(&self) -> Option<&Entity<TerminalModel>> {
        self.shown.as_ref()
    }

    /// Whether the terminal on screen should take the keyboard, once:
    /// the user just started it.
    pub(crate) const fn take_focus_request(&mut self) -> bool {
        std::mem::replace(&mut self.focus_next, false)
    }

    /// Starts `start` in `workspace`, its tab shown in the dock and given
    /// the keyboard once it shows: New Terminal.
    pub(crate) fn open(
        &mut self,
        workspace: WorkspaceId,
        start: StartTerminal,
        cx: &mut Context<'_, Self>,
    ) {
        if matches!(start, StartTerminal::Shell) {
            // This Shell is the default tab's: the dock opening on it
            // mustn't start another (`sync`).
            self.starting = Some(workspace);
        }
        let Some(window) = self.window else {
            return;
        };
        self.focus_next = true;
        let (app, layout) = (self.app.clone(), self.layout.clone());
        self::start(&app, &layout, workspace, start, After::Show, window, cx);
    }

    /// Follows what decides the terminal on screen, and swaps it when it, or
    /// its Environment's client, changed: the old one's subscription ends and
    /// its screen goes. `cx` is the dock's.
    ///
    /// A Workspace that has a Shell never gets one by itself again: the
    /// default tab showing after `exit` closed the last mustn't start another.
    /// The same terminal on the same client is only told whether its program
    /// has ended since (W.7).
    fn sync(&mut self, cx: &mut Context<'_, Self>) {
        if !self.offline {
            self.follow(cx);
        }
        let with_shell = self.app.read(cx).dock().and_then(|facts| {
            let any = facts
                .dock
                .terminals
                .iter()
                .any(|info| info.kind.takes_input());
            any.then_some(facts.workspace)
        });
        if with_shell.is_some() {
            self.starting = with_shell;
        }
        let shells = self.app.read(cx).dock().map(dock::shells);
        if let Some((workspace, _)) = shells
            && dock::last_shell_closed(self.shells, shells)
        {
            self.layout.update(cx, |layout, cx| {
                layout.update(|saved| saved.set_dock_open(workspace, false), cx);
            });
        }
        self.shells = shells;
        if self.is_current(cx) {
            self.show_asked(cx);
            self.show_waiting(cx);
        }
        let (wanted, start) = self.wanted(cx);
        if let Some(workspace) = start {
            self.start_shell(workspace, cx);
        }
        let current = self.shown.as_ref().map(|shown| shown.read(cx).terminal());
        let app = self.app.read(cx);
        let client = app
            .selected()
            .and_then(|workspace| app.client_of_workspace(workspace))
            .cloned();
        let held = self.client.as_ref().zip(client.as_ref());
        let replaced = held.is_some_and(|(held, now)| !held.same(now));
        if !replaced && current == wanted.map(|wanted| wanted.terminal) {
            if let (Some(shown), Some(wanted)) = (&self.shown, wanted) {
                shown.update(cx, |model, cx| {
                    if model.set_ended(wanted.ended) {
                        cx.notify();
                    }
                });
            }
            return;
        }
        if let Some(old) = self.shown.take() {
            old.update(cx, |old, _| old.stop());
        }
        self.shown = wanted.and_then(|wanted| {
            let model = self.model(wanted.terminal, wanted.takes_input, cx)?;
            model.update(cx, |model, _| model.set_ended(wanted.ended));
            Some(model)
        });
        self.client = client;
        cx.notify();
    }

    /// Whether the dock on screen is what the daemon says now. One kept from
    /// an earlier visit may hold a prompt or a terminal long gone.
    fn is_current(&self, cx: &App) -> bool {
        let model = self.app.read(cx).selected_model();
        self.offline || model.is_some_and(|model| model.read(cx).is_current())
    }

    /// Opens the dock on the terminal an agent asked to bring forward in the
    /// selected Workspace, once it has that terminal: on its tab, or by itself
    /// when that tab shows another worktree's Setup.
    fn show_asked(&self, cx: &mut Context<'_, Self>) {
        let app = self.app.read(cx);
        let asked = selected_dock(app).and_then(|facts| {
            let terminal = app.asked_terminal(facts.workspace)?;
            let mut terminals = facts.dock.terminals.iter();
            let own = tab_of(terminals.find(|info| info.id == terminal)?);
            let on_it = dock::terminal_of(facts, dock::shown(facts, Some(own)));
            let hidden = on_it.is_some_and(|info| info.id != terminal);
            let tab = if hidden {
                DockTab::Terminal { terminal }
            } else {
                own
            };
            Some((facts.workspace, tab))
        });
        if let Some((workspace, tab)) = asked {
            self.app.update(cx, |app, _| app.terminal_shown(workspace));
            show_tab(&self.layout, workspace, tab, cx);
        }
    }

    /// Opens the dock on the script that waits for a password in the selected
    /// Workspace: when the user comes there, and when the prompt appears
    /// while they are there. A prompt that appears leaves a dock showing a
    /// Shell be, as the user may be typing in it.
    fn show_waiting(&mut self, cx: &mut Context<'_, Self>) {
        let app = self.app.read(cx);
        let Some(facts) = selected_dock(app) else {
            return;
        };
        let arrived = std::mem::replace(&mut self.visit, app.visits()) != app.visits();
        let waiting = dock::waiting(facts.dock.terminals.iter(), self.waited);
        let newly = waiting.map(|info| info.id) != self.waited;
        self.waited = waiting.map(|info| info.id);
        let in_a_shell = self
            .shown
            .as_ref()
            .is_some_and(|shown| shown.read(cx).takes_input());
        if let Some(info) = waiting
            && (arrived || newly && !in_a_shell)
        {
            show_tab(&self.layout, facts.workspace, tab_of(info), cx);
        }
    }

    /// The terminal that should be on screen, with whether it takes typing;
    /// and the Workspace whose default Terminal tab shows with no Shell
    /// behind it yet.
    fn wanted(&self, cx: &App) -> (Option<Wanted>, Option<WorkspaceId>) {
        let app = self.app.read(cx);
        let saved = self.layout.read(cx).saved();
        let visible = app.connection() == Connection::Ready && app.view() == View::Workspace;
        let Some(facts) = app.dock().filter(|facts| {
            visible && Some(facts.workspace) == app.selected() && saved.dock_open(facts.workspace)
        }) else {
            return (None, None);
        };
        let shown = dock::shown(facts, saved.dock_tabs.get(&facts.workspace).copied());
        let start = (shown == Shown::NewShell && self.starting != Some(facts.workspace))
            .then_some(facts.workspace);
        let terminal = dock::terminal_of(facts, shown).map(|info| Wanted {
            terminal: info.id,
            takes_input: info.kind.takes_input(),
            ended: !dock::runs(info),
        });
        (terminal, start)
    }

    /// A model of `terminal`, following the daemon, or its fixture offline.
    fn model(
        &self,
        terminal: TerminalId,
        takes_input: bool,
        cx: &mut Context<'_, Self>,
    ) -> Option<Entity<TerminalModel>> {
        #[cfg(any(test, feature = "ui-snapshots"))]
        if self.offline {
            let output = self.outputs.get(&terminal).cloned()?;
            return Some(cx.new(|_| TerminalModel::offline(terminal, takes_input, output)));
        }
        let app = self.app.read(cx);
        // The terminal runs where the selected Workspace lives.
        let client = app.client_of_workspace(app.selected()?)?.clone();
        let (io, window) = (app.io()?.clone(), self.window?);
        Some(cx.new(|cx| TerminalModel::new(terminal, takes_input, client, io, window, cx)))
    }

    /// Starts the Shell behind `workspace`'s default Terminal tab, once.
    fn start_shell(&mut self, workspace: WorkspaceId, cx: &mut Context<'_, Self>) {
        self.starting = Some(workspace);
        let Some(window) = self.window else {
            return;
        };
        let (app, layout) = (self.app.clone(), self.layout.clone());
        start(
            &app,
            &layout,
            workspace,
            StartTerminal::Shell,
            After::Nothing,
            window,
            cx,
        );
    }

    /// Follows the selected Workspace's model, folding its detail.
    fn follow(&mut self, cx: &mut Context<'_, Self>) {
        let app = self.app.read(cx);
        let selected = app.selected();
        let model = app.selected_model().cloned();
        let followed = self.following.as_ref().map(|(workspace, _)| *workspace);
        match model {
            Some(model) if followed != selected => {
                let subscription = cx.observe(&model, |this, model, cx| this.fold(&model, cx));
                self.following = selected.map(|workspace| (workspace, subscription));
                self.fold(&model, cx);
            }
            Some(_) => {}
            None => self.following = None,
        }
    }

    /// Keeps the dock of `model`'s detail in `AppState`, when it changed,
    /// and the menu bar's run scripts with it.
    fn fold(&self, model: &Entity<WorkspaceModel>, cx: &mut Context<'_, Self>) {
        let Some(detail) = model.read(cx).detail() else {
            return;
        };
        let kept = self.app.read(cx).dock().is_some_and(|facts| {
            facts.workspace == detail.summary.id
                && facts.dock == detail.dock
                && facts.scripts == detail.settings.scripts
                && facts.worktrees == worktree_names(&detail.summary)
        });
        if kept {
            return;
        }
        let facts = DockFacts {
            workspace: detail.summary.id,
            dock: detail.dock.clone(),
            scripts: detail.settings.scripts.clone(),
            worktrees: worktree_names(&detail.summary),
            setup_asking: None,
        };
        let names = facts
            .scripts
            .run
            .iter()
            .map(|script| script.name.clone())
            .collect();
        crate::command::menus::set_run_scripts(names, cx);
        self.app.update(cx, |app, cx| app.set_dock(Some(facts), cx));
    }
}

/// A Workspace's Child worktrees by id and name.
fn worktree_names(workspace: &WorkspaceSummary) -> Vec<(WorktreeId, String)> {
    workspace
        .children
        .iter()
        .map(|child| (child.id, child.name.to_string()))
        .collect()
}

/// The tab that shows `info`.
pub(crate) const fn tab_of(info: &TerminalInfo) -> DockTab {
    match info.kind {
        TerminalKind::Setup => DockTab::Setup,
        TerminalKind::Run { .. } => DockTab::Run,
        TerminalKind::Shell { .. } => DockTab::Terminal { terminal: info.id },
    }
}

/// Keeps `shown` as `workspace`'s open tab: a Shell yet to start keeps
/// none.
pub(crate) fn select(layout: &Entity<Layout>, workspace: WorkspaceId, shown: Shown, cx: &mut App) {
    layout.update(cx, |layout, cx| {
        layout.update(
            |saved| match shown.kept() {
                Some(tab) => {
                    saved.dock_tabs.insert(workspace, tab);
                }
                None => {
                    saved.dock_tabs.remove(&workspace);
                }
            },
            cx,
        );
    });
}

/// The dock of the selected Workspace, once `app` has it.
fn selected_dock(app: &AppState) -> Option<&DockFacts> {
    app.dock()
        .filter(|facts| Some(facts.workspace) == app.selected())
}

/// Opens `workspace`'s Dock in `layout` on `tab`; `cx` saves it.
fn show_tab(layout: &Entity<Layout>, workspace: WorkspaceId, tab: DockTab, cx: &mut App) {
    layout.update(cx, |layout, cx| {
        layout.update(
            |saved| {
                saved.set_dock_open(workspace, true);
                saved.dock_tabs.insert(workspace, tab);
            },
            cx,
        );
    });
}

/// Opens `workspace`'s Dock in `layout` on the tab of `terminal`; `cx` saves it.
pub(crate) fn show_terminal_tab(
    layout: &Entity<Layout>,
    workspace: WorkspaceId,
    terminal: TerminalId,
    cx: &mut App,
) {
    show_tab(layout, workspace, DockTab::Terminal { terminal }, cx);
}

/// Starts `start` in `workspace`, then does what `after` says.
pub(crate) fn start(
    app: &Entity<AppState>,
    layout: &Entity<Layout>,
    workspace: WorkspaceId,
    start: StartTerminal,
    after: After,
    window: AnyWindowHandle,
    cx: &mut App,
) {
    let layout = layout.clone();
    request(
        app,
        Some(workspace),
        window,
        cx,
        move |client| async move { client.start_terminal(workspace, start).await },
        move |info, cx| {
            if after == After::Nothing {
                return;
            }
            let tab = tab_of(&info);
            layout.update(cx, |layout, cx| {
                layout.update(
                    |saved| {
                        saved.dock_tabs.insert(workspace, tab);
                        if after == After::Show {
                            saved.set_dock_open(workspace, true);
                        }
                    },
                    cx,
                );
            });
        },
    );
}

/// Stops `terminal`; with `close`, its tab goes too.
pub(crate) fn stop(
    app: &Entity<AppState>,
    terminal: TerminalId,
    close: bool,
    window: AnyWindowHandle,
    cx: &mut App,
) {
    request(
        app,
        None,
        window,
        cx,
        move |client| async move { client.stop_terminal(terminal, close).await },
        |(), _| {},
    );
}

/// Runs `work` on the client of the Environment that holds `workspace`
/// (the selected one when `None`) on the I/O runtime, then `then` with its
/// answer; a refusal is said in `window`, in a toast. Nothing runs while
/// disconnected.
pub(crate) fn request<T, F>(
    app: &Entity<AppState>,
    workspace: Option<WorkspaceId>,
    window: AnyWindowHandle,
    cx: &mut App,
    work: impl FnOnce(Client) -> F,
    then: impl FnOnce(T, &mut App) + 'static,
) where
    T: Send + 'static,
    F: Future<Output = Result<T, ClientError>> + Send + 'static,
{
    let state = app.read(cx);
    let client = workspace
        .or_else(|| state.selected())
        .and_then(|workspace| state.client_of_workspace(workspace))
        .cloned();
    let (Some(client), Some(io)) = (client, state.io().cloned()) else {
        return;
    };
    let running = io.run(work(client));
    cx.spawn(
        async move |cx| match running.await.unwrap_or(Err(ClientError::Disconnected)) {
            Ok(answer) => cx.update(|cx| then(answer, cx)),
            Err(error) => {
                tracing::warn!(%error, "the daemon refused a terminal request");
                let text = failures::of(&error);
                cx.update(|cx| {
                    let _closed = window.update(cx, |_, window, cx| {
                        window.push_notification(Notification::error(text), cx);
                    });
                });
            }
        },
    )
    .detach();
}

#[cfg(test)]
mod tests;
