//! What `AppState` keeps and does for the messages agents left the user
//! (ADR 0252): the unread ones the daemon replays on connect and pushes
//! live, and opening one, which asks the daemon to clear it. The daemon's
//! next list removes it; a refused clear leaves it listed and says so.

use gpui::Context;

use super::AppState;
use crate::model::notifications::{Notification, NotificationId, Notifications, Source, Target};

impl AppState {
    /// The unread notifications.
    pub(crate) const fn notifications(&self) -> &Notifications {
        &self.notifications
    }

    /// The last clear the daemon refused or couldn't be asked, as words for
    /// the list; `None` once a list arrives or a clear goes through.
    pub(crate) fn notification_failure(&self) -> Option<&str> {
        self.notification_failure.as_deref()
    }

    /// Takes a daemon's whole unread list: on connect, on reconnect and
    /// after every change. Redraws when it differs from what is known, and
    /// forgets the last failed clear then, since the list is the daemon's
    /// current word.
    ///
    /// # Arguments
    /// * `source` - The daemon the list is from.
    /// * `all` - Every unread notification it holds, in its order.
    /// * `cx` - The state's context.
    pub(crate) fn notifications_reset(
        &mut self,
        source: Source,
        all: Vec<Notification>,
        cx: &mut Context<'_, Self>,
    ) {
        if self.notifications.reset(source, all) {
            self.notification_failure = None;
            cx.notify();
        }
    }

    /// Opens `id`: answers where it points and asks the daemon to clear it,
    /// without removing it here. The daemon's next list does that, so a
    /// failed clear leaves the notification listed with the failure shown.
    ///
    /// # Arguments
    /// * `id` - The notification opened.
    /// * `cx` - The state's context.
    ///
    /// # Returns
    /// Where it points, or `None` when the daemon no longer lists it.
    pub(crate) fn open_notification(
        &mut self,
        id: &NotificationId,
        cx: &mut Context<'_, Self>,
    ) -> Option<Target> {
        let target = self.notifications.target(id)?;
        let client = match id.source {
            None => self.client().cloned(),
            Some(env) => self.client_for(env).cloned(),
        };
        let (Some(client), Some(io)) = (client, self.io().cloned()) else {
            self.notification_failure =
                Some(crate::strings::notifications::OFFLINE.get().to_owned());
            cx.notify();
            return Some(target);
        };
        let wire = id.id.clone();
        let running = io.run(async move { client.clear_concierge_notification(wire).await });
        cx.spawn(async move |this, cx| {
            let outcome = running.await;
            let _gone = this.update(cx, |this, cx| this.notification_cleared(outcome, cx));
        })
        .detach();
        Some(target)
    }

    /// The outcome of a clear request: a refusal or a lost connection keeps
    /// the notification listed and records why.
    fn notification_cleared(
        &mut self,
        outcome: Option<Result<(), ensemblr_client::ClientError>>,
        cx: &mut Context<'_, Self>,
    ) {
        self.notification_failure = match outcome {
            Some(Ok(())) => None,
            Some(Err(error)) => {
                tracing::warn!(%error, "the daemon didn't clear the notification");
                Some(crate::strings::failures::of(&error))
            }
            None => Some(crate::strings::notifications::OFFLINE.get().to_owned()),
        };
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use ensemblr_core::WorkspaceId;
    use gpui::{AppContext as _, TestAppContext};

    use super::*;
    use crate::state::app::AppState;

    /// A notification numbered `n` from this computer's daemon, sent from the
    /// Workspace of the same number.
    fn note(n: u128) -> Notification {
        Notification {
            id: NotificationId {
                source: None,
                id: format!("n{n}"),
            },
            workspace: WorkspaceId::from_uuid(uuid::Uuid::from_u128(n)),
            session: None,
            text: "needs a decision".to_owned(),
            reason: String::new(),
        }
    }

    #[gpui::test]
    fn opening_a_notification_keeps_it_until_the_daemon_drops_it(cx: &mut TestAppContext) {
        let app = cx.new(|_| AppState::default());
        let one = note(1);
        let (id, workspace) = (one.id.clone(), one.workspace);
        app.update(cx, |app, cx| app.notifications_reset(None, vec![one], cx));
        let target = app.update(cx, |app, cx| app.open_notification(&id, cx));
        assert_eq!(target.map(|t| t.workspace), Some(workspace));
        assert_eq!(app.read_with(cx, |app, _| app.notifications().count()), 1);
        assert!(app.read_with(cx, |app, _| app.notification_failure().is_some()));
        app.update(cx, |app, cx| app.notifications_reset(None, Vec::new(), cx));
        assert_eq!(app.read_with(cx, |app, _| app.notifications().count()), 0);
        assert!(app.read_with(cx, |app, _| app.notification_failure().is_none()));
    }

    #[gpui::test]
    fn a_reconnect_replays_what_stayed_unread(cx: &mut TestAppContext) {
        let app = cx.new(|_| AppState::default());
        app.update(cx, |app, cx| {
            app.notifications_reset(None, vec![note(1), note(2)], cx);
        });
        assert_eq!(app.read_with(cx, |app, _| app.notifications().count()), 2);
    }
}
