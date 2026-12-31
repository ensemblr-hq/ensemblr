//! Sessions: which Harness runs one, picked from its model id (ADR 0110),
//! and the record every Machine keeps of it (ADR 0113). What a Session
//! said lives in its timeline ([`crate::timeline`]), a local table.

use ensemblr_base::ThinkingLevel;
use serde::{Deserialize, Serialize};

use crate::control::Lineage;
use crate::id::{HarnessSessionId, SessionId, WorktreeId};
use crate::modes::SessionModes;
use crate::plan::PlanRecord;
use crate::timeline::TimelineSeq;

/// The Harness a Session runs on, pinned for its whole life. `Fake` is
/// the scripted Harness the benchmark and the tests drive (phase 5); the
/// daemon offers it only when `ENSEMBLR_FAKE_HARNESS=1`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum HarnessId {
    /// Claude Code.
    ClaudeCode,
    /// Codex.
    Codex,
    /// Pi.
    Pi,
    /// Muse Code.
    Muse,
    /// The fake Harness.
    Fake,
}

impl HarnessId {
    /// Every Harness, in the order the daemon offers them.
    pub const ALL: [Self; 5] = [
        Self::ClaudeCode,
        Self::Codex,
        Self::Pi,
        Self::Muse,
        Self::Fake,
    ];

    /// The word the log, the wire and a model id's prefix use:
    /// `claude-code`, `codex`, `pi`, `muse` or `fake`.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::ClaudeCode => "claude-code",
            Self::Codex => "codex",
            Self::Pi => "pi",
            Self::Muse => "muse",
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
/// events ([`crate::events::WorkspaceEvent::SessionOpened`] and the
/// `Session*` events after it). Whether it runs, and what it said, are this
/// Machine's.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionRecord {
    /// Its Harness.
    pub harness: HarnessId,
    /// The model id it runs on now, `fake/mix-a` say. `None`: the
    /// Harness's own default.
    pub model: Option<String>,
    /// Its thinking level now. `None`: the Harness's own default.
    pub thinking: Option<ThinkingLevel>,
    /// The Harness's id for its conversation, once known: from the open for
    /// Claude Code, Pi and the fake, which take the daemon's; from the
    /// Harness for Codex, which picks its own (Concierge ADR 0087).
    pub harness_session: Option<HarnessSessionId>,
    /// The Harness kept a message of it, so a restart resumes it and never
    /// starts it fresh.
    pub resumable: bool,
    /// The Session it was branched from, and where.
    pub branch_of: Option<BranchOrigin>,
    /// Its chat tab's name, once it has one.
    pub name: Option<String>,
    /// The last entry the user has read, so the unread count is what
    /// follows it.
    pub read_through: TimelineSeq,
    /// It was closed: its Harness doesn't run again until it is reopened.
    pub closed: bool,
    /// When it was last closed, in milliseconds since the Unix epoch, for
    /// the Closed tabs list; `None` while open, or closed before this was
    /// recorded.
    #[serde(default)]
    pub closed_at: Option<i64>,
    /// Its chat tab's place among its Workspace's: a rank as the Board's
    /// ([`crate::board::rank_between`]); tabs sort by `(rank, id)`, so the
    /// empty rank of a tab never moved sorts first, by creation (phase 8).
    #[serde(default)]
    pub rank: String,
    /// Plan Mode and AFK (phase 11): a sub-agent's are its parent's as it
    /// was spawned.
    #[serde(default)]
    pub modes: SessionModes,
    /// Its plan, once it submitted one (phase 11).
    #[serde(default)]
    pub plan: Option<PlanRecord>,
    /// Where it sits in its delegation tree (phase 12).
    #[serde(default)]
    pub lineage: Lineage,
    /// The Child worktree it runs in for its whole life; `None` is the
    /// Workspace's root worktree (ADR 0205).
    #[serde(default)]
    pub worktree: Option<WorktreeId>,
}

impl SessionRecord {
    /// A Session just opened on `harness` with `model`: nothing else known.
    #[must_use]
    pub const fn opened(harness: HarnessId, model: Option<String>) -> Self {
        Self {
            harness,
            model,
            thinking: None,
            harness_session: None,
            resumable: false,
            branch_of: None,
            name: None,
            read_through: TimelineSeq(0),
            closed: false,
            closed_at: None,
            rank: String::new(),
            modes: SessionModes::OFF,
            plan: None,
            lineage: Lineage::ROOT,
            worktree: None,
        }
    }
}

/// Where a Session branch came from: its Session, and the user prompt it
/// was branched at, which it doesn't hold (spec 6).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct BranchOrigin {
    /// The Session it was branched from.
    pub session: SessionId,
    /// The prompt it was branched at: the branch keeps everything before it.
    pub at: TimelineSeq,
}

#[cfg(test)]
mod tests {
    use ensemblr_base::ThinkingLevel;

    use super::{HarnessId, resolve};

    #[test]
    fn muse_decoder_reads_the_fourth_harness() {
        #[derive(serde::Deserialize)]
        struct Record {
            harness: HarnessId,
        }
        let record = serde_json::from_str::<Record>(r#"{"harness":"muse"}"#).unwrap();
        assert_eq!(record.harness, HarnessId::Muse);
        assert_eq!(resolve("muse/ember"), Some((HarnessId::Muse, "ember")));
    }

    #[test]
    fn a_thinking_level_is_written_as_its_word() {
        for level in ThinkingLevel::ALL {
            assert_eq!(
                serde_json::to_value(level).unwrap(),
                serde_json::json!(level.word())
            );
        }
    }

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
