//! The Main window (phase 7, Builder A; the design language, §3): the
//! title band over the sidebar and the content panel, which holds the
//! centre (the landing card, the Board or History in phase 7), the right
//! panel and, under both, the dock. It keeps one focus handle, so a key
//! always reaches the window's handlers, cycles the regions with F6 and
//! closes the nearest layer with Escape.

use ensemblr_ui::title_bar::Chrome;
use gpui::{AppContext as _, Context, Entity, IntoElement, Render, Window};

use crate::state::app::AppState;
use crate::state::layout::Layout;
use crate::ui::board::BoardView;
use crate::ui::sidebar::Sidebar;

/// The Main window's root view.
pub(crate) struct MainWindow {
    app: Entity<AppState>,
    layout: Entity<Layout>,
    chrome: Chrome,
    sidebar: Entity<Sidebar>,
    board: Entity<BoardView>,
}

impl MainWindow {
    /// The window for `app`, laid out as `layout` says, in `chrome`: the
    /// window's own on a real window, the snapshot's in a snapshot.
    pub(crate) fn new(
        app: Entity<AppState>,
        layout: Entity<Layout>,
        chrome: Chrome,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let _ = window;
        let sidebar = cx.new(|cx| Sidebar::new(app.clone(), layout.clone(), cx));
        let board = cx.new(|cx| BoardView::new(app.clone(), cx));
        Self {
            app,
            layout,
            chrome,
            sidebar,
            board,
        }
    }

    /// The sidebar, for the bench to type into its filter.
    pub(crate) const fn sidebar(&self) -> &Entity<Sidebar> {
        &self.sidebar
    }
}

impl Render for MainWindow {
    /// Phase 7 step 0 draws nothing; Builder A lays the window out.
    fn render(&mut self, _: &mut Window, _: &mut Context<'_, Self>) -> impl IntoElement {
        gpui::Empty
    }
}
