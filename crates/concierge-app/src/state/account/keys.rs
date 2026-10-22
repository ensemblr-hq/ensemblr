//! The keys of the Accounts on [`AccountModel`] (ADR 0098): the Recovery
//! key typed while signing in, unlocking an Account with it, the Recovery
//! key shown once and the box ticked before it goes, and making a new one.

use concierge_client::AccountKeyStatus;
use concierge_core::AccountId;
use gpui::Context;

use super::AccountModel;
use crate::model::account::{Action, Failed};

impl AccountModel {
    /// The keys of `account`, once the daemon said.
    pub(crate) fn key_of(&self, account: AccountId) -> Option<&AccountKeyStatus> {
        self.keys.iter().find(|key| key.account == account)
    }

    /// Whether this Machine lacks `account`'s key, so it syncs nothing until
    /// the Recovery key unlocks it.
    pub(crate) fn is_locked(&self, account: AccountId) -> bool {
        self.key_of(account).is_some_and(|key| key.locked)
    }

    /// The Recovery key waiting to be shown once, with its Account: the
    /// first, when several wait.
    pub(crate) fn waiting_key(&self) -> Option<(AccountId, &str)> {
        self.keys.iter().find_map(|key| {
            key.recovery_key
                .as_deref()
                .map(|recovery| (key.account, recovery))
        })
    }

    /// Whether the key waiting replaced an old one, rather than came with a
    /// new Account.
    pub(crate) fn waiting_key_replaced(&self) -> bool {
        self.waiting_key()
            .is_some_and(|(account, _)| self.replaced == Some(account))
    }

    /// Whether the user ticked that they kept the Recovery key shown.
    pub(crate) const fn key_kept(&self) -> bool {
        self.key_kept
    }

    /// Takes in the box the user ticked or cleared.
    pub(crate) fn set_key_kept(&mut self, kept: bool, cx: &mut Context<'_, Self>) {
        if self.key_kept != kept {
            self.key_kept = kept;
            cx.notify();
        }
    }

    /// Whether Done can close the Recovery key: the box is ticked and
    /// nothing else is running.
    pub(crate) fn can_finish_key(&self) -> bool {
        self.key_kept && self.busy.is_none() && self.waiting_key().is_some()
    }

    /// Tells the daemon the Recovery key shown was kept, so it forgets it
    /// and the screen goes. Only once the box is ticked.
    pub(crate) fn finish_key(&mut self, cx: &mut Context<'_, Self>) {
        if !self.can_finish_key() {
            return;
        }
        let Some((account, _)) = self.waiting_key() else {
            return;
        };
        self.begin_keys(
            Action::KeyKept(account),
            move |client| async move { client.recovery_key_seen(account).await },
            cx,
        );
    }

    /// Makes a new Recovery key for `account`, which replaces the old one,
    /// and shows it once.
    pub(crate) fn new_recovery_key(&mut self, account: AccountId, cx: &mut Context<'_, Self>) {
        self.begin_keys(
            Action::NewRecoveryKey(account),
            move |client| async move { client.new_recovery_key(account).await },
            cx,
        );
    }

    /// What is typed in the code step's Recovery key field.
    pub(crate) fn recovery_key(&self) -> &str {
        &self.recovery_key
    }

    /// Takes in what the user typed in the code step's Recovery key field.
    pub(crate) fn set_recovery_key(&mut self, text: String, cx: &mut Context<'_, Self>) {
        if self.recovery_key != text {
            self.recovery_key = text;
            self.edited(cx);
        }
    }

    /// What is typed in `account`'s unlock field.
    pub(crate) fn unlock_draft(&self, account: AccountId) -> &str {
        self.unlock_drafts.get(&account).map_or("", String::as_str)
    }

    /// Takes in what the user typed in `account`'s unlock field. Typing
    /// again answers a refusal of the last key.
    pub(crate) fn set_unlock_draft(
        &mut self,
        account: AccountId,
        text: String,
        cx: &mut Context<'_, Self>,
    ) {
        if self.unlock_draft(account) == text {
            return;
        }
        self.unlock_drafts.insert(account, text);
        if self
            .failure
            .as_ref()
            .is_some_and(|failed| failed.action == Action::Unlock(account))
        {
            self.failure = None;
        }
        cx.notify();
    }

    /// Whether Unlock has a key to send for `account` and nothing else is
    /// running.
    pub(crate) fn can_unlock(&self, account: AccountId) -> bool {
        self.busy.is_none() && !self.unlock_draft(account).trim().is_empty()
    }

    /// Unlocks `account` with the Recovery key typed for it. The daemon
    /// says when the key isn't one or doesn't open the Account.
    pub(crate) fn unlock(&mut self, account: AccountId, cx: &mut Context<'_, Self>) {
        if !self.can_unlock(account) {
            return;
        }
        let key = self.unlock_draft(account).trim().to_owned();
        self.begin_keys(
            Action::Unlock(account),
            move |client| async move { client.unlock_account(account, key).await },
            cx,
        );
    }

    /// Takes in what the daemon said about the keys. An Account that is no
    /// longer locked forgets what was typed to unlock it, and with no key
    /// waiting, the box starts unticked for the next.
    pub(super) fn take_keys(&mut self, keys: Vec<AccountKeyStatus>) {
        self.keys = keys;
        let keys = &self.keys;
        self.unlock_drafts
            .retain(|account, _| keys.iter().any(|key| key.account == *account && key.locked));
        if self.waiting_key().is_none() {
            self.key_kept = false;
            self.replaced = None;
        }
    }

    /// What a request about the keys leaves, once it went through.
    pub(super) fn keys_answered(&mut self, action: Action) {
        match action {
            Action::NewRecoveryKey(account) => {
                self.replaced = Some(account);
                self.key_kept = false;
            }
            Action::KeyKept(_) => self.key_kept = false,
            _ => {}
        }
    }

    /// Why the last request about `account`'s keys failed.
    pub(crate) fn key_failure(&self, account: AccountId) -> Option<&Failed> {
        self.failure.as_ref().filter(|failed| {
            matches!(
                failed.action,
                Action::Unlock(id) | Action::KeyKept(id) | Action::NewRecoveryKey(id)
                    if id == account
            )
        })
    }

    /// Shows the key waiting for `account` as one that replaced another,
    /// as the snapshots do.
    #[cfg(test)]
    pub(crate) fn showing_replaced_key(&mut self, account: AccountId, cx: &mut Context<'_, Self>) {
        self.replaced = Some(account);
        cx.notify();
    }

    /// Takes in keys read elsewhere, as the snapshots do.
    #[cfg(test)]
    pub(crate) fn keys_loaded(&mut self, keys: Vec<AccountKeyStatus>, cx: &mut Context<'_, Self>) {
        self.take_keys(keys);
        cx.notify();
    }
}

#[cfg(test)]
mod tests;
