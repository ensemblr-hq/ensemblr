//! What `Apply` made, kept in the ledger *before* each thing is made, so a
//! `Discard` (or `recover`, after a crash) undoes exactly that and nothing
//! the target had before (ADR 0194, §5).

use std::path::{Path, PathBuf};

use ensemblr_core::{BranchName, ProjectId, WorkspaceId};
use serde::{Deserialize, Serialize};

use crate::shared::Shared;

/// A transcript `Apply` put in place.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Placed {
    /// Where it is now.
    pub(super) dest: PathBuf,
    /// Whether a file was already there: a move back. If so, its copy is in
    /// `backup` once the placing began.
    pub(super) had: bool,
    /// The copy of the file that was there, in the staging directory.
    pub(super) backup: PathBuf,
}

/// The worktree `Apply` chose for the Workspace.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Chosen {
    pub(super) path: PathBuf,
    pub(super) slug: String,
    /// The port chosen at Apply. Commit chooses again under
    /// `PORT_CHOICE` and records that one, so this one is read by nothing;
    /// it stays so a Move kept by an older daemon still reads back.
    pub(super) port: u16,
}

/// Everything `Apply` made or will make next.
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Created {
    /// Local work still owed after recording; absent in older releases.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) finish: Option<super::finish::Finish>,
    /// The target's Project.
    pub(super) project: Option<ProjectId>,
    /// Its checkout, where git runs.
    pub(super) root: Option<PathBuf>,
    /// The worktree's place and port.
    pub(super) chosen: Option<Chosen>,
    /// Git may have added the worktree: set before it is asked to.
    pub(super) worktree_may_exist: bool,
    /// The branch, and whether the clone had it before.
    pub(super) branch: Option<BranchName>,
    pub(super) branch_existed: bool,
    #[serde(default)]
    pub(super) branch_before: Option<String>,
    #[serde(default)]
    pub(super) branch_applied: Option<String>,
    /// The refs the bundle carries that the clone didn't have.
    pub(super) refs_new: Vec<String>,
    /// The transcripts placed.
    pub(super) transcripts: Vec<Placed>,
}

impl Created {
    /// The ledger's text for it.
    pub(super) fn to_json(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }

    /// From the ledger's text; empty when nothing was made yet.
    pub(super) fn from_json(text: &str) -> Self {
        if text.is_empty() {
            return Self::default();
        }
        serde_json::from_str(text).unwrap_or_else(|error| {
            tracing::error!(%error, "a Move's list of what it made doesn't read");
            Self::default()
        })
    }

    /// The worktree, once chosen.
    pub(super) fn worktree(&self) -> Option<&Path> {
        self.chosen.as_ref().map(|chosen| chosen.path.as_path())
    }
}

/// Removes what `created` lists, in reverse: the transcripts put back as they
/// were, the branch and refs this Move made, the worktree. Never touches a
/// ref or a branch the clone had before, and never a worktree it didn't
/// make. Logs what it can't undo and carries on; answers whether every
/// transcript was put back.
pub(super) async fn undo(shared: &Shared, workspace: WorkspaceId, created: &Created) -> bool {
    let mut restored = true;
    for placed in created.transcripts.iter().rev() {
        if let Err(error) = put_back(placed) {
            tracing::warn!(%error, path = %placed.dest.display(), "couldn't put a transcript back");
            restored = false;
        }
    }
    let (Some(root), Some(path)) = (created.root.as_deref(), created.worktree()) else {
        return restored;
    };
    let config = &shared.config;
    let Some(project) = created.project else {
        return restored;
    };
    let project_lock = shared.state.project_lock(project);
    let _held = project_lock.lock().await;
    if created.worktree_may_exist {
        if path.exists()
            && let Err(failure) = crate::git::cli::worktree_remove(config, root, path).await
        {
            tracing::warn!(%failure, path = %path.display(), "couldn't remove a half-applied worktree");
        }
        if path.exists()
            && path.starts_with(crate::root::places(shared).workspaces())
            && let Err(error) = std::fs::remove_dir_all(path)
        {
            tracing::warn!(%error, path = %path.display(), "couldn't clear a half-applied worktree");
        }
        if let Err(failure) = crate::git::cli::worktree_prune(config, root).await {
            tracing::warn!(%failure, "couldn't prune worktrees");
        }
    }
    // A journal written before `run_apply` vetted the names may hold any.
    for name in created
        .refs_new
        .iter()
        .filter(|name| crate::workspace_bundle::allowed(workspace, name))
    {
        if let Err(failure) = crate::git::cli::delete_ref(config, root, name).await {
            tracing::warn!(%failure, name, "couldn't remove a ref a Move made");
        }
    }
    if let (Some(branch), Some(before), Some(applied)) = (
        &created.branch,
        &created.branch_before,
        &created.branch_applied,
    ) {
        let name = format!("refs/heads/{branch}");
        if crate::git::cli::rev_parse(config, root, &name)
            .await
            .ok()
            .flatten()
            .as_ref()
            == Some(applied)
            && let Err(failure) =
                crate::git::cli::update_ref(config, root, &name, before, Some(applied)).await
        {
            tracing::warn!(%failure, %branch, "couldn't restore the branch before a Move");
        }
    }
    if let Some(branch) = created.branch.as_ref().filter(|_| !created.branch_existed) {
        let name = format!("refs/heads/{branch}");
        let there = crate::git::cli::rev_parse(config, root, &name).await;
        if matches!(there, Ok(Some(_)))
            && let Err(failure) = crate::git::cli::branch_delete(config, root, branch).await
        {
            tracing::warn!(%failure, %branch, "couldn't delete the branch a Move made");
        }
    }
    restored
}

