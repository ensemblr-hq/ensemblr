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

    /// The note `session` hasn't been told yet; `None` once [`Self::told`]
    /// has marked it, and for a Workspace whose Owned branch is no longer
    /// the successor (the user renamed it, so the note is stale and goes).
    /// It marks nothing: a turn that fails to reach the Harness leaves the
    /// note for the next one.
    ///
    /// # Arguments
    ///
    /// * `workspace` - The Workspace the Session works in.
    /// * `session` - The Session whose turn starts.
    /// * `owned` - The Workspace's Owned branch now.
    pub(crate) fn peek(
        &self,
        workspace: WorkspaceId,
        session: SessionId,
        owned: &str,
    ) -> Option<Note> {
        let mut notes = lock(&self.by_workspace);
        let continuation = notes.get(&workspace)?;
        if continuation.note.branch != owned {
            notes.remove(&workspace);
            return None;
        }
        (!continuation.told.contains(&session)).then(|| continuation.note.clone())
    }

    /// Marks that `session` has had `workspace`'s note, once its turn
    /// reached the Harness.
    ///
    /// # Arguments
    ///
    /// * `workspace` - The Workspace the Session works in.
    /// * `session` - The Session that was told.
    pub(crate) fn told(&self, workspace: WorkspaceId, session: SessionId) {
        if let Some(continuation) = lock(&self.by_workspace).get_mut(&workspace) {
            continuation.told.insert(session);
        }
    }
}

/// The branch notes of one turn's brief, owned so the brief can borrow them.
#[derive(Debug, Default)]
pub(crate) struct BranchNotes {
    /// The Continue note this Session hasn't had.
    note: Option<Note>,
    /// The Workspace the note belongs to, for [`Continued::told`].
    pub(crate) workspace: Option<WorkspaceId>,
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
/// Continue note goes to a root only, and is spent by
/// [`Continued::told`] once the turn is sent.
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
        .then(|| shared.agent.continued.peek(workspace, session, &owned))
        .flatten();
    BranchNotes {
        workspace: note.is_some().then_some(workspace),
        note,
        mismatch: mismatch(shared, workspace, owned),
    }
}

/// The Owned branch and the branch `workspace`'s worktree is on, when they
/// differ and Ensemblr isn't the one moving it.
///
/// A rename moves git's branch first and the record after, under the
/// Workspace's lock, and the first message's runs beside its own turn. So a
/// difference counts only when, after `HEAD` was read, nobody holds that
/// lock (a rename under way) and the record still names `owned` (one that
/// ended in between). A true mismatch behind another operation is told the
/// next turn.
///
/// # Arguments
///
/// * `shared` - The daemon's state.
/// * `workspace` - The Workspace whose worktree is compared.
/// * `owned` - Its Owned branch, read before this call.
fn mismatch(shared: &Shared, workspace: WorkspaceId, owned: String) -> Option<(String, String)> {
    let checked_out = workspaces::checked_out_branch(shared, workspace)?;
    if checked_out == owned || shared.state.workspace_busy(workspace) {
        return None;
    }
    let still_owned = shared
        .state
        .records()
        .workspaces
        .get(&workspace)
        .is_some_and(|entry| entry.workspace.branch.as_str() == owned);
    still_owned.then_some((owned, checked_out))
}

/// The Workspace `session` works in and its Owned branch.
pub(crate) fn owner(shared: &Shared, session: SessionId) -> Option<(WorkspaceId, String)> {
    let records = shared.state.records();
    records.session(session).map(|(entry, _)| {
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

    use super::{Continued, Note, mismatch};
    use crate::control::ops::workspace::tests::fixture::Fixture;
    use crate::workspaces;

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

    #[tokio::test(flavor = "multi_thread")]
    async fn a_rename_that_ended_since_the_record_was_read_is_no_mismatch() {
        let fixture = Fixture::new().await;
        let before = workspaces::checked_out_branch(&fixture.shared, fixture.workspace).unwrap();
        workspaces::rename(
            &fixture.shared,
            fixture.workspace,
            None,
            Some("see-readme-md".to_owned()),
        )
        .await
        .unwrap();
        assert_eq!(mismatch(&fixture.shared, fixture.workspace, before), None);
    }

    #[test]
    fn each_session_is_told_once() {
        let continued = Continued::default();
        let (workspace, first, second) = (workspace(), session(), session());
        continued.record(workspace, note("bach-v1"));
        assert_eq!(
            continued.peek(workspace, first, "bach-v1"),
            Some(note("bach-v1"))
        );
        continued.told(workspace, first);
        assert_eq!(continued.peek(workspace, first, "bach-v1"), None);
        assert_eq!(
            continued.peek(workspace, second, "bach-v1"),
            Some(note("bach-v1"))
        );
    }

    #[test]
    fn a_turn_that_never_reached_the_harness_leaves_the_note_for_the_next() {
        let continued = Continued::default();
        let (workspace, session) = (workspace(), session());
        continued.record(workspace, note("bach-v1"));
        assert!(continued.peek(workspace, session, "bach-v1").is_some());
        assert!(continued.peek(workspace, session, "bach-v1").is_some());
    }

    #[test]
    fn a_renamed_branch_makes_the_note_stale() {
        let continued = Continued::default();
        let (workspace, session) = (workspace(), session());
        continued.record(workspace, note("bach-v1"));
        assert_eq!(continued.peek(workspace, session, "other"), None);
        assert_eq!(continued.peek(workspace, session, "bach-v1"), None);
    }

    #[test]
    fn a_second_continue_tells_everyone_again() {
        let continued = Continued::default();
        let (workspace, session) = (workspace(), session());
        continued.record(workspace, note("bach-v1"));
        continued.told(workspace, session);
        assert!(continued.peek(workspace, session, "bach-v1").is_none());
        continued.record(workspace, note("bach-v2"));
        assert!(continued.peek(workspace, session, "bach-v2").is_some());
    }
}
