//! The dock (phase 9, Builder C; the design language §3.1): the tab bar,
//! the Setup and Run headers with their actions and empty states, the
//! script panes with the masked password field, which never takes focus by
//! itself, and the terminal on screen.
//!
//! - `bar`: the 28 px tab bar, the toggle at its start, an icon on every
//!   tab that shows its state, New Terminal and the run button at its end.
//! - `run_button`: the bar's run button and its menu of run scripts.
//! - `pane`: what the open tab shows: a script's header, its output or
//!   its empty state; a Shell's notices; the terminal.
//! - `prompt`: the masked field over a script waiting at a password
//!   prompt (Ensemblr 0.2 ADR 0078).
//!
//! It is a region of its own (`main_window::region`), so it notifies
//! itself whenever what it shows changes.

mod bar;
mod pane;
mod prompt;
mod run_button;
#[cfg(test)]
mod tests;

use std::cell::Cell;
use std::rc::Rc;

use ensemblr_client::StartTerminal;
use ensemblr_core::WorkspaceId;
use ensemblr_core::settings::RunIcon;
use ensemblr_core::terminal::TerminalFont;
use gpui::{
    App, AppContext as _, Context, Div, Entity, IntoElement, ParentElement as _, Pixels, Render,
    ScrollHandle, SharedString, Styled as _, Subscription, Window,
};
use gpui_component::{ActiveTheme as _, v_flex};

use crate::command::handlers::on;
use crate::command::terminals::{
    AttachSelectionToChat, DOCK_CONTEXT, NewTerminal, TerminalCommand, TerminalCopy, TerminalPaste,
};
use crate::command::{CommandId, Ctx};
use crate::model::dock::{self, DockFacts, Shown};
use crate::model::open_remote::Remote;
use crate::state::app::AppState;
use crate::state::dock::DockState;
use crate::state::layout::Layout;
use crate::state::terminal::TerminalModel;
use crate::ui::chat::view::ChatTabsView;
use crate::ui::terminal::{self, TerminalView};
use gpui::InteractiveElement as _;

/// The dock's tab bar's height, collapsed or open: its controls at the
/// tab pill's height with even room above and below (`ensemblr_ui::nested`).
pub(crate) const BAR: f32 = ensemblr_ui::nested::bar_height(ensemblr_ui::nested::BAR_CONTROL);

/// Where everything in the dock starts from its left: the marks, the
/// headers, the sentences and the terminal's first column.
pub(crate) const EDGE: f32 = 12.;

/// The dock of the Main window.
pub(crate) struct DockView {
    app: Entity<AppState>,
    layout: Entity<Layout>,
    state: Entity<DockState>,
    /// The view of the terminal on screen.
    terminal: Option<Entity<TerminalView>>,
    /// The masked field over a script waiting at a prompt.
    prompt: Option<prompt::Field>,
    /// The run button's menu, while it is open.
    run_menu: Option<run_button::RunMenu>,
    /// The press on the menu's chevron found the menu open: its click
    /// closes it.
    run_menu_was_open: bool,
    /// The dock and tab it last drew: `AppState` notifies for every
    /// summary, and only a change of these redraws it.
    seen: Option<(DockFacts, Shown)>,
    /// The Workspace selected when it last drew: each keeps its dock open
    /// or closed, so a switch redraws it before the new one's dock arrives.
    seen_workspace: Option<WorkspaceId>,
    /// Where Open :PORT pointed when it last drew, while the bar had it.
    seen_port_remote: Option<Remote>,
    /// The terminal font family the text system was readied for, and the
    /// family it resolved to, so the fonts are listed once per change.
    warmed: Option<(String, String)>,
    /// Where the bar's tabs are scrolled to, when they don't all fit.
    tabs_scroll: ScrollHandle,
    /// The open tab last scrolled into view, and where it and the tabs'
    /// view lay when it was.
    revealed: Option<(OpenTab, [Pixels; 4])>,
    /// Where the open tab and the tabs' view lay after the last frame drawn
    /// (`placement`).
    placed: Rc<Cell<[Pixels; 4]>>,
    _subscriptions: Vec<Subscription>,
}

