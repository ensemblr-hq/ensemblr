//! What the centre shows for the selected Workspace (phase 8, Builder C):
//! its tab strip, its open tab's timeline, and under it the composer, or
//! the approval or question card that takes the composer's place while
//! the agent waits (`model::chat::slot`). Each is its own view, embedded
//! with `.cached(..)`, so a keystroke renders the composer and not the
//! timeline, and a streamed delta the timeline and not the composer (the
//! plan's §3.5). It keeps the recently shown Workspaces' `TabsModel`s, as
//! `AppState` keeps their `WorkspaceModel`s.
//!
//! Until Builder C lands it shows phase 7's landing card.

use gpui::{AppContext as _, Context, Entity, IntoElement, Render, Subscription, Window};

use crate::command::chat::ChatTabCommand;
use crate::state::app::AppState;
use crate::state::chat::tabs::TabsModel;
use crate::state::layout::Layout;
use crate::ui::landing::LandingView;

/// The chat tabs of the selected Workspace.
pub(crate) struct ChatTabsView {
    app: Entity<AppState>,
    layout: Entity<Layout>,
    landing: Entity<LandingView>,
    _subscriptions: Vec<Subscription>,
}

impl ChatTabsView {
    /// The chat tabs of `app`'s selected Workspace; `layout` for what
    /// their commands may do.
    pub(crate) fn new(
        app: Entity<AppState>,
        layout: Entity<Layout>,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let landing = cx.new(|cx| LandingView::new(app.clone(), layout.clone(), cx));
        // Cached in the window: it draws again only when it notifies.
        let subscriptions = vec![
            cx.observe(&app, |_, _, cx| cx.notify()),
            cx.observe(&layout, |_, _, cx| cx.notify()),
        ];
        Self {
            app,
            layout,
            landing,
            _subscriptions: subscriptions,
        }
    }

    /// The state it shows.
    pub(crate) const fn app(&self) -> &Entity<AppState> {
        &self.app
    }

    /// The layout its commands read.
    pub(crate) const fn layout(&self) -> &Entity<Layout> {
        &self.layout
    }

    /// The shown Workspace's tabs, once it has shown one.
    #[expect(
        clippy::unused_self,
        reason = "phase 8 step 0: Builder C keeps the tabs"
    )]
    pub(crate) const fn current(&self) -> Option<&Entity<TabsModel>> {
        None
    }

    /// Runs a chat tab command on the shown Workspace's open tab: the
    /// root's handlers call it (`command::chat::handlers`).
    #[expect(
        clippy::unimplemented,
        reason = "phase 8 step 0: Builder C runs the commands"
    )]
    pub(crate) fn run(
        &mut self,
        command: ChatTabCommand,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        let _ = (command, window, cx);
        unimplemented!("phase 8, Builder C")
    }
}

impl Render for ChatTabsView {
    fn render(&mut self, _: &mut Window, _: &mut Context<'_, Self>) -> impl IntoElement {
        self.landing.clone()
    }
}
