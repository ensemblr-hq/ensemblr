//! Names people give things: Projects, Automations, Machines and the
//! Aliases of Accounts.

use std::error::Error;
use std::fmt;

/// A name the user gave a Project, an Automation, a Machine or an
/// Account, as its Alias.
///
/// Leading and trailing whitespace is trimmed off, and what's left is never
/// empty.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Name(String);

impl Name {
    /// Trims `name` and keeps it.
    ///
    /// # Errors
    ///
    /// [`BlankName`] when nothing is left after trimming.
    pub fn new(name: impl Into<String>) -> Result<Self, BlankName> {
        let name = name.into();
        match name.trim() {
            "" => Err(BlankName),
            trimmed if trimmed.len() == name.len() => Ok(Self(name)),
            trimmed => Ok(Self(trimmed.to_owned())),
        }
    }

    /// The name as text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for Name {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl AsRef<str> for Name {
    fn as_ref(&self) -> &str {
        &self.0
    }
}

/// A name that was empty or only whitespace.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BlankName;

impl fmt::Display for BlankName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a name can't be blank")
    }
}

impl Error for BlankName {}

#[cfg(test)]
mod tests {
    use super::{BlankName, Name};

    #[test]
    fn a_name_is_trimmed() {
        assert_eq!(Name::new("  Taxes 2026 ").unwrap().as_str(), "Taxes 2026");
    }

    #[test]
    fn a_blank_name_is_refused() {
        assert_eq!(Name::new(""), Err(BlankName));
        assert_eq!(Name::new(" \t\n"), Err(BlankName));
    }
}
