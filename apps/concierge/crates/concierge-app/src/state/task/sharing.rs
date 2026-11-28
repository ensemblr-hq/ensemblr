//! A Task shared with other Accounts, on [`TaskModel`]: who is in it, who
//! is typing, the invitations this Account sends, the fingerprints of the
//! Accounts in it (ADR 0098), and telling the daemon when the user types
//! (ADR 0066).

use std::future::Future;

use concierge_client::{CollaboratorKey, Sharing};
use concierge_core::{AccountId, Harness};
use gpui::Context;

use super::TaskModel;
use crate::model::sharing::{can_write, tells_typing};
use crate::state::now_ms;

/// The invitation went through: its address field can be cleared.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Invited;

impl gpui::EventEmitter<Invited> for TaskModel {}

impl TaskModel {
    /// Who shares the Task with whom.
    pub(crate) const fn sharing(&self) -> &Sharing {
        &self.sharing
    }

    /// The email addresses of the people in other Accounts typing in the
    /// Task now.
    pub(crate) fn typing(&self) -> &[String] {
        &self.typing
    }

    /// Whether the Task takes this Machine's messages: not once the Account
    /// that started it removed this one, nor while this Machine lacks the
    /// Harness the Task runs on.
    pub(crate) fn can_write(&self) -> bool {
        can_write(&self.sharing) && !self.harness_missing()
    }

    /// The Harness the Task runs on: Claude Code until the Task is known.
    pub(crate) fn harness(&self) -> Harness {
        self.info
            .as_ref()
            .map_or(Harness::ClaudeCode, |info| info.harness)
    }

    /// Whether this Machine has no install of the Task's Harness, so the
    /// daemon refuses its messages (ADR 0087).
    pub(crate) fn harness_missing(&self) -> bool {
        self.info.as_ref().is_some_and(|info| info.harness_missing)
    }

    /// Why the last invitation or removal failed, as the daemon said it,
    /// until the next one.
    pub(crate) fn sharing_error(&self) -> Option<&str> {
        self.sharing_error.as_deref()
    }

    /// Whether an invitation or a removal is on its way.
    pub(crate) const fn is_inviting(&self) -> bool {
        self.inviting
    }

    /// The fingerprints of the Accounts in the Task, the starter's
    /// included, as the daemon last said.
    pub(crate) fn collaborator_keys(&self) -> &[CollaboratorKey] {
        &self.collaborator_keys
    }

    /// Reads the fingerprints of the Accounts in the Task again, when
    /// anyone else is in it. Done each time its Collaborators panel opens
    /// and each time who is in the Task changes. A failure keeps
    /// what was read before: the list still shows who is in the Task.
    pub(crate) fn refresh_collaborator_keys(&mut self, cx: &mut Context<'_, Self>) {
        if !self.sharing.is_shared() {
            return;
        }
        let Some(client) = self.app.read(cx).client().cloned() else {
            return;
        };
        let task = self.id;
        let read = self
            .app
            .read(cx)
            .io()
            .run(async move { client.collaborator_keys(task).await });
        cx.spawn(async move |this, cx| match read.await {
            Some(Ok(keys)) => {
                let _gone = this.update(cx, |this, cx| {
                    this.collaborator_keys = keys;
                    cx.notify();
                });
            }
            Some(Err(error)) => tracing::debug!(%error, "couldn't read the Collaborators' keys"),
            None => {}
        })
        .detach();
    }

    /// Takes in fingerprints read elsewhere, as the snapshots do.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) fn collaborator_keys_loaded(
        &mut self,
        keys: Vec<CollaboratorKey>,
        cx: &mut Context<'_, Self>,
    ) {
        self.collaborator_keys = keys;
        cx.notify();
    }

    /// Forgets the failure of the last invitation, as when the address
    /// changes.
    pub(crate) fn clear_sharing_error(&mut self, cx: &mut Context<'_, Self>) {
        if self.sharing_error.take().is_some() {
            cx.notify();
        }
    }

    /// Invites the Account with the email address `email` into the Task.
    pub(crate) fn invite(&mut self, email: &str, cx: &mut Context<'_, Self>) {
        let email = email.trim().to_owned();
        if email.is_empty() || self.inviting {
            return;
        }
        let task = self.id;
        self.share_with(
            move |client| async move { client.invite_collaborator(task, email).await },
            true,
            cx,
        );
    }

    /// Removes the Collaborator `account` from the Task.
    pub(crate) fn remove_collaborator(&mut self, account: AccountId, cx: &mut Context<'_, Self>) {
        if self.inviting {
            return;
        }
        let task = self.id;
        self.share_with(
            move |client| async move { client.remove_collaborator(task, account).await },
            false,
            cx,
        );
    }

    /// Runs a sharing request. Its failure is kept for the Collaborators
    /// panel, not the footer, and `invited` says to tell the panel an
    /// invitation went through.
    fn share_with<F>(
        &mut self,
        call: impl FnOnce(concierge_client::Client) -> F,
        invited: bool,
        cx: &mut Context<'_, Self>,
    ) where
        F: Future<Output = Result<(), concierge_client::ClientError>> + Send + 'static,
    {
        let Some(client) = self.app.read(cx).client().cloned() else {
            self.sharing_error = Some(crate::state::app::NOT_CONNECTED.to_string());
            cx.notify();
            return;
        };
        self.sharing_error = None;
        self.inviting = true;
        let finished = self.app.read(cx).io().run(call(client));
        cx.spawn(async move |this, cx| {
            let finished = finished.await;
            let _gone = this.update(cx, |this, cx| {
                this.inviting = false;
                match finished {
                    Some(Ok(())) if invited => cx.emit(Invited),
                    Some(Ok(())) | None => {}
                    Some(Err(error)) => this.sharing_error = Some(error.to_string()),
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    /// The text in the composer changed, and `empty` says whether any is
    /// left. In a shared Task, tells the daemon the user is typing, at most
    /// every few seconds, and that they stopped once the text is gone.
    pub(crate) fn composing(&mut self, empty: bool, cx: &mut Context<'_, Self>) {
        if !tells_typing(&self.sharing) {
            return;
        }
        if let Some(typing) = self.typing_throttle.text_changed(now_ms(), empty) {
            self.tell_typing(typing, cx);
        }
    }

    /// The message went out: the user stopped typing.
    pub(super) fn stop_typing(&mut self, cx: &mut Context<'_, Self>) {
        if let Some(typing) = self.typing_throttle.stopped() {
            self.tell_typing(typing, cx);
        }
    }

    /// Tells the daemon whether the user is typing. A failure only means
    /// the others don't see it, so it isn't shown.
    fn tell_typing(&self, typing: bool, cx: &mut Context<'_, Self>) {
        let Some(client) = self.app.read(cx).client().cloned() else {
            return;
        };
        let task = self.id;
        let finished = self
            .app
            .read(cx)
            .io()
            .run(async move { client.set_typing(task, typing).await });
        cx.spawn(async move |_, _| {
            if let Some(Err(error)) = finished.await {
                tracing::debug!(%error, "the daemon didn't take the typing state");
            }
        })
        .detach();
    }
}
