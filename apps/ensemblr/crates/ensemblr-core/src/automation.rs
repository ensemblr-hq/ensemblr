//! Project automations (ADR 0250, 0275): a command or an issue pickup a
//! repository's committed `.ensemblr/settings.toml` declares, which the daemon
//! runs on an interval once the user turns it on. This module holds the pure
//! half: what an automation is called ([`AutomationName`]), which run of which
//! automation a Session was started by ([`AutomationRef`]), the declaration
//! ([`declaration`]), pickup's rules ([`pickup`]), the interval rule
//! ([`interval`]) and what a row shows ([`state`]). The daemon fires them;
//! nothing here reads a clock or a file.

use std::fmt;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::{AutomationRunId, ProjectId};

pub mod declaration;
pub mod interval;
pub mod pickup;
pub mod state;

/// The most characters an automation's name has.
pub const NAME_MAX: usize = 64;

/// Why a string isn't an automation's name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum AutomationNameProblem {
    /// The name is empty.
    #[error("an automation's name is empty")]
    Empty,
    /// The name is longer than [`NAME_MAX`] characters.
    #[error("an automation's name is at most {NAME_MAX} characters")]
    TooLong,
    /// The name holds something but ASCII letters, digits and hyphens.
    #[error("an automation's name holds only letters, digits and hyphens")]
    BadCharacter,
}

/// An automation's name, the key of its `[automations.<name>]` table:
/// 1 to [`NAME_MAX`] ASCII letters, digits and hyphens. Held inline, so it
/// is `Copy` and a delegation tree's lineage can carry it.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct AutomationName {
    len: u8,
    bytes: [u8; NAME_MAX],
}

impl AutomationName {
    /// The name `text` spells.
    ///
    /// # Errors
    ///
    /// [`AutomationNameProblem`] naming what is wrong with `text`.
    pub fn new(text: &str) -> Result<Self, AutomationNameProblem> {
        let raw = text.as_bytes();
        if raw.is_empty() {
            return Err(AutomationNameProblem::Empty);
        }
        if !raw
            .iter()
            .all(|byte| byte.is_ascii_alphanumeric() || *byte == b'-')
        {
            return Err(AutomationNameProblem::BadCharacter);
        }
        let len = u8::try_from(raw.len())
            .ok()
            .filter(|len| usize::from(*len) <= NAME_MAX)
            .ok_or(AutomationNameProblem::TooLong)?;
        let mut bytes = [0; NAME_MAX];
        for (slot, byte) in bytes.iter_mut().zip(raw) {
            *slot = *byte;
        }
        Ok(Self { len, bytes })
    }

    /// The name as text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        self.bytes
            .get(..usize::from(self.len))
            .and_then(|used| std::str::from_utf8(used).ok())
            .unwrap_or_default()
    }
}

impl fmt::Display for AutomationName {
    /// Writes the name as plain text, padded to the width the caller asks for.
    ///
    /// # Errors
    ///
    /// Whatever `formatter` fails with.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.pad(self.as_str())
    }
}

impl fmt::Debug for AutomationName {
    /// Writes `AutomationName("name")`.
    ///
    /// # Errors
    ///
    /// Whatever `formatter` fails with.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "AutomationName({:?})", self.as_str())
    }
}

impl std::str::FromStr for AutomationName {
    type Err = AutomationNameProblem;

    /// Parses `text` as an automation name, as [`AutomationName::new`] does.
    ///
    /// # Errors
    ///
    /// The [`AutomationNameProblem`] `new` finds.
    fn from_str(text: &str) -> Result<Self, Self::Err> {
        Self::new(text)
    }
}

impl Serialize for AutomationName {
    /// Writes the name as a string.
    ///
    /// # Errors
    ///
    /// Whatever `serializer` fails with.
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.as_str())
    }
}

impl<'de> Deserialize<'de> for AutomationName {
    /// Reads a string and validates it as a name.
    ///
    /// # Errors
    ///
    /// The deserializer's, or the name's own problem as a custom error.
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        Self::new(&text).map_err(serde::de::Error::custom)
    }
}

/// Which run of which automation started a root Session, recorded in its
/// lineage so the app can say so (ADR 0251).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct AutomationRef {
    /// The Project that declares the automation.
    pub project: ProjectId,
    /// The automation's name.
    pub automation: AutomationName,
    /// The run that started the Session.
    pub run: AutomationRunId,
    /// An issue pickup started it (ADR 0275). Left out when not, so a
    /// Session a command automation started writes what it always wrote.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub pickup: bool,
}

#[cfg(test)]
mod tests {
    use super::{AutomationName, AutomationNameProblem, AutomationRef, NAME_MAX};

    #[test]
    fn only_a_pickup_writes_that_it_is_one() -> Result<(), serde_json::Error> {
        let old = concat!(
            r#"{"project":"00000000-0000-0000-0000-000000000001","#,
            r#""automation":"triage","#,
            r#""run":"00000000-0000-0000-0000-000000000002"}"#,
        );
        let read: AutomationRef = serde_json::from_str(old)?;
        assert!(!read.pickup);
        assert_eq!(serde_json::to_string(&read)?, old);
        let picked = AutomationRef {
            pickup: true,
            ..read
        };
        let written = serde_json::to_string(&picked)?;
        assert!(written.ends_with(r#","pickup":true}"#), "{written}");
        assert_eq!(serde_json::from_str::<AutomationRef>(&written)?, picked);
        Ok(())
    }

    #[test]
    fn a_name_is_letters_digits_and_hyphens() {
        for good in ["factory-dispatch", "A1", "-", "x".repeat(NAME_MAX).as_str()] {
            assert_eq!(
                AutomationName::new(good).map(|name| name.to_string()),
                Ok(good.to_owned())
            );
        }
        assert_eq!(AutomationName::new(""), Err(AutomationNameProblem::Empty));
        for bad in ["a b", "a_b", "a.b", "é", "a/b"] {
            assert_eq!(
                AutomationName::new(bad),
                Err(AutomationNameProblem::BadCharacter),
                "{bad}"
            );
        }
        assert_eq!(
            AutomationName::new(&"x".repeat(NAME_MAX + 1)),
            Err(AutomationNameProblem::TooLong)
        );
    }

    #[test]
    fn a_name_is_written_and_read_as_its_string() {
        let name =
            AutomationName::new("factory-dispatch").unwrap_or_else(|error| panic!("{error}"));
        let json = serde_json::to_string(&name).unwrap_or_default();
        assert_eq!(json, "\"factory-dispatch\"");
        assert_eq!(
            serde_json::from_str::<AutomationName>(&json).ok(),
            Some(name)
        );
        assert!(serde_json::from_str::<AutomationName>("\"a b\"").is_err());
    }
}
