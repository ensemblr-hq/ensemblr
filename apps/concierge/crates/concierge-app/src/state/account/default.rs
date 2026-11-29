//! Changing the Default Account on [`AccountModel`] (ADR 0097): it saves
//! the daemon's new-Task defaults with the Account changed and the rest as
//! the daemon has them.

use concierge_client::NewTaskDefaults;
use concierge_core::AccountChoice;
use gpui::Context;

use super::AccountModel;
use crate::model::account::{Action, Failed, failure_kind, failure_message};
use crate::state::app::NOT_CONNECTED;

impl AccountModel {
    /// Makes `account` the Default Account: new Chats and Tasks outside a
    /// Project start there (ADR 0097). The other defaults stay as the daemon
    /// has them; what it stores is what the rest of the app shows.
    pub(crate) fn set_default_account(
        &mut self,
        account: AccountChoice,
        cx: &mut Context<'_, Self>,
    ) {
        if self.busy.is_some() {
            return;
        }
        let app = self.app.read(cx);
        let Some(client) = app.client().cloned() else {
            return self.refuse(Action::SetDefaultAccount, NOT_CONNECTED.to_string(), cx);
        };
        let saved = app.io().run(async move {
            let current = client.new_task_defaults().await?.defaults;
            client
                .set_new_task_defaults(NewTaskDefaults {
                    account: Some(account),
                    ..current
                })
                .await
        });
        self.busy = Some(Action::SetDefaultAccount);
        self.failure = None;
        self.requests.retain(|task| !task.is_ready());
        self.requests.push(cx.spawn(async move |this, cx| {
            let saved = saved.await;
            let _gone = this.update(cx, |this, cx| {
                this.busy = None;
                match saved {
                    Some(Ok(saved)) => {
                        let account = saved.defaults.account;
                        this.app
                            .update(cx, |app, cx| app.take_in_default_account(account, cx));
                    }
                    Some(Err(error)) => {
                        tracing::warn!(%error, "couldn't change the Default Account");
                        this.failure = Some(Failed {
                            action: Action::SetDefaultAccount,
                            message: failure_message(&error),
                            kind: failure_kind(&error),
                        });
                    }
                    // The runtime stopped with the app.
                    None => {}
                }
                cx.notify();
            });
        }));
        cx.notify();
    }
}
