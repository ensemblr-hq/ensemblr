//! Checkpoints (phase 11; GLOSSARY; Ensemblr 0.2 ADR 0012): at the start of
//! each turn the daemon records the worktree's files, untracked ones
//! included and ignored ones not, as one private ref, so the user can put
//! them back as unstaged changes. The ref is the record: no table holds
//! checkpoints, and the timeline's `UserPrompt` names its turn.
//!
//! What is pure lives here: the turn's id, the ref's name, and the limits.

use serde::{Deserialize, Serialize};

use crate::id::WorkspaceId;

ensemblr_base::id! {
    /// Identifies a turn's checkpoint: a UUID v7 the daemon picks as the
    /// turn starts, so a Workspace's refs sort by time.
    TurnId
}

crate::id::as_string!(TurnId);

/// Where every checkpoint ref lives (ADR 0107's
/// `refs/ensemblr/checkpoints/*`).
pub const REF_ROOT: &str = "refs/ensemblr/checkpoints";

/// How many checkpoints a Workspace keeps: the newest (Q9).
pub const KEEP: usize = 200;

/// Pruning runs once a Workspace holds more than this many, and leaves
/// [`KEEP`].
pub const PRUNE_AT: usize = 220;

/// The longest a capture may hold a turn back, in milliseconds: past it
/// the turn goes ahead with a `checkpoint_failed` notice (Q10).
pub const CAPTURE_LIMIT_MS: u64 = 2_000;

/// The ref of `workspace`'s checkpoint for `turn`:
/// `refs/ensemblr/checkpoints/<workspace>/<turn>`.
#[must_use]
pub fn ref_name(workspace: WorkspaceId, turn: TurnId) -> String {
    format!("{REF_ROOT}/{workspace}/{turn}")
}

/// The Workspace and turn a checkpoint ref names, if `name` is one. A ref
/// under [`REF_ROOT`] whose Workspace isn't an id (Ensemblr 0.2 wrote its
/// own) is `None`.
#[must_use]
pub fn parse_ref(name: &str) -> Option<(WorkspaceId, TurnId)> {
    let rest = name.strip_prefix(REF_ROOT)?.strip_prefix('/')?;
    let (workspace, turn) = rest.split_once('/')?;
    Some((workspace.parse().ok()?, turn.parse().ok()?))
}

/// Why a turn's checkpoint wasn't recorded: a code (ADR 0115); the
/// daemon's log says more.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CheckpointProblem {
    /// It took longer than [`CAPTURE_LIMIT_MS`].
    TimedOut,
    /// A git command failed.
    Git,
}

#[cfg(test)]
mod tests {
    use super::{TurnId, parse_ref, ref_name};
    use crate::WorkspaceId;

    #[test]
    fn a_checkpoints_ref_names_its_workspace_and_turn() {
        let workspace: WorkspaceId = "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d6e".parse().unwrap();
        let turn: TurnId = "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d6f".parse().unwrap();

        let name = ref_name(workspace, turn);

        assert_eq!(
            name,
            "refs/ensemblr/checkpoints/0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d6e/0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d6f"
        );
        assert_eq!(parse_ref(&name), Some((workspace, turn)));
        assert_eq!(
            parse_ref("refs/ensemblr/checkpoints/workspace-7/turn-3"),
            None
        );
        assert_eq!(parse_ref("refs/ensemblr/archived/x"), None);
    }
}
