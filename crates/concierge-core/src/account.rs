//! Accounts on a Sync server: the email address an Account is known by and
//! the code that proves it (ADR 0065).

use std::error::Error;
use std::fmt;

use crate::id::AccountId;

/// The longest email address there is room for in SMTP's envelope.
const MAX_ADDRESS: usize = 254;
/// The longest part before the `@`.
const MAX_LOCAL_PART: usize = 64;
/// The longest label between dots in a domain.
const MAX_LABEL: usize = 63;

/// The email address an Account is known by.
///
/// Surrounding whitespace is trimmed off and the whole address is kept in
/// lowercase, so `Ada@Example.com` and `ada@example.com` are one Account.
/// The check is what a person mistyping an address needs, not RFC 5322:
/// one `@`, before it an RFC 5321 dot-atom, which is what an SMTP server
/// takes, and after it a domain of at least two labels made of ASCII
/// letters, digits and hyphens. An internationalized domain goes in its
/// punycode form, `xn--bcher-kva.example` for `bücher.example`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct EmailAddress(String);

impl EmailAddress {
    /// Reads `address`.
    ///
    /// # Errors
    ///
    /// [`InvalidEmailAddress`] when it isn't an email address by the rules
    /// above.
    pub fn parse(address: &str) -> Result<Self, InvalidEmailAddress> {
        let address = address.trim().to_lowercase();
        let invalid = || InvalidEmailAddress(address.clone());
        if address.len() > MAX_ADDRESS {
            return Err(invalid());
        }
        let Some((local, domain)) = address.split_once('@') else {
            return Err(invalid());
        };
        let local_ok = local.len() <= MAX_LOCAL_PART && is_dot_atom(local);
        let labels: Vec<&str> = domain.split('.').collect();
        let domain_ok = labels.len() >= 2 && labels.iter().all(|label| is_label(label));
        if local_ok && domain_ok {
            Ok(Self(address))
        } else {
            Err(invalid())
        }
    }

    /// The address as text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The part after the `@`, which a Sync server's allowed domains are
    /// checked against.
    #[must_use]
    pub fn domain(&self) -> &str {
        self.0.split_once('@').map_or("", |(_, domain)| domain)
    }
}

/// Whether `local` is an RFC 5321 dot-atom: runs of ASCII letters, digits
/// and ``!#$%&'*+-/=?^_`{|}~``, joined by single dots. Quoted local parts
/// are left out; SMTP servers rarely take them, and mail sent to one would
/// fail later and less clearly.
fn is_dot_atom(local: &str) -> bool {
    local.split('.').all(|atom| {
        !atom.is_empty()
            && atom
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "!#$%&'*+-/=?^_`{|}~".contains(c))
    })
}

/// Whether `label` can sit between the dots of a domain: ASCII letters,
/// digits and inner hyphens, so a mail server takes it as it stands.
fn is_label(label: &str) -> bool {
    !label.is_empty()
        && label.len() <= MAX_LABEL
        && !label.starts_with('-')
        && !label.ends_with('-')
        && label.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
}

impl fmt::Display for EmailAddress {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl AsRef<str> for EmailAddress {
    fn as_ref(&self) -> &str {
        &self.0
    }
}

/// Text that isn't an email address.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InvalidEmailAddress(String);

impl fmt::Display for InvalidEmailAddress {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.0.is_empty() {
            f.write_str("an email address can't be blank")
        } else {
            write!(f, "\"{}\" isn't an email address", self.0)
        }
    }
}

impl Error for InvalidEmailAddress {}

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

    use super::{AccountChoice, EmailAddress, InvalidSignInCode, SignInCode};
    use crate::id::AccountId;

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
    fn an_address_is_trimmed_and_kept_in_lowercase() {
        let address = EmailAddress::parse("  Ada@Example.COM ").unwrap();
        assert_eq!(address.as_str(), "ada@example.com");
        assert_eq!(address.domain(), "example.com");
    }

    #[test]
    fn subdomains_and_plus_addressing_are_addresses() {
        let address = EmailAddress::parse("ada+concierge@mail.example.co.uk").unwrap();
        assert_eq!(address.domain(), "mail.example.co.uk");
    }

    #[test]
    fn a_local_part_is_a_dot_atom() {
        for text in [
            "ada.lovelace@example.com",
            "a.b.c@example.com",
            "!#$%&'*+-/=?^_`{|}~@example.com",
            "o'brien@example.com",
            "0@example.com",
        ] {
            assert!(EmailAddress::parse(text).is_ok(), "{text:?} was refused");
        }
        for text in [
            ".ada@example.com",
            "ada.@example.com",
            "ada..lovelace@example.com",
            ".@example.com",
            "ádá@example.com",
            "ada\"@example.com",
            "\"ada\"@example.com",
            "a(b)@example.com",
            "a,b@example.com",
            "a;b@example.com",
            "a<b>@example.com",
            "a\\b@example.com",
            "a[b]@example.com",
            "a:b@example.com",
            "a\u{0}b@example.com",
        ] {
            assert!(EmailAddress::parse(text).is_err(), "{text:?} was accepted");
        }
    }

    #[test]
    fn text_that_isnt_an_address_is_refused() {
        for text in [
            "",
            "ada",
            "@example.com",
            "ada@",
            "ada@localhost",
            "ada@example..com",
            "ada@-example.com",
            "ada@example-.com",
            "ada lovelace@example.com",
            "ada@exa mple.com",
            "ada@b@example.com",
            "ada@example_com.org",
        ] {
            assert!(EmailAddress::parse(text).is_err(), "{text:?} was accepted");
        }
    }

    #[test]
    fn a_domain_is_ascii_and_an_idn_goes_as_punycode() {
        for text in ["ada@bücher.example", "ada@例え.jp", "ada@exämple.com"] {
            assert!(EmailAddress::parse(text).is_err(), "{text:?} was accepted");
        }
        let punycode = EmailAddress::parse("ada@xn--bcher-kva.example").unwrap();
        assert_eq!(punycode.domain(), "xn--bcher-kva.example");
        assert!(EmailAddress::parse("ada@a-1.example9.com").is_ok());
    }

    #[test]
    fn an_address_over_the_smtp_limit_is_refused() {
        let local = "a".repeat(60);
        let domain = format!("{}.com", "b".repeat(63));
        let long = format!("{local}@{domain}.{domain}.{domain}");
        assert!(long.len() > 254);
        assert!(EmailAddress::parse(&long).is_err());
    }

    #[test]
    fn the_refusal_names_the_text() {
        let error = EmailAddress::parse("ada").unwrap_err();
        assert_eq!(error.to_string(), "\"ada\" isn't an email address");
        let blank = EmailAddress::parse("  ").unwrap_err();
        assert_eq!(blank.to_string(), "an email address can't be blank");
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