impl DockView {
    /// Returns the dock of `app`'s Workspace on screen, drawn in `window` and
    /// built with `cx`. `layout` keeps its open tab and whether it is open.
    pub(crate) fn new(
        app: Entity<AppState>,
        layout: Entity<Layout>,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let handle = Some(window.window_handle());
        let state = cx.new(|cx| DockState::new(app.clone(), layout.clone(), handle, cx));
        let subscriptions = vec![
            cx.observe_in(&state, window, |this, _, window, cx| {
                this.refresh(window, cx);
            }),
            cx.observe_in(&app, window, |this, _, window, cx| this.refresh(window, cx)),
            cx.observe(&layout, |_, _, cx| cx.notify()),
        ];
        let mut view = Self {
            app,
            layout,
            state,
            terminal: None,
            prompt: None,
            run_menu: None,
            run_menu_was_open: false,
            seen: None,
            seen_workspace: None,
            seen_port_remote: None,
            warmed: None,
            tabs_scroll: ScrollHandle::new(),
            revealed: None,
            placed: Rc::default(),
            _subscriptions: subscriptions,
        };
        view.refresh(window, cx);
        view
    }

    /// Its state: the terminal on screen.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) const fn state(&self) -> &Entity<DockState> {
        &self.state
    }

    /// Returns the view of the terminal on screen.
    #[cfg(test)]
    pub(crate) const fn terminal(&self) -> Option<&Entity<TerminalView>> {
        self.terminal.as_ref()
    }

    /// Catches up with its state now, and types `value` into the password
    /// field, if one shows: the snapshots' way to show it masked.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) fn type_password(
        &mut self,
        value: &str,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        self.refresh(window, cx);
        if let Some(field) = &self.prompt {
            field
                .input()
                .update(cx, |input, cx| input.set_value(value, window, cx));
        }
    }

    /// The dock on screen and the tab it shows, when its Workspace is the
    /// selected one.
    fn shown(&self, cx: &App) -> Option<(DockFacts, Shown)> {
        let app = self.app.read(cx);
        let facts = app
            .dock()
            .filter(|facts| Some(facts.workspace) == app.selected())?
            .clone();
        let kept = self
            .layout
            .read(cx)
            .saved()
            .dock_tabs
            .get(&facts.workspace)
            .copied();
        let shown = dock::shown(&facts, kept);
        Some((facts, shown))
    }

    /// `font` with the family the system has. The fonts are listed, and the
    /// text system readied, only when the family changes.
    fn resolved(&mut self, font: &TerminalFont, cx: &App) -> TerminalFont {
        let cached = self
            .warmed
            .as_ref()
            .filter(|(asked, _)| asked == &font.family)
            .map(|(_, family)| family.clone());
        let family = cached.unwrap_or_else(|| {
            let resolved = terminal::resolve_font(font, cx.text_system());
            terminal::prewarm(&resolved, cx);
            self.warmed = Some((font.family.clone(), resolved.family.clone()));
            resolved.family
        });
        TerminalFont {
            family,
            ..font.clone()
        }
    }

    /// Follows the terminal on screen with a view of it in `window`, and the
    /// prompt it waits at with a field. Draws again through `cx` when what
    /// the dock shows changed, the address of Open :PORT included. A view
    /// made anew for the same terminal keeps the keyboard the last one had.
    fn refresh(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let model = self.state.read(cx).shown().cloned();
        let current = self
            .terminal
            .as_ref()
            .map(|view| view.read(cx).model().clone());
        let shown = self.shown(cx);
        let selected = self.app.read(cx).selected();
        let font = shown
            .as_ref()
            .map(|(facts, _)| self.resolved(&facts.dock.font, cx));
        let port_remote = shown
            .as_ref()
            .filter(|(facts, _)| dock::listening(facts).is_some())
            .map(|(facts, _)| self.app.read(cx).port_remote_of(facts.workspace));
        if current == model
            && shown == self.seen
            && selected == self.seen_workspace
            && port_remote == self.seen_port_remote
        {
            return;
        }
        self.seen_workspace = selected;
        self.seen_port_remote = port_remote;
        if current != model {
            let terminal_of = |model: &Option<Entity<TerminalModel>>| {
                model.as_ref().map(|model| model.read(cx).terminal())
            };
            let typing = terminal_of(&current) == terminal_of(&model)
                && self
                    .terminal
                    .as_ref()
                    .is_some_and(|view| view.read(cx).is_focused(window));
            let font = font.clone().unwrap_or_default();
            let (app, layout) = (self.app.clone(), self.layout.clone());
            self.terminal = model
                .map(|model| cx.new(|cx| TerminalView::new(model, app, layout, &font, window, cx)));
            let focus = self.state.update(cx, |state, _| state.take_focus_request());
            if let (true, Some(view)) = (focus || typing, self.terminal.clone()) {
                view.update(cx, |view, cx| view.focus(window, cx));
            }
        }
        if let (Some(view), Some(font)) = (&self.terminal, &font) {
            view.update(cx, |view, cx| view.set_font(font, cx));
        }
        let waiting = shown.as_ref().and_then(|(facts, shown)| {
            let info = dock::terminal_of(facts, *shown)?;
            info.kind
                .is_script()
                .then(|| info.prompt.clone().map(|prompt| (info.id, prompt)))
                .flatten()
        });
        prompt::follow(self, waiting, window, cx);
        self.seen = shown;
        cx.notify();
    }

    /// The default Terminal tab or the bar's New Terminal, clicked: a Shell
    /// starts now, even where one started and closed before.
    fn new_shell(&self, workspace: WorkspaceId, cx: &mut App) {
        self.state.update(cx, |state, cx| {
            state.open(workspace, StartTerminal::Shell, cx);
        });
    }

    /// Scrolls the open tab into the bar's view when the dock opens, when the
    /// tab, its place or its Workspace changes, or when the layout moves it
    /// or the tabs' view: a run button or Open :PORT that comes or goes, a
    /// tab before it that widens, a resize. A status that changes, or a
    /// scroll of the user's own, leaves the scroll be.
    fn reveal(&mut self, open_tab: Option<OpenTab>, window: &mut Window, cx: &Context<'_, Self>) {
        let Some(tab @ (_, _, at)) = open_tab else {
            self.revealed = None;
            return;
        };
        // GPUI places a tab against the tabs' view as it was last drawn: once
        // this frame is drawn, a view or a tab that moved draws again, and
        // the tab is placed against where they are now. They're measured
        // only then: a read of a tab's bounds in `render` would tie the
        // dock's render to the tabs' scroll, and redraw it on every wheel tick.
        let placed = self.placed.get();
        let (scroll, measured, view) = (
            self.tabs_scroll.clone(),
            self.placed.clone(),
            cx.entity_id(),
        );
        window.on_next_frame(move |_, cx| {
            let now = placement(&scroll, at);
            if measured.replace(now) != now {
                cx.notify(view);
            }
        });
        if self.revealed == Some((tab, placed)) {
            return;
        }
        self.revealed = Some((tab, placed));
        // A tab in view already stays where it is.
        self.tabs_scroll.scroll_to_item(at);
    }
}

