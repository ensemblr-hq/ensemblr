//! What [`AppState`] knows about where things live (ADR 0097): the
//! Accounts this Machine is signed in to and the Default Account, for the
//! Composer's Account chip, the sidebar's groups and the pickers that create
//! or move a thing; and the requests that move a thing or pick a new Task's
//! Account.

use concierge_client::{AccountEntry, AccountThing};
use concierge_core::AccountChoice;
use gpui::{Context, Task};

use super::{AppState, NOT_CONNECTED};
use crate::model::account::failure_message;
use crate::model::placement::{Accounts, KnownAccount};

impl AppState {
    /// Reads the Accounts from the daemon again, dropping a read still on
    /// its way. It runs on every connect and when the Main window comes back
    /// to the front, as the Harnesses do.
    pub(crate) fn load_accounts(&mut self, cx: &mut Context<'_, Self>) {
        self.loading_accounts = self.read(
            "Accounts",
            |client| async move { client.accounts().await },
            |this| this.loading_accounts = None,
            |this, read, cx| {
                if let Some(status) = read {
                    this.take_in_accounts(&status.accounts, cx);
                }
            },
            cx,
        );
    }

    /// Takes in the Accounts a status names. Settings' Account section
    /// calls it with every status it gets, so a sign-in shows everywhere at
    /// once. Until the user picks one, the Default Account is the first
    /// Account signed in to (ADR 0097), so a change to them reads it again.
    pub(crate) fn take_in_accounts(
        &mut self,
        entries: &[AccountEntry],
        cx: &mut Context<'_, Self>,
    ) {
        let known = KnownAccount::from_entries(entries);
        if self.accounts.known() != known.as_slice() {
            self.accounts.set_known(known);
            self.load_harnesses(cx);
            cx.notify();
        }
    }

    /// Takes in the Default Account the daemon named.
    pub(crate) fn take_in_default_account(
        &mut self,
        default: Option<AccountChoice>,
        cx: &mut Context<'_, Self>,
    ) {
        self.accounts.set_default(default);
        cx.notify();
    }

    /// How many things moved to another Account since the app started.
    pub(crate) const fn moves(&self) -> u64 {
        self.moves
    }

    /// The Accounts and the Default Account, as the daemon last said.
    pub(crate) const fn accounts(&self) -> &Accounts {
        &self.accounts
    }

    /// Moves `thing` to `account`. The task answers with the daemon's
    /// refusal, in its own words, or `None` once the thing moved; the
    /// lists that show it are read again either way.
    pub(crate) fn move_to_account(
        &mut self,
        thing: AccountThing,
        account: AccountChoice,
        cx: &mut Context<'_, Self>,
    ) -> Task<Option<String>> {
        let Some(client) = self.client.clone() else {
            return Task::ready(Some(NOT_CONNECTED.to_string()));
        };
        let moved = self
            .io
            .run(async move { client.move_to_account(thing, account).await });
        cx.spawn(async move |this, cx| {
            let refusal = match moved.await {
                Some(Ok(())) => None,
                Some(Err(error)) => Some(failure_message(&error)),
                // The runtime stopped with the app: the move didn't finish.
                None => return Some(NOT_CONNECTED.to_string()),
            };
            let _gone = this.update(cx, |this, cx| {
                if refusal.is_none() {
                    this.moves += 1;
                }
                this.load_projects(cx);
                this.load_automations(cx);
                cx.notify();
            });
            refusal
        })
    }
}
