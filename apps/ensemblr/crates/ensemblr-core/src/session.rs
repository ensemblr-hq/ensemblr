//! Sessions: which Harness runs one, picked from its model id (ADR 0110),
//! and the record every Machine keeps of it (ADR 0113). What a Session
//! said lives in its timeline ([`crate::timeline`]), a local table.

use serde::{Deserialize, Serialize};

/// The Harness a Session runs on, pinned for its whole life. `Fake` is
/// the scripted Harness the benchmark and the tests drive (phase 5); the
/// daemon offers it only when `ENSEMBLR_NEXT_FAKE_HARNESS=1`
/// ([`crate::env::FAKE_HARNESS`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum HarnessId {
    /// Claude Code.
    ClaudeCode,
    /// Codex.
    Codex,
    /// Pi.
    Pi,
    /// The fake Harness.
    Fake,
}

impl HarnessId {
    /// Every Harness, in the order the daemon offers them.
    pub const ALL: [Self; 4] = [Self::ClaudeCode, Self::Codex, Self::Pi, Self::Fake];

    /// The word the log, the wire and a model id's prefix use:
    /// `claude-code`, `codex`, `pi` or `fake`.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::ClaudeCode => "claude-code",
            Self::Codex => "codex",
            Self::Pi => "pi",
            Self::Fake => "fake",
        }
    }
}

/// The Harness a model id names, and the model it passes that Harness:
/// `fake/mix-a` is `(Fake, "mix-a")`. `None` for an id without a known
/// Harness word, a slash, and a model after it.
///
/// A stopgap until phase 6 looks model ids up in the catalogue (ADR 0110).
#[must_use]
pub fn resolve(model: &str) -> Option<(HarnessId, &str)> {
    let (word, rest) = model.split_once('/')?;
    let harness = HarnessId::ALL
        .into_iter()
        .find(|harness| harness.word() == word)?;
    (!rest.is_empty()).then_some((harness, rest))
}

/// A Session as every Machine knows it, folded from its Workspace's
/// events ([`crate::events::WorkspaceEvent::SessionOpened`]). Whether it
/// runs, and what it said, are this Machine's.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionRecord {
    /// Its Harness.
    pub harness: HarnessId,
    /// The model id it was opened with, `fake/mix-a` say.
    pub model: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::{HarnessId, resolve};

    #[test]
    fn a_model_id_names_its_harness_before_the_slash() {
        assert_eq!(resolve("fake/mix-a"), Some((HarnessId::Fake, "mix-a")));
        assert_eq!(
            resolve("claude-code/opus"),
            Some((HarnessId::ClaudeCode, "opus"))
        );
        assert_eq!(
            resolve("pi/mistral/large"),
            Some((HarnessId::Pi, "mistral/large"))
        );
    }

    #[test]
    fn a_model_id_without_a_known_harness_or_model_names_none() {
        for unknown in ["mix-a", "fake/", "vibe/mix-a", "/mix-a", ""] {
            assert_eq!(resolve(unknown), None, "{unknown:?}");
        }
    }

    #[test]
    fn a_harness_is_written_as_its_word() {
        for harness in HarnessId::ALL {
            assert_eq!(
                serde_json::to_value(harness).unwrap(),
                serde_json::json!(harness.word())
            );
        }
    }
}
