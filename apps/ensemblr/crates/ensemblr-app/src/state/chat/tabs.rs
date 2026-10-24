//! One Workspace's chat tabs as GPUI state (phase 8, Builder C): the
//! strip's tabs from the summaries and `AppState`'s `ChatTabs`, the open
//! tab, and its [`SessionTimeline`] and composer, made when it opens and
//! dropped when another does (a tab that isn't on screen holds no rows);
//! opening a Session from a draft tab's first message, closing, renaming,
//! moving and marking read through the client.

use ensemblr_core::WorkspaceId;
use gpui::{Context, Entity};

use crate::model::chat::TabKey;
use crate::state::app::AppState;
use crate::state::chat::timeline::SessionTimeline;

/// One Workspace's tabs.
pub(crate) struct TabsModel {
    workspace: WorkspaceId,
    app: Entity<AppState>,
}

impl TabsModel {
    /// The tabs of `workspace`, from `app`'s summaries and chat tabs.
    pub(crate) fn new(
        workspace: WorkspaceId,
        app: Entity<AppState>,
        _: &mut Context<'_, Self>,
    ) -> Self {
        Self { workspace, app }
    }

    /// Its Workspace.
    pub(crate) const fn workspace(&self) -> WorkspaceId {
        self.workspace
    }

    /// The state it reads and writes.
    pub(crate) const fn app(&self) -> &Entity<AppState> {
        &self.app
    }

    /// Opens `key`'s tab: its timeline and composer, the open one's going.
    #[expect(clippy::unimplemented, reason = "phase 8 step 0: Builder C opens tabs")]
    pub(crate) fn activate(&mut self, key: TabKey, cx: &mut Context<'_, Self>) {
        let _ = (key, cx);
        unimplemented!("phase 8, Builder C")
    }

    /// The open tab's timeline, while it has a Session.
    #[expect(clippy::unused_self, reason = "phase 8 step 0: Builder C opens tabs")]
    pub(crate) const fn timeline(&self) -> Option<&Entity<SessionTimeline>> {
        None
    }
}
