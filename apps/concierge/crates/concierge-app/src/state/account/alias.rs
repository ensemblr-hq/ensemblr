//! Each Account's Alias on [`AccountModel`] (ADR 0100): what is typed in
//! its field, and saving it when the user presses Enter or leaves the
//! field. The daemon trims it, and an empty one takes the Alias away.

use concierge_core::AccountId;
use gpui::Context;

use super::AccountModel;
use crate::model::account::{Action, Failed};

impl AccountModel {
    /// The Alias `account` has, as the daemon last said.
    fn alias_of(&self, account: AccountId) -> Option<&str> {
        self.status
            .as_ref()?
            .accounts
            .iter()
            .find(|entry| entry.account == account)?
            .alias
            .as_deref()
    }

    /// What `account`'s Alias field shows: what is typed, or else its
    /// Alias.
    pub(crate) fn alias_draft(&self, account: AccountId) -> &str {
        self.alias_drafts
            .get(&account)
            .map(String::as_str)
            .or_else(|| self.alias_of(account))
            .unwrap_or("")
    }

    /// Takes in what the user typed in `account`'s Alias field. Typing
    /// again answers a refusal of the last one.
    pub(crate) fn set_alias_draft(
        &mut self,
        account: AccountId,
        text: String,
        cx: &mut Context<'_, Self>,
    ) {
        if self.alias_draft(account) != text {
            let action = Action::SetAlias(account);
            self.keep_draft(action, |model| &mut model.alias_drafts, account, text, cx);
        }
    }

    /// Saves what is typed as `account`'s Alias, unless nothing is typed or
    /// it is the Alias already.
    pub(crate) fn save_alias(&mut self, account: AccountId, cx: &mut Context<'_, Self>) {
        let Some(draft) = self.alias_drafts.get(&account) else {
            return;
        };
        let alias = Some(draft.trim())
            .filter(|alias| !alias.is_empty())
            .map(str::to_owned);
        if alias.as_deref() == self.alias_of(account) {
            self.alias_drafts.remove(&account);
            cx.notify();
            return;
        }
        self.begin(
            Action::SetAlias(account),
            move |client| async move { client.set_account_alias(account, alias).await },
            cx,
        );
    }

    /// Why the last change to `account`'s Alias failed.
    pub(crate) fn alias_failure(&self, account: AccountId) -> Option<&Failed> {
        self.failure
            .as_ref()
            .filter(|failed| failed.action == Action::SetAlias(account))
    }
}