/// Copies the original transcript into its recovery backup.
pub(super) fn backup(placed: &Placed, input: &mut impl std::io::Read) -> std::io::Result<()> {
    let root = placed
        .backup
        .parent()
        .ok_or_else(|| std::io::Error::other("backup has no directory"))?;
    super::place::place_at(root, &placed.backup, 0o600, |out| {
        std::io::copy(input, out)?;
        out.sync_all()
    })?;
    std::fs::File::open(root)?.sync_all()
}

/// Puts a transcript back as it was before the Move: the old file where
/// there was one, nothing where there wasn't. The old file is restored through
/// a temporary file and a rename, so a failure leaves the backup in place.
fn put_back(placed: &Placed) -> std::io::Result<()> {
    if !placed.had {
        return match std::fs::remove_file(&placed.dest) {
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
            other => other,
        };
    }
    if !placed.backup.exists() {
        // The placing never got as far as the backup: the file is as it was.
        return Ok(());
    }
    let parent = placed
        .dest
        .parent()
        .ok_or_else(|| std::io::Error::other("transcript has no directory"))?;
    super::place::place_at(parent, &placed.dest, 0o600, |out| {
        std::io::copy(&mut std::fs::File::open(&placed.backup)?, out)?;
        out.sync_all()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_was_made_reads_back_and_a_blank_ledger_is_empty() {
        let created = Created {
            refs_new: vec!["refs/ensemblr/checkpoints/x/1".to_owned()],
            branch_existed: true,
            ..Created::default()
        };
        assert_eq!(Created::from_json(&created.to_json()), created);
        assert_eq!(Created::from_json(""), Created::default());
    }

    #[test]
    fn a_transcript_is_put_back_where_it_was_replaced_and_removed_where_it_was_new() {
        let directory = tempfile::tempdir().unwrap();
        let (old, new, backup) = (
            directory.path().join("old.jsonl"),
            directory.path().join("new.jsonl"),
            directory.path().join("backup"),
        );
        std::fs::write(&backup, "the original").unwrap();
        std::fs::write(&old, "moved in").unwrap();
        std::fs::write(&new, "moved in").unwrap();
        put_back(&Placed {
            dest: old.clone(),
            had: true,
            backup,
        })
        .unwrap();
        put_back(&Placed {
            dest: new.clone(),
            had: false,
            backup: directory.path().join("none"),
        })
        .unwrap();
        assert_eq!(std::fs::read_to_string(&old).unwrap(), "the original");
        assert!(!new.exists());
        // A placing that never made its backup leaves the old file alone.
        put_back(&Placed {
            dest: old.clone(),
            had: true,
            backup: directory.path().join("never-made"),
        })
        .unwrap();
        assert_eq!(std::fs::read_to_string(&old).unwrap(), "the original");
    }

    #[test]
    fn a_failed_put_back_answers_err_and_keeps_the_backup() {
        let dir = tempfile::tempdir().unwrap();
        let placed = Placed {
            dest: dir.path().join("missing-dir").join("t.jsonl"),
            had: true,
            backup: dir.path().join("backup"),
        };
        std::fs::write(&placed.backup, "the original").unwrap();
        // A folder where the file belongs is refused by the atomic restore.
        std::fs::create_dir(dir.path().join("missing-dir")).unwrap();
        std::fs::create_dir(&placed.dest).unwrap();
        assert!(put_back(&placed).is_err());
        assert_eq!(
            std::fs::read_to_string(&placed.backup).unwrap(),
            "the original"
        );
    }

    #[test]
    fn recovery_keeps_the_original_when_its_backup_copy_was_interrupted() {
        use std::io::{self, Read as _};
        struct Failed;
        impl io::Read for Failed {
            fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
                Err(io::Error::other("disk full"))
            }
        }
        let dir = tempfile::tempdir().unwrap();
        let placed = Placed {
            dest: dir.path().join("original"),
            had: true,
            backup: dir.path().join("backup"),
        };
        std::fs::write(&placed.dest, "complete original").unwrap();
        let mut input = io::Cursor::new(b"partial").chain(Failed);
        assert!(backup(&placed, &mut input).is_err());
        put_back(&placed).unwrap();
        assert_eq!(
            std::fs::read_to_string(&placed.dest).unwrap(),
            "complete original"
        );
    }
}
