//! What keeps a visible Linear view or Board fresh (ADR 0238): while the
//! main window is active and one of them is on screen, the app asks at
//! once, then every minute, and the daemon decides what that costs. The
//! asks are quiet: no spinner, no failure over what is shown.

use std::time::Duration;

use ensemblr_client::ClientError;
use gpui::Context;

use super::app::AppState;
use crate::model::View;

/// How often a visible Linear view or Board asks again.
pub(crate) const REFRESH_EVERY: Duration = Duration::from_secs(60);

impl AppState {
    /// Records whether the main window is the active one, and starts or
    /// stops the refresh a visible view gets.
    ///
    /// The one flag serves every main window; two windows that hand
    /// activation over in the opposite order would stop the refresh while
    /// one shows.
    ///
    /// # Arguments
    ///
    /// * `active` - Whether the window is active now.
    /// * `cx` - The app state's context.
    pub(crate) fn set_window_active(&mut self, active: bool, cx: &mut Context<'_, Self>) {
        if self.window_active != active {
            self.window_active = active;
            self.sync_visible_refresh(cx);
        }
    }

    /// Starts the refresh task when the window is active and the Linear
    /// view or the Board is on screen, ends it when it is not, and starts it
    /// again, firing at once, when the view changed between the two.
    ///
    /// # Arguments
    ///
    /// * `cx` - The app state's context.
    pub(super) fn sync_visible_refresh(&mut self, cx: &mut Context<'_, Self>) {
        let view = self.view();
        let wanted =
            (self.window_active && matches!(view, View::Linear | View::Board)).then_some(view);
        if self.visible_refresh.as_ref().map(|(held, _)| *held) == wanted {
            return;
        }
        self.visible_refresh = wanted.map(|view| {
            let task = cx.spawn(async move |this, cx| {
                loop {
                    if this
                        .update(cx, |app, cx| app.refresh_visible(view, cx))
                        .is_err()
                    {
                        return;
                    }
                    cx.background_executor().timer(REFRESH_EVERY).await;
                }
            });
            (view, task)
        });
    }

    /// Whether the refresh task runs.
    #[cfg(test)]
    pub(crate) const fn refreshes_visible_view(&self) -> bool {
        self.visible_refresh.is_some()
    }

    /// One refresh of `view`: Linear's list and open issue, or the Board's
    /// sources, quietly.
    fn refresh_visible(&mut self, view: View, cx: &mut Context<'_, Self>) {
        match view {
            View::Linear => self.refresh_linear_quietly(cx),
            View::Board => self.refresh_trackers_quietly(cx),
            _ => {}
        }
    }

    /// Asks the daemon to refresh the Board's sources as a read does, which
    /// it may answer from its cache: no spinner and no toast on a failure.
    /// Nothing is asked while the toolbar's own Refresh runs, or while no
    /// Linear account works (one that must sign in again doesn't): the Board's timer is Linear's, and the
    /// sources due by their own rule come with it (ADR 0238).
    fn refresh_trackers_quietly(&mut self, cx: &mut Context<'_, Self>) {
        let (Some(client), Some(io)) = (self.client().cloned(), self.io().cloned()) else {
            return;
        };
        if self.trackers.backlog.refreshing || !self.linear.any_connected() {
            return;
        }
        let asked = io.run(async move { client.refresh_trackers(false).await });
        cx.spawn(async move |_, _| {
            if let Err(error) = asked.await.unwrap_or(Err(ClientError::Disconnected)) {
                tracing::debug!(%error, "the Board's sources could not be refreshed");
            }
        })
        .detach();
    }
}