/// The open tab: its Workspace, what it shows and its place in the bar.
type OpenTab = (WorkspaceId, Shown, usize);

/// Where the tabs' view and the tab at `at`, unscrolled, lay across the bar
/// when last drawn: each one's left edge and width.
fn placement(scroll: &ScrollHandle, at: usize) -> [Pixels; 4] {
    let view = scroll.bounds();
    let tab = scroll.bounds_for_item(at).unwrap_or_default();
    [view.left(), view.size.width, tab.left(), tab.size.width]
}

impl Render for DockView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let open = self
            .app
            .read(cx)
            .selected()
            .is_some_and(|workspace| self.layout.read(cx).saved().dock_open(workspace));
        let shown = self.shown(cx);
        let tabs = shown
            .as_ref()
            .map_or_else(dock::idle_tabs, |(facts, _)| dock::tabs(facts));
        // Only an open dock reveals its tab, so opening it again does.
        let open_tab = shown.as_ref().filter(|_| open).and_then(|(facts, now)| {
            let at = tabs.iter().position(|tab| tab.shown == *now)?;
            Some((facts.workspace, *now, at))
        });
        self.reveal(open_tab, window, cx);
        let root = v_flex()
            .size_full()
            .key_context(DOCK_CONTEXT)
            .text_color(cx.theme().foreground)
            .child(bar::bar(self, shown.as_ref(), tabs, open, cx));
        if !open {
            return root;
        }
        root.child(pane::pane(self, shown.as_ref(), window, cx))
    }
}

