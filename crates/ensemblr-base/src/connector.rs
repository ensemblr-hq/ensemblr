//! Connector settings: what Tasks may do with a Connector, the MCP server
//! Claude Code would load (ADR 0056).

use std::fmt;

/// The prefix Concierge gives an app of the user's Codex account, which
/// Codex reaches through its `codex_apps` server (ADR 0096).
pub const CODEX_APP_PREFIX: &str = "Codex ";

/// What Tasks may do with a Connector.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ConnectorSetting {
    /// Claude uses it, and the Task's Approval mode applies as to any other
    /// tool.
    Allowed,
    /// Claude uses it, and every call asks the user first, even in Auto.
    AskFirst,
    /// Claude doesn't get it: the server doesn't start and its tools are
    /// gone.
    Off,
}

impl ConnectorSetting {
    /// Every setting, the most open first.
    pub const ALL: [Self; 3] = [Self::Allowed, Self::AskFirst, Self::Off];

    /// The word the CLI and the wire take: `allowed`, `ask` or `off`.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Allowed => "allowed",
            Self::AskFirst => "ask",
            Self::Off => "off",
        }
    }

    /// The setting called `word`, or `None` for a word it isn't.
    #[must_use]
    pub fn from_word(word: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|setting| setting.word() == word)
    }

    /// Whether Claude gets the Connector at all.
    #[must_use]
    pub const fn loads(self) -> bool {
        !matches!(self, Self::Off)
    }

    /// Whether this setting lets Claude do at least what `other` does:
    /// Allowed is the most open, then Ask first, then Off.
    #[must_use]
    pub const fn is_as_open_as(self, other: Self) -> bool {
        self.openness() >= other.openness()
    }

    /// How open the setting is, the higher the more.
    const fn openness(self) -> u8 {
        match self {
            Self::Allowed => 2,
            Self::AskFirst => 1,
            Self::Off => 0,
        }
    }
}

impl fmt::Display for ConnectorSetting {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Allowed => "Allowed",
            Self::AskFirst => "Ask first",
            Self::Off => "Off",
        })
    }
}

#[cfg(test)]
mod tests {
    use super::ConnectorSetting;

    #[test]
    fn settings_have_words_the_cli_takes() {
        for setting in ConnectorSetting::ALL {
            assert_eq!(ConnectorSetting::from_word(setting.word()), Some(setting));
        }
        assert_eq!(ConnectorSetting::from_word("ask first"), None);
        assert_eq!(ConnectorSetting::AskFirst.to_string(), "Ask first");
        assert!(!ConnectorSetting::Off.loads());
        assert!(ConnectorSetting::AskFirst.loads());
    }

    #[test]
    fn allowed_is_the_most_open_setting_and_off_the_least() {
        use ConnectorSetting::{Allowed, AskFirst, Off};
        assert!(Allowed.is_as_open_as(AskFirst));
        assert!(AskFirst.is_as_open_as(Off));
        assert!(Off.is_as_open_as(Off));
        assert!(!AskFirst.is_as_open_as(Allowed));
        assert!(!Off.is_as_open_as(AskFirst));
    }
}
