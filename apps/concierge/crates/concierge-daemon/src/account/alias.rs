//! The Alias the user gives an Account on this Machine (ADR 0100). It is
//! kept in `accounts.json` beside the Account and never reaches a server or
//! another Machine.

use concierge_core::{AccountId, Name};
use concierge_protocol::{AccountsStatus, Failure, FailureKind};

use super::Accounts;

impl Accounts {
    /// Gives `account` the Alias `alias`, trimmed, or takes its Alias away
    /// when `alias` is `None` or blank, and saves it.
    pub(crate) async fn set_alias(
        &self,
        account: AccountId,
        alias: Option<&str>,
    ) -> Result<AccountsStatus, Failure> {
        let account = self.signed_in(account)?;
        let alias = alias
            .and_then(|alias| Name::new(alias).ok())
            .map(|name| name.as_str().to_owned());
        let before = account.alias();
        if before != alias {
            account.set_alias(alias);
            if !self.inner.save().await {
                account.set_alias(before);
                return Err(Failure::new(
                    FailureKind::Internal,
                    format!("Couldn't save the Alias in {}.", self.inner.file.display()),
                ));
            }
            tracing::info!(account = %account.id, "changed an Account's Alias");
        }
        Ok(self.view().await)
    }
}
