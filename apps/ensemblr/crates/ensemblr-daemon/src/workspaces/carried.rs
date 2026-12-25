//! Whether a Workspace's branch still carries another repository's commits
//! (ADR 0272), which then have to keep their ids.

use std::path::Path;

use ensemblr_core::review::prompts::Carried;
use ensemblr_core::{BaseBranch, Source};
use gix::{ObjectId, Repository};

use crate::git::read;

/// The request `source` was cut from, while its head commit is in the `HEAD`
/// of the worktree at `worktree` and not in `base`, as `remote` or this clone
/// has it. `None` once merged or continued, whatever the branch is called now,
/// and when the worktree can't be read. Reads git, so it runs off the async
/// threads.
pub(crate) fn carried(
    worktree: &Path,
    (remote, base): (&str, Option<&BaseBranch>),
    source: &Source,
) -> Option<Carried> {
    let Source::PullRequest {
        number,
        url,
        from: Some(from),
        ..
    } = source
    else {
        return None;
    };
    let repo = read::open(worktree).ok()?;
    let commit = ObjectId::Sha1(*from.commit.as_bytes());
    let head = read::resolve(&repo, "HEAD").ok()?;
    let landed = || {
        let name = base?.bare(remote);
        let tip = [
            format!("refs/remotes/{remote}/{name}"),
            format!("refs/heads/{name}"),
        ]
        .iter()
        .find_map(|revision| read::resolve(&repo, revision).ok())?;
        Some(holds(&repo, tip, commit))
    };
    if !holds(&repo, head, commit) || landed() == Some(true) {
        return None;
    }
    Some(Carried {
        number: *number,
        url: url.clone(),
        repository: from.repository.clone(),
    })
}

/// Whether `commit` is `tip` or an ancestor of it in `repo`; no when git can't
/// say.
fn holds(repo: &Repository, tip: ObjectId, commit: ObjectId) -> bool {
    read::merge_base(repo, commit, tip).is_ok_and(|base| base == Some(commit))
}

#[cfg(test)]
mod tests {
    use std::path::Path;
    use std::process::Command;

    use ensemblr_core::review::CommitId;
    use ensemblr_core::{BaseBranch, BranchName, ForkHead, Source};

    use super::carried;

    /// Runs git with `args` in `dir` and returns what it printed.
    fn git(dir: &Path, args: &[&str]) -> String {
        let output = Command::new("git")
            .current_dir(dir)
            .args(["-c", "user.name=Test", "-c", "user.email=test@example.com"])
            .args(args)
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .output()
            .unwrap();
        assert!(output.status.success(), "git {args:?}: {output:?}");
        String::from_utf8(output.stdout).unwrap().trim().to_owned()
    }

    #[test]
    fn a_branch_carries_the_commits_until_the_base_has_them() {
        let dir = tempfile::tempdir().unwrap();
        let repo = dir.path();
        git(repo, &["init", "--quiet", "--initial-branch", "main"]);
        git(repo, &["commit", "--quiet", "--allow-empty", "-m", "first"]);
        git(repo, &["checkout", "--quiet", "-b", "sync"]);
        git(
            repo,
            &["commit", "--quiet", "--allow-empty", "-m", "theirs"],
        );
        let commit: CommitId = git(repo, &["rev-parse", "HEAD"]).parse().unwrap();
        let source = Source::PullRequest {
            number: 4,
            url: "https://github.com/o/r/pull/4".to_owned(),
            title: "Sync".to_owned(),
            head: BranchName::new("main").unwrap(),
            from: Some(ForkHead {
                repository: Some("parent/r".to_owned()),
                commit,
            }),
        };
        let base = BaseBranch::new("main").unwrap();
        let asked = || carried(repo, ("origin", Some(&base)), &source);

        assert_eq!(asked().map(|carried| carried.number), Some(4));
        git(repo, &["branch", "--move", "renamed"]);
        assert!(asked().is_some(), "a rename keeps the commits");
        git(repo, &["checkout", "--quiet", "main"]);
        git(
            repo,
            &["merge", "--quiet", "--no-ff", "-m", "land", "renamed"],
        );
        git(repo, &["checkout", "--quiet", "renamed"]);
        assert_eq!(asked(), None);
    }
}
