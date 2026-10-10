//! The in-app shortcuts' actions, and what the Main window does for each.
//! The keystrokes are the user's, in `state::shortcuts`; the app routes
//! every action but Quit to the Main window while the user is in it.

use gpui::{Context, DummyKeyboardMapper, KeyBinding, Window};

use super::{
    MainWindow, NewChat, NextTask, OpenSettings, PreviousTask, Quit, SearchTasks, ToggleOutputs,
    ToggleSidebar,
};
use crate::model::shortcuts::Command;
use crate::state::app::AppState;

/// The binding of `command` to `keys`, in GPUI's text, with its action, for
/// every window. `None` when GPUI doesn't take the keystroke.
pub(crate) fn key_binding(command: Command, keys: &str) -> Option<KeyBinding> {
    let action: Box<dyn gpui::Action> = match command {
        Command::NewChat => Box::new(NewChat),
        Command::OpenSettings => Box::new(OpenSettings),
        Command::SearchTasks => Box::new(SearchTasks),
        Command::PreviousTask => Box::new(PreviousTask),
        Command::NextTask => Box::new(NextTask),
        Command::ToggleSidebar => Box::new(ToggleSidebar),
        Command::ToggleOutputs => Box::new(ToggleOutputs),
        Command::Quit => Box::new(Quit),
    };
    KeyBinding::load(keys, action, None, false, None, &DummyKeyboardMapper)
        .inspect_err(|error| tracing::warn!(%error, "GPUI refused a shortcut"))
        .ok()
}

impl MainWindow {
    /// Starts a Chat and opens it, as the New Chat button does.
    pub(crate) fn new_chat(&mut self, cx: &mut Context<'_, Self>) {
        self.app.update(cx, AppState::new_chat);
    }

    /// Opens Settings in place of the open Task.
    pub(crate) fn open_settings(&mut self, cx: &mut Context<'_, Self>) {
        self.app.update(cx, AppState::open_settings);
    }

    /// Puts the cursor in the search box, showing the sidebar first if it
    /// is hidden.
    pub(crate) fn focus_search(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        if self.app.read(cx).layout().sidebar_hidden() {
            self.app.update(cx, AppState::toggle_sidebar);
        }
        self.search
            .update(cx, |search, cx| search.focus(window, cx));
    }

    /// Opens the Task below the open one in the sidebar, or above it when
    /// not `down`.
    pub(crate) fn select_adjacent(&mut self, down: bool, cx: &mut Context<'_, Self>) {
        self.app.update(cx, |app, cx| app.select_adjacent(down, cx));
    }
}
