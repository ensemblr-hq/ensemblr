//! The per-turn preamble: the only channel that tells an agent its modes,
//! since a Harness's system prompt is fixed when it starts and the modes
//! move per turn (Ensemblr 0.2 ADR 0057, 0060). The daemon gathers
//! [`BriefFacts`] for each turn it starts and wraps the user's prompt in
//! [`preamble`]'s blocks with [`compose_turn`].
//!
//! The blocks, each `None` when it has nothing to say:
//!
//! - Plan Mode: read and plan, then submit the whole plan with the submit
//!   tool as the caller holds it; on Codex and Pi, until phase 12 serves
//!   `exit_plan_mode`, end the turn with the plan as the message (Q2).
//! - Approved: the user approved the plan at its path; implement it. Once,
//!   on the turn Approve starts.
//! - Refining: revise, then submit the whole plan again.
//! - AFK: the directive, and the delivery loop (the plan's §1.3), written
//!   fresh in `brief/*.md` (`include_str!`), its `{tool:x}` rendered by
//!   [`crate::Spelling`]; per role and delegation mechanism.
//! - Linked directories: read-only references, not copies, not a new
//!   working directory, no permission to edit.
//! - Restored: the user restored the workspace's files to before turn N.
//!   Once.
//!
//! A brief that can't be built is sent empty: enforcement never depends on
//! it (Ensemblr 0.2 ADR 0044 §2).

use std::path::PathBuf;

use ensemblr_core::modes::SessionModes;
use ensemblr_core::plan::PlanRecord;

use crate::gate::{Role, Spelling};

/// How a root delegates (phase 12): through Ensemblr's control layer, or
/// the Harness's own sub-agents. The delivery loop names the tools each
/// holds.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum Mechanism {
    /// Ensemblr's `start_conversation` and `wait_for_agents`.
    Ensemblr,
    /// The Harness's own sub-agents: until phase 12, every Session's.
    #[default]
    Native,
}

/// What a turn's preamble is made from.
#[derive(Debug, Clone, Copy)]
pub struct BriefFacts<'a> {
    /// The Session's modes now.
    pub modes: SessionModes,
    /// Its role.
    pub role: Role,
    /// How it spells the control tools.
    pub spelling: Spelling,
    /// How it delegates.
    pub mechanism: Mechanism,
    /// Its plan, if it has submitted one: refining asks for the whole plan
    /// again.
    pub plan: Option<&'a PlanRecord>,
    /// The plan the user approved for this turn, by its path in the
    /// worktree: once, on the turn Approve starts.
    pub approved: Option<&'a str>,
    /// Its linked directories.
    pub linked: &'a [PathBuf],
    /// The turn the user restored the files to before: once, on the next
    /// turn.
    pub restored: Option<u32>,
}

/// The preamble of a turn with `facts`: every block that has something to
/// say, in the order of this module's doc, or `None` when none has.
#[must_use]
pub fn preamble(facts: &BriefFacts<'_>) -> Option<String> {
    let _ = facts;
    // shortcut: step 0 says nothing, so a turn's text is the prompt as
    // before; Builder A writes the blocks.
    None
}

/// What the Harness is sent for a turn: `prompt` (the message the user
/// sent, composed with its attachments) after the preamble. Without one it
/// is `prompt`, byte for byte.
#[must_use]
pub fn compose_turn(preamble: Option<&str>, prompt: &str) -> String {
    match preamble {
        None => prompt.to_owned(),
        Some(preamble) => format!("{preamble}\n\n{prompt}"),
    }
}

#[cfg(test)]
mod tests {
    use super::compose_turn;

    #[test]
    fn a_turn_without_a_preamble_is_its_prompt() {
        assert_eq!(compose_turn(None, "fix it"), "fix it");
        assert!(compose_turn(Some("Plan Mode is on."), "fix it").ends_with("fix it"));
    }
}
