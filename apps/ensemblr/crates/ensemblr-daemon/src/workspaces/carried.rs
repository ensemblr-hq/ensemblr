//! Whether a Workspace's branch still carries another repository's commits
//! (ADR 0272), which then have to keep their ids.

use std::path::Path;

use ensemblr_core::review::prompts::Carried;
use ensemblr_core::{BaseBranch, ForkHead, Source};
use gix::ObjectId;

use crate::git::read;

/// The original request's number, page and admitted head, without its title or branch.
pub(crate) type Provenance = (u64, String, ForkHead);

/// Copies only the provenance in `source`, returning none for local sources.
pub(crate) fn provenance(source: &Source) -> Option<Provenance> {
    match source {
        Source::PullRequest {
            number,
            url,
            from: Some(head),
            ..
        } => Some((*number, url.clone(), head.clone())),
        _ => None,
    }
}

/// The history at `tip` in `worktree` that must retain commit ids until `base`
/// on `remote` contains it. Uses `source`'s admitted commit while the branch
/// has it, else fetched history of a distinct parent repository. Unreadable
/// admitted history stays protected.
/// Runs on a blocking thread; no network request is made.
pub(crate) fn carried(
    worktree: &Path,
    (remote, base): (&str, Option<&BaseBranch>),
    source: Option<&Provenance>,
    tip: &str,
) -> Option<Carried> {
    #[cfg(test)]
    if let Some((entered, release)) = HISTORY_PAUSE.lock().unwrap().remove(worktree) {
        let _ = entered.send(());
        release
            .recv_timeout(std::time::Duration::from_secs(5))
            .unwrap();
    }
    let proven = || {
        source.map(|(number, url, from)| Carried {
            original: Some((*number, url.clone())),
            repository: from.repository.clone(),
        })
    };
    let Ok(repo) = read::open(worktree) else {
        return proven();
    };
    let Ok(head) = read::resolve(&repo, tip) else {
        return proven();
    };
    let base_tip = base.and_then(|base| {
        let name = base.bare(remote);
        [
            format!("refs/remotes/{remote}/{name}"),
            format!("refs/heads/{name}"),
        ]
        .iter()
        .find_map(|name| read::resolve(&repo, name).ok())
    });
    if let Some((_, _, from)) = source {
        let commit = ObjectId::Sha1(*from.commit.as_bytes());
        if base_tip.and_then(|base| read::holds(&repo, base, commit)) == Some(true) {
            return None;
        }
        if read::holds(&repo, head, commit) != Some(false) {
            return proven();
        }
    }
    let address = |name| {
        let url = read::remote_urls(&repo, name).ok()?.into_iter().next()?;
        ensemblr_core::project_key::authority_and_path(&url)
    };
    let (own, parent) = address(remote).zip(address("upstream"))?;
    if own.0.eq_ignore_ascii_case(&parent.0) && own.1.eq_ignore_ascii_case(&parent.1) {
        return None;
    }
    let upstream = read::resolve(
        &repo,
        &format!("refs/remotes/upstream/{}", base?.bare(remote)),
    )
    .ok()?;
    let common = read::merge_base(&repo, head, upstream).ok()??;
    if read::holds(&repo, base_tip?, common) != Some(false) {
        return None;
    }
    Some(Carried {
        original: None,
        repository: Some(format!("{}/{}", parent.0, parent.1)),
    })
}

#[cfg(test)]
type HistoryPause = (
    tokio::sync::oneshot::Sender<()>,
    std::sync::mpsc::Receiver<()>,
);

#[cfg(test)]
pub(crate) static HISTORY_PAUSE: std::sync::LazyLock<
    std::sync::Mutex<std::collections::HashMap<std::path::PathBuf, HistoryPause>>,
> = std::sync::LazyLock::new(Default::default);

#[cfg(test)]
mod tests {
    use std::path::Path;
    use std::process::Command;

    use ensemblr_core::review::CommitId;
    use ensemblr_core::{BaseBranch, BranchName, ForkHead, Source};

    use super::{carried, provenance};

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
        let asked = || {
            carried(
                repo,
                ("origin", Some(&base)),
                provenance(&source).as_ref(),
                "HEAD",
            )
        };

