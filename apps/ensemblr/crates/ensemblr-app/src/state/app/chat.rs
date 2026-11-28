//! What `AppState` keeps and does for the chat tabs (phase 8): every
//! Workspace's tabs and drafts, the I/O runtime their requests run on, and
//! the one Workspace request a failure row makes.

use ensemblr_core::WorkspaceId;
use ensemblr_core::permission::PermissionMode;
use gpui::{AnyWindowHandle, App, Context, Task, WeakEntity};

use crate::command::activity::Facts;
use crate::state::chat::tabs::TabsModel;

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

    /// Registers the `tabs` of `workspace` for command availability.
    pub(crate) fn follow_activity(&mut self, workspace: WorkspaceId, tabs: WeakEntity<TabsModel>) {
        self.activity_tabs
            .retain(|_, tabs| tabs.upgrade().is_some());
        self.activity_tabs.insert(workspace, tabs);
    }

    /// Returns activity command facts from the visible Workspace's front Session.
    pub(crate) fn focused_activity(&self, cx: &App) -> Facts {
        self.selected()
            .and_then(|workspace| {
                let tabs = self.activity_tabs.get(&workspace)?.upgrade()?;
                let tabs = tabs.read(cx);
                let crate::model::chat::TabKey::Session(session) = tabs.front_chat_tab()? else {
                    return None;
                };
                let timeline = tabs.timeline()?.read(cx);
                (session == timeline.session()).then(|| Facts::of(timeline))
            })
            .unwrap_or_default()
    }

    /// What the focused Session lets its failure commands do.
    pub(crate) fn focused_failures(&self, cx: &App) -> crate::command::failures::Facts {
        self.selected()
            .and_then(|workspace| {
                let tabs = self.activity_tabs.get(&workspace)?.upgrade()?;
                let tabs = tabs.read(cx);
                let crate::model::chat::TabKey::Session(session) = tabs.front_chat_tab()? else {
                    return None;
                };
                let timeline = tabs.timeline()?.read(cx);
                (session == timeline.session())
                    .then(|| crate::command::failures::Facts::of(timeline))
            })
            .unwrap_or_default()
    }

    /// Takes what `config.json` says about the chat tabs: phase 15's
    /// config model hands it on.
    pub(crate) fn take_config(&mut self, preferences: Preferences, cx: &mut Context<'_, Self>) {
        if self.chat.preferences == preferences {
            return;
        }
        self.chat.preferences = preferences;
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
        self.request_on(
            workspace,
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
