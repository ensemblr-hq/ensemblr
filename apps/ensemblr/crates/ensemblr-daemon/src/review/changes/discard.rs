//! Discard (plan §2.9): what it would revert, confirmed by a token over the
//! files and their contents, so a write between the preview and the
//! confirmation refuses it; then `git clean` for untracked files, never
//! `-x`, and `git restore` for tracked ones.

use std::fmt::Write as _;

use ensemblr_core::RepoPath;
use ensemblr_core::review::ChangeStatus;
use ensemblr_protocol::{DiscardScope, DiscardToken, Failure, ReviewFailure, ReviewGit};

use crate::config::Config;
use crate::git::WorkspaceGit;
use crate::review::run;
use crate::stats::Stats;
use crate::stats::side::blob_hash;

/// What a discard of one scope would do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Plan {
    /// Tracked paths to restore from `HEAD`: both sides of a rename.
    pub(super) tracked: Vec<RepoPath>,
    /// How many tracked files that is, a rename counted once.
    pub(super) tracked_files: u32,
    /// Untracked files to delete.
    pub(super) untracked: Vec<RepoPath>,
    /// What it confirms against.
    pub(super) token: DiscardToken,
}

/// What discarding `scope` would do now, from the Uncommitted source. A
/// rename whose new path git doesn't track cleans that path and restores
/// the old one.
pub(super) fn plan(git: &WorkspaceGit, scope: &DiscardScope) -> gix::Result<Plan> {
    let stats = Stats::uncommitted(git)?;
    let wanted = |file: &RepoPath| match scope {
        DiscardScope::Files { paths } => paths.contains(file),
        DiscardScope::AllUncommitted => true,
    };
    let mut plan = Plan {
        tracked: Vec::new(),
        tracked_files: 0,
        untracked: Vec::new(),
        token: DiscardToken(String::new()),
    };
    let mut fingerprint = String::new();
    for (file, _) in stats.changed() {
        let from = match &file.status {
            ChangeStatus::Renamed { from } => Some(from.clone()),
            _ => None,
        };
        if !wanted(&file.path) && !from.as_ref().is_some_and(wanted) {
            continue;
        }
        let hash = file.new.map(|hash| hash.to_string()).unwrap_or_default();
        let _ = writeln!(fingerprint, "{}\0{hash}", file.path);
        let untracked = stats.untracked(&file.path);
        plan.tracked_files += u32::from(!untracked || from.is_some());
        plan.tracked.extend(from);
        if untracked {
            plan.untracked.push(file.path);
        } else {
            plan.tracked.push(file.path);
        }
    }
    plan.token = DiscardToken(blob_hash(fingerprint.as_bytes())?.to_string());
    Ok(plan)
}

/// Discards what `plan` names. Its tracked paths go to `git restore` on
/// standard input, never a wildcard: a path the preview didn't show (an
/// index-only change, say) keeps what it holds. Only the untracked files
/// it lists are cleaned, never a folder or a name the preview couldn't
/// show; an emptied folder stays. Paths are literal.
pub(super) async fn run(config: &Config, git: &WorkspaceGit, plan: &Plan) -> Result<(), Failure> {
    let dir = &git.worktree;
    // Clean first: restoring a `.gitignore` first could unignore a file
    // the preview never showed. `clean` reads no pathspec file, so the
    // paths go in pieces that fit a command line.
    for piece in pieces(&plan.untracked, CLEAN_PIECE) {
        let mut args = vec!["--literal-pathspecs", "clean", "-f", "--"];
        args.extend(piece.iter().map(RepoPath::as_str));
        check(
            &run::git(config, dir, args, ReviewGit::Clean).await?,
            ReviewGit::Clean,
        )?;
    }
    if !plan.tracked.is_empty() {
        let args = [
            "--literal-pathspecs",
            "restore",
            "--source=HEAD",
            "--staged",
            "--worktree",
            "--pathspec-from-file=-",
            "--pathspec-file-nul",
        ];
        check(
            &run::git_fed(
                config,
                dir,
                args,
                nul_list(&plan.tracked),
                ReviewGit::Restore,
            )
            .await?,
            ReviewGit::Restore,
        )?;
    }
    Ok(())
}

/// How many bytes of paths one `git clean` takes, well under a command
/// line's limit: about 6,000 typical paths a run, not one run per 64.
const CLEAN_PIECE: usize = 256 * 1024;

/// `paths` in runs whose lengths add up to at most `budget` bytes; a path
/// longer than that is a run of its own.
fn pieces(paths: &[RepoPath], budget: usize) -> Vec<&[RepoPath]> {
    let mut out = Vec::new();
    let (mut start, mut used) = (0, 0);
    for (index, path) in paths.iter().enumerate() {
        let len = path.as_str().len() + 1;
        if index > start && used + len > budget {
            out.push(paths.get(start..index).unwrap_or_default());
            (start, used) = (index, 0);
        }
        used += len;
    }
    if start < paths.len() {
        out.push(paths.get(start..).unwrap_or_default());
    }
    out
}

/// `paths`, each ended by a NUL, as `--pathspec-file-nul` reads them.
fn nul_list(paths: &[RepoPath]) -> Vec<u8> {
    let mut list = Vec::new();
    for path in paths {
        list.extend_from_slice(path.as_str().as_bytes());
        list.push(0);
    }
    list
}

fn check(ran: &run::Ran, command: ReviewGit) -> Result<(), Failure> {
    if ran.succeeded() {
        return Ok(());
    }
    tracing::warn!(
        ?command,
        error = ran.first_error_line(),
        "a discard's git failed"
    );
    Err(Failure::Review(ReviewFailure::Git {
        command,
        status: ran.status,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn untracked_paths_are_cleaned_in_runs_bounded_by_bytes_not_count() {
        let paths: Vec<RepoPath> = (0..10)
            .map(|n| RepoPath::parse(&format!("dir/file-{n}")).unwrap())
            .collect();
        // Each is 10 bytes and its separator: 3 fit in 33 bytes.
        let runs: Vec<usize> = pieces(&paths, 33).iter().map(|run| run.len()).collect();
        assert_eq!(runs, [3, 3, 3, 1]);
        assert_eq!(pieces(&paths, CLEAN_PIECE).len(), 1);
        // A path over the budget still goes, alone.
        assert_eq!(pieces(&paths[..2], 4).len(), 2);
        assert_eq!(pieces(&[], 4).len(), 0);
    }
}
