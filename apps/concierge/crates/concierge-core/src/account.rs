//! Where a thing lives: in one of the Machine's Accounts on a Sync server,
//! or on This Machine only (ADR 0097). The code that proves an email
//! address is `ensemblr_base::SignInCode` (ADR 0065).

use std::fmt;

use crate::AccountId;

/// Where a Project, Task, Automation or Skill lives: in one of the
/// Machine's Accounts, or on This Machine only (ADR 0097).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AccountChoice {
    /// It belongs to no Account and never reaches a Sync server.
    ThisMachineOnly,
    /// It lives in this Account.
    Account(AccountId),
}

impl AccountChoice {
    /// The Account, or `None` for This Machine only.
    #[must_use]
    pub const fn account(self) -> Option<AccountId> {
        match self {
            Self::ThisMachineOnly => None,
            Self::Account(account) => Some(account),
        }
    }
}

impl From<Option<AccountId>> for AccountChoice {
    fn from(account: Option<AccountId>) -> Self {
        account.map_or(Self::ThisMachineOnly, Self::Account)
    }
}

/// "This Machine only", or the Account's id.
impl fmt::Display for AccountChoice {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ThisMachineOnly => f.write_str("This Machine only"),
            Self::Account(account) => fmt::Display::fmt(account, f),
        }
    }
}

#[cfg(test)]
mod tests {
    use uuid::Uuid;

    use super::AccountChoice;
    use crate::AccountId;

    #[test]
    fn an_account_choice_names_its_account_or_this_machine_only() {
        let account = AccountId::from_uuid(Uuid::from_u128(7));

        assert_eq!(AccountChoice::from(Some(account)).account(), Some(account));
        assert_eq!(AccountChoice::from(None), AccountChoice::ThisMachineOnly);
        assert_eq!(
            AccountChoice::ThisMachineOnly.to_string(),
            "This Machine only"
        );
        assert_eq!(
            AccountChoice::Account(account).to_string(),
            account.to_string()
        );
    }
}
