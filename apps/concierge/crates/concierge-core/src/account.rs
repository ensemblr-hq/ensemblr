//! Accounts on a Sync server: the email address an Account is known by and
//! the code that proves it (ADR 0065).

use std::error::Error;
use std::fmt;

use crate::AccountId;

/// The six-digit code a Sync server mails to prove an email address.
///
/// People copy it out of an email, so spaces and hyphens between the
/// digits are dropped when it is read.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct SignInCode(String);

impl SignInCode {
    /// How many digits a code has.
    pub const DIGITS: usize = 6;

    /// The code for `number`, with leading zeros, as the server makes one
    /// from a random number below a million.
    ///
    /// # Errors
    ///
    /// [`InvalidSignInCode`] when `number` has more than six digits.
    pub fn from_number(number: u32) -> Result<Self, InvalidSignInCode> {
        if number < 1_000_000 {
            Ok(Self(format!("{number:06}")))
        } else {
            Err(InvalidSignInCode)
        }
    }

    /// Reads a code as a person typed it.
    ///
    /// # Errors
    ///
    /// [`InvalidSignInCode`] when what's left after dropping spaces and
    /// hyphens isn't six digits.
    pub fn parse(code: &str) -> Result<Self, InvalidSignInCode> {
        let digits: String = code
            .chars()
            .filter(|c| !c.is_whitespace() && *c != '-')
            .collect();
        if digits.len() == Self::DIGITS && digits.chars().all(|c| c.is_ascii_digit()) {
            Ok(Self(digits))
        } else {
            Err(InvalidSignInCode)
        }
    }

    /// The six digits.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Keeps the code out of logs: it is as good as a password for ten minutes.
impl fmt::Debug for SignInCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("SignInCode(******)")
    }
}

/// Text that isn't a six-digit code.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InvalidSignInCode;

impl fmt::Display for InvalidSignInCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a code is six digits")
    }
}

impl Error for InvalidSignInCode {}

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

    use super::{AccountChoice, InvalidSignInCode, SignInCode};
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

    #[test]
    fn a_code_keeps_its_leading_zeros() {
        assert_eq!(SignInCode::from_number(42).unwrap().as_str(), "000042");
        assert_eq!(SignInCode::from_number(999_999).unwrap().as_str(), "999999");
        assert_eq!(SignInCode::from_number(1_000_000), Err(InvalidSignInCode));
    }

    #[test]
    fn a_typed_code_drops_spaces_and_hyphens() {
        assert_eq!(SignInCode::parse(" 123 456 ").unwrap().as_str(), "123456");
        assert_eq!(SignInCode::parse("123-456").unwrap().as_str(), "123456");
    }

    #[test]
    fn a_code_is_six_digits() {
        for text in ["", "12345", "1234567", "12345a", "١٢٣٤٥٦"] {
            assert_eq!(SignInCode::parse(text), Err(InvalidSignInCode), "{text:?}");
        }
    }

    #[test]
    fn a_code_stays_out_of_debug_output() {
        let code = SignInCode::parse("123456").unwrap();
        assert!(!format!("{code:?}").contains("123456"));
    }
}
