//! The Collaborators sheet's state (phase 16 §2.7): the address to invite,
//! and the requests that invite and remove. The list itself is the
//! Workspace's view in the overview, which the daemon's answer replaces at
//! once and the feed keeps current.

use ensemblr_client::WorkspaceSyncView;
use ensemblr_core::{AccountId, EmailAddress, WorkspaceId};
use gpui::{
    App, AppContext as _, Context, Entity, FocusHandle, SharedString, Subscription, Window,
};
use gpui_component::input::InputState;

use super::{ask, said};
use crate::state::app::AppState;
use crate::strings::sync as words;

/// The Collaborators sheet of one Workspace.
pub(crate) struct CollaboratorsSheet {
    pub(crate) app: Entity<AppState>,
    pub(crate) workspace: WorkspaceId,
    pub(crate) email: Entity<InputState>,
    pub(crate) busy: bool,
    pub(crate) failure: Option<SharedString>,
    /// The Collaborator the sheet is asking to remove, and their address:
    /// the sheet becomes that question, so no second dialog stacks on it.
    pub(crate) removing: Option<(AccountId, String)>,
    /// The question's own keyboard stop, inside the dialog, so Esc reaches
    /// the dialog's Cancel while it asks.
    pub(crate) asking: FocusHandle,
    _app: Subscription,
}

impl CollaboratorsSheet {
    /// The sheet of `workspace`.
    pub(crate) fn new(
        app: Entity<AppState>,
        workspace: WorkspaceId,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let email = cx.new(|cx| InputState::new(window, cx).placeholder(words::INVITE_PLACEHOLDER));
        Self {
            _app: cx.observe(&app, |_, _, cx| cx.notify()),
            app,
            workspace,
            email,
            busy: false,
            failure: None,
            removing: None,
            asking: cx.focus_handle(),
        }
    }

    /// Remove: the sheet asks about `account`, in place, and the question
    /// takes the keyboard from the address field it hides.
    pub(crate) fn ask_remove(
        &mut self,
        account: AccountId,
        email: String,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        window.focus(&self.asking, cx);
        self.removing = Some((account, email));
        self.failure = None;
        cx.notify();
    }

    /// Cancel or Esc while asking: back to the list, the keyboard in the
    /// address field again.
    pub(crate) fn keep(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        self.email.update(cx, |field, cx| field.focus(window, cx));
        self.removing = None;
        cx.notify();
    }

    /// The asked-about Collaborator goes; the sheet shows the list again.
    pub(crate) fn confirm_remove(&mut self, cx: &mut Context<'_, Self>) {
        if let Some((account, _)) = self.removing.take() {
            self.remove(account, cx);
        }
        cx.notify();
    }

    /// Invites the Account at the address typed.
    pub(crate) fn invite(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let typed = self.email.read(cx).value().trim().to_owned();
        let email = match EmailAddress::parse(&typed) {
            Ok(email) => email,
            Err(error) => {
                self.failure = Some(error.to_string().into());
                cx.notify();
                return;
            }
        };
        let field = self.email.clone();
        let handle = window.window_handle();
        self.send(
            move |client, workspace| async move { client.invite_collaborator(workspace, email).await },
            move |cx| {
                let _closed = handle.update(cx, |_, window, cx| {
                    field.update(cx, |field, cx| field.set_value("", window, cx));
                });
            },
            cx,
        );
    }

    /// Removes `account`.
    pub(crate) fn remove(&mut self, account: AccountId, cx: &mut Context<'_, Self>) {
        self.send(
            move |client, workspace| async move {
                client.remove_collaborator(workspace, account).await
            },
            |_| {},
            cx,
        );
    }

    fn send<F>(
        &mut self,
        work: impl FnOnce(ensemblr_client::Client, WorkspaceId) -> F,
        then: impl FnOnce(&mut App) + 'static,
        cx: &mut Context<'_, Self>,
    ) where
        F: Future<Output = Result<WorkspaceSyncView, ensemblr_client::ClientError>>
            + Send
            + 'static,
    {
        let workspace = self.workspace;
        let (sheet, app) = (cx.entity().downgrade(), self.app.clone());
        self.busy = true;
        self.failure = None;
        cx.notify();
        let asked = ask(
            &self.app,
            move |client| work(client, workspace),
            cx,
            move |outcome, cx| {
                let failure = match outcome {
                    Ok(view) => {
                        put(&app, view, cx);
                        then(cx);
                        None
                    }
                    Err(error) => Some(said(&error)),
                };
                let _gone = sheet.update(cx, |sheet, cx| {
                    sheet.busy = false;
                    sheet.failure = failure;
                    cx.notify();
                });
            },
        );
        if !asked {
            self.busy = false;
            self.failure = Some(crate::strings::chat::composer::NOT_CONNECTED.into());
        }
    }
}

/// Puts `view` in `app`'s overview in place of its Workspace's.
pub(crate) fn put(app: &Entity<AppState>, view: WorkspaceSyncView, cx: &mut App) {
    app.update(cx, |app, cx| {
        let Some(overview) = app.sync_mut().overview.as_mut() else {
            return;
        };
        match overview
            .workspaces
            .iter_mut()
            .find(|shown| shown.workspace == view.workspace)
        {
            Some(shown) => *shown = view,
            None => overview.workspaces.push(view),
        }
        cx.notify();
    });
}
