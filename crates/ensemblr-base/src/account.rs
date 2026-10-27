//! The email address an Account on a Sync server is known by (ADR 0065).

use std::error::Error;
use std::fmt;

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

#[cfg(test)]
mod tests {
    use super::EmailAddress;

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
}