        assert_eq!(
            asked().and_then(|carried| carried.original.map(|(number, _)| number)),
            Some(4)
        );
        git(repo, &["branch", "--move", "renamed"]);
        assert!(asked().is_some(), "a rename keeps the commits");
        git(repo, &["checkout", "--quiet", "main"]);
        assert!(
            carried(
                repo,
                ("origin", Some(&base)),
                provenance(&source).as_ref(),
                "refs/heads/renamed"
            )
            .is_some()
        );
        assert!(
            carried(
                repo,
                ("origin", Some(&base)),
                provenance(&source).as_ref(),
                "missing-tip"
            )
            .is_some()
        );
        git(
            repo,
            &["merge", "--quiet", "--no-ff", "-m", "land", "renamed"],
        );
        git(repo, &["checkout", "--quiet", "renamed"]);
        assert_eq!(asked(), None);
    }
    /// A branch adopted again retains protection from fetched parent history.
    #[test]
    fn an_adopted_branch_carries_the_parent_history_until_it_lands() {
        let dir = tempfile::tempdir().unwrap();
        let repo = dir.path();
        git(repo, &["init", "--quiet", "--initial-branch", "main"]);
        git(
            repo,
            &["remote", "add", "origin", "https://github.com/me/app"],
        );
        git(
            repo,
            &["remote", "add", "upstream", "https://github.com/parent/app"],
        );
        git(repo, &["commit", "--quiet", "--allow-empty", "-m", "base"]);
        git(repo, &["checkout", "--quiet", "-b", "sync"]);
        git(
            repo,
            &["commit", "--quiet", "--allow-empty", "-m", "carried"],
        );
        let tip = git(repo, &["rev-parse", "HEAD"]);
        git(repo, &["update-ref", "refs/remotes/upstream/main", &tip]);
        let base = BaseBranch::new("main").unwrap();
        assert!(carried(repo, ("origin", Some(&base)), None, "HEAD").is_some());
        git(repo, &["update-ref", "refs/heads/main", &tip]);
        assert!(carried(repo, ("origin", Some(&base)), None, "HEAD").is_none());
    }
    /// A branch reset below the admitted commit keeps the parent history it
    /// still has, with no request to replace, until the base holds it.
    #[test]
    fn a_reset_below_the_admitted_commit_keeps_what_is_left() {
        let dir = tempfile::tempdir().unwrap();
        let repo = dir.path();
        git(repo, &["init", "--quiet", "--initial-branch", "main"]);
        for (name, url) in [("origin", "me/app"), ("upstream", "parent/app")] {
            let url = format!("https://github.com/{url}");
            git(repo, &["remote", "add", name, &url]);
        }
        git(repo, &["commit", "--quiet", "--allow-empty", "-m", "base"]);
        git(repo, &["checkout", "--quiet", "-b", "sync"]);
        let commits = ["one", "two", "three"].map(|message| {
            git(repo, &["commit", "--quiet", "--allow-empty", "-m", message]);
            git(repo, &["rev-parse", "HEAD"])
        });
        git(
            repo,
            &["update-ref", "refs/remotes/upstream/main", &commits[2]],
        );
        let source = Source::PullRequest {
            number: 4,
            url: "https://github.com/parent/app/pull/4".to_owned(),
            title: "Sync".to_owned(),
            head: BranchName::new("main").unwrap(),
            from: Some(ForkHead {
                repository: Some("parent/app".to_owned()),
                commit: commits[2].parse().unwrap(),
            }),
        };
        let base = BaseBranch::new("main").unwrap();
        let asked = || {
            carried(
                repo,
                ("origin", Some(&base)),
                provenance(&source).as_ref(),
                "HEAD",
            )
        };
        git(repo, &["reset", "--quiet", "--hard", &commits[1]]);

        let kept = asked().unwrap();
        assert_eq!(kept.original, None);
        assert_eq!(kept.repository.as_deref(), Some("github.com/parent/app"));
        git(repo, &["update-ref", "refs/heads/main", &commits[1]]);
        assert_eq!(asked(), None);
    }
    /// A blocked history read leaves the only runtime worker free and reaches the brief.
    #[tokio::test(flavor = "current_thread")]
    async fn a_brief_reads_history_without_holding_the_runtime_worker() {
        use super::HISTORY_PAUSE;
        use crate::control::ops::workspace::tests::fixture::Fixture;
        use ensemblr_core::modes::SessionModes;
        use ensemblr_core::{BranchName, ForkHead, Source};
        let fixture = Fixture::new().await;
        let origin = fixture.root(SessionModes::OFF);
        let ensemblr_control::OriginKind::Session { session, .. } = origin.kind else {
            panic!("session");
        };
        let mut command = crate::spawn::script(
            &fixture.shared.config,
            "git -c user.name=Test -c user.email=test@example.com commit --quiet --allow-empty -m carried",
        );
        assert!(
            command
                .current_dir(&fixture.worktree)
                .status()
                .await
                .unwrap()
                .success()
        );
        let repo = crate::git::read::open(&fixture.worktree).unwrap();
        let commit = crate::git::read::resolve(&repo, "HEAD")
            .unwrap()
            .to_string()
            .parse()
            .unwrap();
        fixture
            .shared
            .state
            .records_mut()
            .workspaces
            .get_mut(&fixture.workspace)
            .unwrap()
            .workspace
            .source = Source::PullRequest {
            number: 4,
            title: "Parent".to_owned(),
            url: "https://github.com/parent/demo/pull/4".to_owned(),
            head: BranchName::new("main").unwrap(),
            from: Some(ForkHead {
                repository: Some("parent/demo".to_owned()),
                commit,
            }),
        };
        let (entered, waiting) = tokio::sync::oneshot::channel();
        let (release, held) = std::sync::mpsc::channel();
        HISTORY_PAUSE
            .lock()
            .unwrap()
            .insert(fixture.worktree.clone(), (entered, held));
        let shared = fixture.shared.clone();
        let brief =
            tokio::spawn(
                async move { crate::sessions::modes::preamble(&shared, session, None).await },
            );
        tokio::time::timeout(std::time::Duration::from_secs(2), waiting)
            .await
            .unwrap()
            .unwrap();
        tokio::time::timeout(
            std::time::Duration::from_secs(2),
            tokio::spawn(async { tokio::task::yield_now().await }),
        )
        .await
        .unwrap()
        .unwrap();
        release.send(()).unwrap();
        assert!(
            brief
                .await
                .unwrap()
                .text
                .unwrap()
                .contains("never rebase or squash")
        );
    }
}
