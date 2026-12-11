//! What the per-turn brief says about a Workspace's branch (ADR 0243):
//! that Continue moved it onto a successor, told once to each Session, and
//! that the worktree's `HEAD` is on another branch than the Workspace's,
//! told every turn it is.
//!
//! The Continue note lives in memory, beside what a restore leaves for the
//! next turn ([`crate::checkpoints::take_restored`]): nothing is stored, a
//! daemon that restarts forgets it, and the mismatch note, which reads the
//! worktree afresh each turn, still catches an agent that left the branch.

use std::collections::{HashMap, HashSet};
use std::sync::Mutex;

use ensemblr_core::{SessionId, WorkspaceId};
use ensemblr_policy::Role;
use ensemblr_policy::brief::{BranchMismatch, ContinuedBrief};

use crate::shared::Shared;
use crate::state::lock;
use crate::workspaces;

/// What Continue left for the Sessions of the Workspaces it moved.
#[derive(Debug, Default)]
pub(crate) struct Continued {
    /// Each continued Workspace's note and who has read it.
    by_workspace: Mutex<HashMap<WorkspaceId, Continuation>>,
}

/// One Continue, as the Sessions are told.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Note {
    /// The successor branch.
    pub(crate) branch: String,
    /// The Base branch it was cut from; `None` when it forked from the old
    /// branch's `HEAD`.
    pub(crate) base: Option<String>,
    /// The number of the request that merged.
    pub(crate) previous: Option<u64>,
}

/// A [`Note`] and the Sessions that have had it.
#[derive(Debug)]
struct Continuation {
    note: Note,
    told: HashSet<SessionId>,
}

impl Continued {
    /// Remembers that `workspace` continued, replacing an earlier Continue's
    /// note: every Session is told again.
    pub(crate) fn record(&self, workspace: WorkspaceId, note: Note) {
        lock(&self.by_workspace).insert(
            workspace,
            Continuation {
                note,
                told: HashSet::new(),
            },
        );
    }

    /// The note `session` hasn't had yet, once; `None` after it, and for a
    /// Workspace whose Owned branch is no longer the successor (the user
    /// renamed it, so the note is stale and goes).
    ///
    /// # Arguments
    ///
    /// * `workspace` - The Workspace the Session works in.
    /// * `session` - The Session whose turn starts.
    /// * `owned` - The Workspace's Owned branch now.
    pub(crate) fn take(
        &self,
        workspace: WorkspaceId,
        session: SessionId,
        owned: &str,
    ) -> Option<Note> {
        let mut notes = lock(&self.by_workspace);
        let continuation = notes.get_mut(&workspace)?;
        if continuation.note.branch != owned {
            notes.remove(&workspace);
            return None;
        }
        continuation
            .told
            .insert(session)
            .then(|| continuation.note.clone())
    }
}

/// The branch notes of one turn's brief, owned so the brief can borrow them.
#[derive(Debug, Default)]
pub(crate) struct BranchNotes {
    /// The Continue note this Session hasn't had.
    note: Option<Note>,
    /// The Owned branch and the branch `HEAD` is on, when they differ.
    mismatch: Option<(String, String)>,
}

impl BranchNotes {
    /// The Continue note for the brief.
    pub(crate) fn continued(&self) -> Option<ContinuedBrief<'_>> {
        self.note.as_ref().map(|note| ContinuedBrief {
            branch: &note.branch,
            base: note.base.as_deref(),
            previous: note.previous,
        })
    }

    /// The mismatch note for the brief.
    pub(crate) fn mismatch(&self) -> Option<BranchMismatch<'_>> {
        self.mismatch
            .as_ref()
            .map(|(owned, checked_out)| BranchMismatch { owned, checked_out })
    }
}

/// The branch notes of `session`'s next turn. A Session in a Child
/// worktree gets none, since its branch is its own (ADR 0206); the
/// Continue note goes to a root only, and is spent here.
///
/// # Arguments
///
/// * `shared` - The daemon's state.
/// * `session` - The Session whose turn starts.
/// * `role` - Its role.
/// * `in_root_worktree` - It works in its Workspace's own worktree.
pub(crate) fn notes(
    shared: &Shared,
    session: SessionId,
    role: Role,
    in_root_worktree: bool,
) -> BranchNotes {
    let Some((workspace, owned)) = in_root_worktree.then(|| owner(shared, session)).flatten()
    else {
        return BranchNotes::default();
    };
    let note = (role == Role::Root)
        .then(|| shared.agent.continued.take(workspace, session, &owned))
        .flatten();
    let mismatch = workspaces::checked_out_branch(shared, workspace)
        .filter(|checked_out| *checked_out != owned)
        .map(|checked_out| (owned, checked_out));
    BranchNotes { note, mismatch }
}

/// The Workspace `session` works in and its Owned branch.
pub(crate) fn owner(shared: &Shared, session: SessionId) -> Option<(WorkspaceId, String)> {
    let records = shared.state.records();
    records
        .workspaces
        .values()
        .find(|entry| entry.workspace.sessions.contains_key(&session))
        .map(|entry| {
            (
                entry.workspace.id,
                entry.workspace.branch.as_str().to_owned(),
            )
        })
}

#[cfg(test)]
mod tests {
    use ensemblr_core::{SessionId, WorkspaceId};
    use uuid::Uuid;

    use super::{Continued, Note};

    fn workspace() -> WorkspaceId {
        WorkspaceId::from_uuid(Uuid::now_v7())
    }

    fn session() -> SessionId {
        SessionId::from_uuid(Uuid::now_v7())
    }

    fn note(branch: &str) -> Note {
        Note {
            branch: branch.to_owned(),
            base: Some("main".to_owned()),
            previous: Some(112),
        }
    }

    #[test]
    fn each_session_is_told_once() {
        let continued = Continued::default();
        let (workspace, first, second) = (workspace(), session(), session());
        continued.record(workspace, note("bach-v1"));
        assert_eq!(
            continued.take(workspace, first, "bach-v1"),
            Some(note("bach-v1"))
        );
        assert_eq!(continued.take(workspace, first, "bach-v1"), None);
        assert_eq!(
            continued.take(workspace, second, "bach-v1"),
            Some(note("bach-v1"))
        );
    }

    #[test]
    fn a_renamed_branch_makes_the_note_stale() {
        let continued = Continued::default();
        let (workspace, session) = (workspace(), session());
        continued.record(workspace, note("bach-v1"));
        assert_eq!(continued.take(workspace, session, "other"), None);
        assert_eq!(continued.take(workspace, session, "bach-v1"), None);
    }

    #[test]
    fn a_second_continue_tells_everyone_again() {
        let continued = Continued::default();
        let (workspace, session) = (workspace(), session());
        continued.record(workspace, note("bach-v1"));
        assert!(continued.take(workspace, session, "bach-v1").is_some());
        continued.record(workspace, note("bach-v2"));
        assert!(continued.take(workspace, session, "bach-v2").is_some());
    }
}
