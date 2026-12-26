//! Conflicts (plan §2.9): in progress, the index's unmerged files while an
//! operation is stopped; against the base, what `git merge-tree` says
//! would conflict merging `HEAD` with the Base branch's tip, worked out
//! again only when either moves. And one conflicted file, ours against
//! theirs.

use ensemblr_core::RepoPath;
use ensemblr_core::review::{ChangeStatus, ContentHash};
use ensemblr_protocol::{ConflictDiff, ConflictKind, Failure, ReviewFailure, ReviewGit};
use gix::bstr::ByteSlice;
use gix::{ObjectId, Repository};

use super::Fault;
use super::engine::{self, Caches};
use super::lists::{self, New, Resolved};
use crate::config::Config;
use crate::git::WorkspaceGit;
use crate::git::read;
use crate::review::run;
use crate::stats::side::{Reader, content_hash};
use crate::stats::{self};

/// `HEAD` and the Base branch's tip, if one is known: what the conflicts
/// against the base are worked out from.
pub(super) fn heads(
    repo: &Repository,
    git: &WorkspaceGit,
) -> gix::Result<Option<(ObjectId, ObjectId)>> {
    let (head, _) = read::head(repo)?;
    Ok(git
        .base
        .as_ref()
        .and_then(|base| stats::base_tip(repo, base, &git.remote))
        .map(|tip| (head, tip)))
}

/// The files merging `head` with `tip` would leave conflicted.
///
/// git is asked for `-z`: without it a name outside ASCII comes quoted and
/// escaped, which no path reads. Its output on a conflict is the tree's id,
/// then each name, each ended by a NUL.
pub(super) async fn against_base(
    config: &Config,
    git: &WorkspaceGit,
    (head, tip): (ObjectId, ObjectId),
) -> Result<Vec<RepoPath>, Failure> {
    let (head, tip) = (head.to_string(), tip.to_string());
    let args = [
        "merge-tree",
        "--write-tree",
        "--name-only",
        "--no-messages",
        "-z",
        &head,
        &tip,
    ];
    let ran = run::git(config, &git.worktree, args, ReviewGit::MergeTree).await?;
    match ran.status {
        Some(0) => Ok(Vec::new()),
        Some(1) => Ok(ran
            .stdout
            .split_str(b"\0")
            .skip(1)
            .take_while(|name| !name.is_empty())
            .filter_map(|name| RepoPath::parse(name.to_str().ok()?).ok())
            .collect()),
        status => {
            tracing::warn!(error = ran.first_error_line(), "git merge-tree failed");
            Err(Failure::Review(ReviewFailure::Git {
                command: ReviewGit::MergeTree,
                status,
            }))
        }
    }
}

/// One conflicted file: index stages 2 against 3 while an operation is
/// stopped, else `HEAD` against the base's tip (`heads`).
pub(super) fn read(
    repo: &Repository,
    caches: &Caches,
    path: &RepoPath,
    heads: Option<(ObjectId, ObjectId)>,
    have: &[ContentHash],
) -> Result<ConflictDiff, Fault> {
    let [base, ours, theirs] = stages(repo, path)?;
    let (kind, base, ours, theirs) = if ours.is_some() || theirs.is_some() {
        (ConflictKind::InProgress, base, ours, theirs)
    } else if let Some((head, tip)) = heads {
        let merge_base = read::merge_base(repo, head, tip)?;
        let at = |commit: ObjectId| -> gix::Result<Option<ObjectId>> {
            Ok(lists::blob_at(repo, commit, path.as_str())?.map(|(id, _)| id))
        };
        let base = match merge_base {
            Some(merge_base) => at(merge_base)?,
            None => None,
        };
        (ConflictKind::AgainstBase, base, at(head)?, at(tip)?)
    } else {
        return Err(ReviewFailure::NotAFile { path: path.clone() }.into());
    };
    let resolved = Resolved {
        path: path.clone(),
        status: ChangeStatus::Conflicted,
        old: ours.map(|id| (id, path.as_str().to_owned())),
        new: theirs.map_or(New::Gone, New::Blob),
    };
    let diff = engine::file_diff(repo, caches, resolved, None, have)?;
    let worktree = Reader::new(repo)?
        .worktree(path.as_str())?
        .and_then(|side| caches.put_text(&side).meta.hash);
    Ok(ConflictDiff {
        kind,
        diff,
        base: base.map(content_hash).transpose()?,
        worktree,
    })
}

/// `path`'s blobs at index stages 1, 2 and 3.
fn stages(repo: &Repository, path: &RepoPath) -> gix::Result<[Option<ObjectId>; 3]> {
    let index = read::index(repo)?;
    let mut stages = [None; 3];
    for entry in index.entries() {
        let stage = usize::try_from(entry.stage_raw()).unwrap_or(0);
        if let Some(slot) = stage.checked_sub(1).and_then(|at| stages.get_mut(at))
            && entry.path(&index) == path.as_str().as_bytes()
        {
            *slot = Some(entry.id);
        }
    }
    Ok(stages)
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;

    use ensemblr_core::RepoPath;
    use ensemblr_core::paths::Places;
    use gix::ObjectId;

    use super::against_base;
    use crate::config::Config;
    use crate::git::WorkspaceGit;
    use crate::review::forge::fixture::git;

    /// Commits `café.txt` holding `text` in the repository at `tree`, with
    /// `text` as the message. Returns the commit's id.
    fn commit(tree: &Path, text: &str) -> ObjectId {
        fs::write(tree.join("café.txt"), text).unwrap();
        git(tree, &["add", "--all"]);
        git(tree, &["commit", "--quiet", "--message", text]);
        ObjectId::from_hex(git(tree, &["rev-parse", "HEAD"]).as_bytes()).unwrap()
    }

    #[tokio::test]
    async fn a_conflicting_file_with_a_name_outside_ascii_is_named() {
        let dir = tempfile::tempdir().unwrap();
        let tree = dir.path();
        git(tree, &["init", "--quiet", "--initial-branch", "main"]);
        commit(tree, "base");
        git(tree, &["switch", "--quiet", "--create", "theirs"]);
        let tip = commit(tree, "theirs");
        git(tree, &["switch", "--quiet", "main"]);
        let head = commit(tree, "ours");
        let place = WorkspaceGit {
            worktree: tree.to_owned(),
            git_dir: tree.join(".git"),
            common_dir: tree.join(".git"),
            remote: "origin".to_owned(),
            base: None,
            request: None,
        };
        let config = Config::new(Places::under(tree)).without_file_watching();

        let conflicts = against_base(&config, &place, (head, tip)).await.unwrap();

        assert_eq!(conflicts, [RepoPath::parse("café.txt").unwrap()]);
    }
}
