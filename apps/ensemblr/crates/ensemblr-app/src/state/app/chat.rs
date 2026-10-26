//! What `AppState` keeps and does for the chat tabs (phase 8): every
//! Workspace's tabs and drafts, the I/O runtime their requests run on, and
//! the one Workspace request a failure row makes.

use ensemblr_core::WorkspaceId;
use ensemblr_core::permission::PermissionMode;
use gpui::{AnyWindowHandle, Context, Task};

use super::{AppState, changed};
use crate::model::chat::{ChatTabs, Preferences};
use crate::runtime::Io;

impl AppState {
    /// The I/O runtime the client's work runs on; none offline: the chat
    /// tabs' state makes its requests through it.
    pub(crate) const fn io(&self) -> Option<&Io> {
        self.io.as_ref()
    }

    /// Every Workspace's chat tabs and drafts.
    pub(crate) const fn chat(&self) -> &ChatTabs {
        &self.chat
    }

    /// Every Workspace's chat tabs and drafts, to change. Saving a draft
    /// notifies nobody, so typing draws only the composer (Concierge ADR
    /// 0043); whoever changes which tab is open notifies.
    pub(crate) const fn chat_mut(&mut self) -> &mut ChatTabs {
        &mut self.chat
    }

    /// Takes what `config.json` says about the chat tabs, and whether
    /// Terminal agents are on: phase 15's config model hands both on.
    pub(crate) fn take_config(
        &mut self,
        preferences: Preferences,
        terminal_agents: bool,
        cx: &mut Context<'_, Self>,
    ) {
        if self.chat.preferences == preferences && self.terminal_agents == terminal_agents {
            return;
        }
        if self.terminal_agents != terminal_agents {
            crate::command::menus::set_terminal_agents(terminal_agents, cx);
        }
        self.chat.preferences = preferences;
        self.terminal_agents = terminal_agents;
        cx.notify();
    }

    /// Sets `workspace`'s own Permission mode, or with `None` goes back to
    /// config.json's: a refused tool's failure row offers it.
    pub(crate) fn set_permission_mode(
        &self,
        workspace: WorkspaceId,
        mode: Option<PermissionMode>,
        window: Option<AnyWindowHandle>,
        cx: &mut Context<'_, Self>,
    ) -> Task<bool> {
        self.request(
            move |client| async move {
                client
                    .set_permission_mode(workspace, mode)
                    .await
                    .map(changed)
            },
            window,
            cx,
        )
    }
}