/// The path a run script's icon is served at: `icons/<name>.svg`, every
/// one of the 57 bundled (`ensemblr_ui::assets`).
pub(crate) fn run_icon(icon: RunIcon) -> SharedString {
    let name = serde_json::to_value(icon)
        .ok()
        .and_then(|name| name.as_str().map(str::to_owned))
        .unwrap_or_else(|| "play".to_owned());
    format!("icons/{name}.svg").into()
}

/// `root`, the Main window's, with the terminal commands that need the
/// dock's own state: New Terminal, which gives the new terminal the
/// keyboard, and Copy and Paste, which act on the
/// terminal on screen.
pub(crate) fn attach(
    root: Div,
    ctx: &Ctx,
    dock: &Entity<DockView>,
    chat: &Entity<ChatTabsView>,
) -> Div {
    let id = CommandId::Terminal;
    let new = dock.clone();
    let root = on(
        root,
        id(TerminalCommand::NewTerminal),
        ctx,
        move |_: &NewTerminal, _, cx| {
            open(&new, StartTerminal::Shell, cx);
        },
    );
    let shown = |dock: &Entity<DockView>, cx: &App| dock.read(cx).state.read(cx).shown().cloned();
    let copying = dock.clone();
    let root = on(
        root,
        id(TerminalCommand::TerminalCopy),
        ctx,
        move |_: &TerminalCopy, _, cx| {
            if let Some(model) = shown(&copying, cx) {
                terminal::copy(&model, cx);
            }
        },
    );
    let attaching = (dock.clone(), chat.clone());
    let root = on(
        root,
        id(TerminalCommand::AttachSelectionToChat),
        ctx,
        move |_: &AttachSelectionToChat, window, cx| {
            let (dock, chat) = &attaching;
            if let Some(model) = shown(dock, cx) {
                terminal::attach_to_chat(&model, chat, window.window_handle(), cx);
            }
        },
    );
    let pasting = dock.clone();
    on(
        root,
        id(TerminalCommand::TerminalPaste),
        ctx,
        move |_: &TerminalPaste, window, cx| {
            if let Some(model) = shown(&pasting, cx) {
                terminal::paste(&model, window, cx);
            }
        },
    )
}

/// Opens `start` in the Workspace commands act on, in `dock`, its tab
/// shown and given the keyboard.
fn open(dock: &Entity<DockView>, start: StartTerminal, cx: &mut App) {
    let (app, state) = {
        let dock = dock.read(cx);
        (dock.app.clone(), dock.state.clone())
    };
    let Some(workspace) = app.read(cx).target() else {
        return;
    };
    state.update(cx, |state, cx| state.open(workspace, start, cx));
}
