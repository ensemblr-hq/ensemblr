//! What [`AppState`] knows about Grants: whether each works on this machine.

use concierge_client::GrantStatus;
use gpui::Context;

use super::AppState;
use crate::model::grants::GrantStatuses;

impl AppState {
    /// Asks the daemon again which Grants this machine can provide. It runs
    /// on every connect and when the Main window comes back to the front,
    /// since a portal can appear or go away while the app runs.
    pub(crate) fn check_grants(&mut self, cx: &mut Context<'_, Self>) {
        self.checking_grants = self.read(
            "Grants",
            |client| async move { client.check_grants().await },
            |this| this.checking_grants = None,
            |this, statuses, cx| {
                if let Some(statuses) = statuses {
                    this.grants_checked(statuses, cx);
                }
            },
            cx,
        );
    }

    /// Takes in what the daemon said about each Grant.
    pub(crate) fn grants_checked(
        &mut self,
        statuses: Vec<GrantStatus>,
        cx: &mut Context<'_, Self>,
    ) {
        self.grant_statuses = GrantStatuses::new(statuses);
        cx.notify();
    }

    /// Whether each Grant works here, as the daemon last said.
    pub(crate) const fn grant_statuses(&self) -> &GrantStatuses {
        &self.grant_statuses
    }
}
