//! Changing the Default Account on [`AccountModel`] (ADR 0097).

use concierge_client::ClientError;
use concierge_core::AccountChoice;
use gpui::Context;

use super::{AccountModel, Answer};
use crate::model::account::Action;

impl AccountModel {
    /// Makes `account` the Default Account: new Chats and Tasks outside a
    /// Project start there (ADR 0097). The other defaults stay as the daemon
    /// has them; what it stores is what the rest of the app shows.
    pub(crate) fn set_default_account(
        &mut self,
        account: AccountChoice,
        cx: &mut Context<'_, Self>,
    ) {
        self.request(
            Action::SetDefaultAccount,
            move |client| async move {
                client
                    .set_default_account(account)
                    .await
                    .map(|saved| Answer::DefaultAccount(saved.defaults.account))
            },
            cx,
        );
    }
}

/// Logs the daemon's refusal `error` of a Default Account change, from this
/// module so that a log filter on it still finds it.
pub(super) fn log_refusal(error: &ClientError) {
    tracing::warn!(%error, "couldn't change the Default Account");
}
