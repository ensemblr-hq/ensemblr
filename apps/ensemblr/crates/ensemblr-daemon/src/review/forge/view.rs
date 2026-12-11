//! The Checks tab as the daemon sends it: the pull request as last seen,
//! its pill, the branch against its upstream and base, the conflicts, the
//! deployment preview and the last refresh's failure.

use std::str::FromStr as _;
use std::sync::Arc;

use ensemblr_core::WorkspaceId;
use ensemblr_core::forge::{Forge, ForgeRepo, ForgeSetting};
use ensemblr_core::review::merge::GitlabMergePolicy;
use ensemblr_core::review::{CommitId, pr};
use ensemblr_protocol::{ChecksView, GitStatusView, ReviewUpdate};
use gix::ObjectId;

use super::facts::{self, Facts};
use super::monitor::Known;
use super::store::Repo;
use crate::git::read;
use crate::review::feeds::Topic;
use crate::review::{changes, comments};
use crate::shared::Shared;
use crate::state::lock;

/// The branch's remote-tracking ref's tip, if it has one.
pub(in crate::review) async fn tracking_tip(facts: &Facts) -> Option<ObjectId> {
    let (worktree, name) = (facts.worktree.clone(), facts.tracking_ref());
    tokio::task::spawn_blocking(move || {
        let repo = read::open(&worktree).ok()?;
        read::resolve(&repo, &name).ok()
    })
    .await
    .ok()
    .flatten()
}

/// The Base branch's remote-tracking ref's tip, if it has one.
pub(in crate::review) async fn base_tip(facts: &Facts) -> Option<ObjectId> {
    let base = facts.base_name()?;
    let (worktree, name) = (
        facts.worktree.clone(),
        format!("refs/remotes/{}/{base}", facts.remote),
    );
    tokio::task::spawn_blocking(move || {
        let repo = read::open(&worktree).ok()?;
        read::resolve(&repo, &name).ok()
    })
    .await
    .ok()
    .flatten()
}

/// The branch against its upstream and its base, from gix.
fn git_status(facts: &Facts) -> GitStatusView {
    let mut status = GitStatusView::default();
    let Ok(repo) = read::open(&facts.worktree) else {
        return status;
    };
    let Ok((head, _)) = read::head(&repo) else {
        return status;
    };
    status.head = CommitId::from_str(&head.to_string()).ok();
    if let Ok(upstream) = read::resolve(&repo, &facts.tracking_ref()) {
        status.upstream = Some(format!("{}/{}", facts.remote, facts.branch));
        status.unpushed = read::ahead_behind(&repo, head, upstream).map_or(0, |(ahead, _)| ahead);
    }
    if let Some(base) = facts.base_name() {
        let name = format!("refs/remotes/{}/{base}", facts.remote);
        if let Ok(base) = read::resolve(&repo, &name)
            && let Ok((ahead, behind)) = read::ahead_behind(&repo, head, base)
        {
            (status.ahead, status.behind) = (ahead, behind);
        }
    }
    status
}

/// Returns `workspace`'s current Checks tab from the daemon state in `shared`.
/// Cached forge fields are suppressed when the current remote or settings resolve no forge.
///
/// The pull request is read after the worktree's, with no await between it
/// and the send: a view begun before Continue cleared the merged one would
/// otherwise land after the cleared view and bring it back.
pub(in crate::review) async fn checks_view(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
) -> ChecksView {
    let facts = facts::of(shared, workspace).ok();
    let mut view = ChecksView::default();
    if let Some(facts) = facts.as_ref().filter(|facts| !facts.archived) {
        let read = facts.clone();
        view.git = tokio::task::spawn_blocking(move || git_status(&read))
            .await
            .unwrap_or_default();
        view.git.uncommitted = changes::uncommitted(shared, workspace)
            .await
            .unwrap_or_else(|failure| {
                tracing::debug!(%workspace, %failure, "couldn't count the uncommitted files");
                0
            });
        view.conflicts = changes::conflicts(shared, workspace)
            .await
            .unwrap_or_else(|failure| {
                tracing::debug!(%workspace, %failure, "couldn't list the conflicts");
                ensemblr_protocol::ConflictList::default()
            });
    }
    let inner = &shared.review.forge.inner;
    let resolved = match facts.as_ref() {
        Some(facts) => known_forge(shared, facts).await,
        None => Resolved::none(),
    };
    let Resolved {
        forge,
        merge_policy,
        repos,
    } = resolved;
    if forge.is_none() {
        return view;
    }
    inner.with(workspace, |watched| {
        let now = facts::now();
        let snapshot = watched
            .stored
            .snapshot
            .as_ref()
            .filter(|snapshot| repos.iter().any(|repo| snapshot.pr.belongs_to(repo)));
        let awaiting = snapshot.and_then(|_| watched.awaiting_head(now));
        let checking = snapshot.is_some() && watched.checking(now);
        ChecksView {
            github: forge == Some(Forge::Github),
            forge,
            pushed_head: awaiting,
            merge_policy,
            pill: pr::pill(snapshot, checking, awaiting.is_some()),
            pr: snapshot.cloned(),
            checking,
            deployment: snapshot.and(watched.deployment.clone()),
            fetched_at: watched.stored.fetched_at,
            failure: watched.stored.failure.clone(),
            ..view
        }
    })
}

/// What the Checks tab knows of a Workspace's forge: which one, its cached
/// GitLab merge policy and every repository identity a stored pull request
/// may belong to (the remote's address and the repository the forge
/// resolved it to, which differs after a redirect).
#[derive(Debug, Clone, PartialEq, Default)]
struct Resolved {
    /// The forge to show, if any.
    forge: Option<Forge>,
    /// The cached GitLab merge policy of the matching repository.
    merge_policy: Option<GitlabMergePolicy>,
    /// The repositories a shown snapshot must belong to one of.
    repos: Vec<ForgeRepo>,
}

impl Resolved {
    /// Nothing is known: no forge, no policy, no repository.
    fn none() -> Self {
        Self::default()
    }

    /// The last verified repository `known` holds, as the answer when the
    /// remote can't be read: kept under automatic detection, and under an
    /// explicit GitHub or GitLab setting when it is that forge's repository.
    fn last_verified(known: Option<Known>, setting: ForgeSetting) -> Self {
        match (setting, known) {
            (ForgeSetting::Github, Some(Known::Forge { repo, .. }))
                if repo.forge.forge == Forge::Github =>
            {
                Self::from_repo(repo)
            }
            (ForgeSetting::Gitlab, Some(Known::Forge { repo, .. }))
                if repo.forge.forge == Forge::Gitlab =>
            {
                Self::from_repo(repo)
            }
            (setting, known) => Self::cached(known, setting),
        }
    }

    /// The answer for a verified `repo`.
    fn from_repo(repo: Repo) -> Self {
        Self {
            forge: Some(repo.forge.forge),
            merge_policy: repo.merge_policy,
            repos: vec![repo.forge],
        }
    }

    /// The forge `known` cached for the project, as the answer when the
    /// remote names no repository.
    fn cached(known: Option<Known>, setting: ForgeSetting) -> Self {
        match (setting, known) {
            (ForgeSetting::Auto, Some(Known::Forge { repo, .. })) => Self {
                forge: Some(repo.forge.forge),
                merge_policy: repo.merge_policy,
                repos: vec![repo.forge],
            },
            (ForgeSetting::Auto, None) => Self {
                forge: Some(Forge::Github),
                ..Self::none()
            },
            _ => Self::none(),
        }
    }
}

/// Returns the forge, cached merge policy and repository identities for
/// `facts`' selected remote in `shared`. Repository identity ignores path
/// case and display URLs. With automatic detection, a remote that is absent
/// or that no known host classifies keeps the checkout's GitHub CLI fallback,
/// and a remote that can't be read keeps the cached answer. The remote's
/// address is remembered per Workspace, so building the view starts git only
/// when nothing is remembered.
async fn known_forge(shared: &Shared, facts: &Facts) -> Resolved {
    let setting = ensemblr_core::layers::forge(&facts.layers.layers()).0;
    if setting == ForgeSetting::None {
        return Resolved::none();
    }
    let known = lock(&shared.review.forge.inner.state)
        .repos
        .get(&facts.project)
        .cloned();
    let Ok(url) = super::refresh::remembered_remote(shared, facts).await else {
        return Resolved::last_verified(known, setting);
    };
    let classified = url
        .as_deref()
        .and_then(|url| crate::forge::classify_url(shared, url, setting));
    let Some(current) = classified else {
        if url.is_some() && setting != ForgeSetting::Auto {
            return Resolved::none();
        }
        let github_only = known.filter(|known| {
            let Known::Forge {
                repo,
                asked: None,
                source,
            } = known
            else {
                return false;
            };
            repo.forge.forge == Forge::Github && *source == url
        });
        return Resolved::cached(github_only, setting);
    };
    match known {
        Some(Known::Forge { repo, asked, .. })
            if super::refresh::same_repo(&repo.forge, &current)
                || asked
                    .as_ref()
                    .is_some_and(|asked| super::refresh::same_repo(asked, &current)) =>
        {
            Resolved {
                forge: Some(current.forge),
                merge_policy: repo.merge_policy,
                repos: vec![current, repo.forge],
            }
        }
        _ => Resolved {
            forge: Some(current.forge),
            merge_policy: None,
            repos: vec![current],
        },
    }
}

/// Sends `workspace`'s Checks tab to its followers, if it has any.
pub(in crate::review) async fn put_checks(shared: &Arc<Shared>, workspace: WorkspaceId) {
    let checks = move || async move {
        ReviewUpdate::Checks {
            checks: Box::new(checks_view(shared, workspace).await),
        }
    };
    comments::put_followed(shared, Topic::Checks(workspace), checks).await;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::review::forge::fixture::{World, git};
    use crate::review::forge::refresh;
    use ensemblr_core::forge::ForgeRepo;

    /// The selected remote and case-insensitive repository identity retain cached GitLab policy.
    #[tokio::test]
    async fn selected_remote_keeps_gitlab_policy_across_case_and_display_url_changes() {
        let world = World::new().await;
        let mut facts = facts::live(&world.shared, world.workspace).unwrap();
        facts.remote = "review".to_owned();
        facts.layers.committed.git.forge = Some(ForgeSetting::Gitlab);
        git(
            &facts.root,
            &[
                "remote",
                "add",
                "review",
                "https://git.example.test/Group/Repo.git",
            ],
        );
        let forge = ForgeRepo::new(Forge::Gitlab, "git.example.test", "group/repo");
        let repo = super::super::gitlab::parse::repo(
            br#"{"id":42,"path_with_namespace":"group/repo","web_url":"https://git.example.test/group/repo/","merge_method":"merge","squash_option":"always"}"#,
            &forge,
        ).unwrap();
        let expected = repo.merge_policy;
        assert!(expected.is_some());
        lock(&world.shared.review.forge.inner.state).repos.insert(
            facts.project,
            Known::Forge {
                repo,
                asked: Some(forge),
                source: None,
            },
        );
        let resolved = known_forge(&world.shared, &facts).await;
        assert_eq!(resolved.forge, Some(Forge::Gitlab));
        assert_eq!(resolved.merge_policy, expected);
    }

    /// Auto retains the absent-remote GitHub fallback but rejects explicit unclassified addresses and opt-outs.
    #[tokio::test]
    async fn only_an_absent_auto_remote_keeps_the_github_fallback() {
        let world = World::new().await;
        let mut facts = facts::live(&world.shared, world.workspace).unwrap();
        refresh::repo(&world.shared, &facts).await.unwrap();
        git(&facts.root, &["remote", "remove", &facts.remote]);
        assert_eq!(
            known_forge(&world.shared, &facts).await.forge,
            Some(Forge::Github)
        );
        facts.layers.committed.git.forge = Some(ForgeSetting::None);
        assert_eq!(known_forge(&world.shared, &facts).await, Resolved::none());
        facts.layers.committed.git.forge = Some(ForgeSetting::Auto);
        git(
            &facts.root,
            &[
                "remote",
                "add",
                &facts.remote,
                "https://unknown.example.test/group/repo.git",
            ],
        );
    }

    /// Under auto, an alias remote no known host classifies keeps GitHub and the cached repository.
    #[tokio::test]
    async fn an_unclassified_auto_remote_keeps_the_github_fallback() {
        let world = World::new().await;
        let facts = facts::live(&world.shared, world.workspace).unwrap();
        refresh::repo(&world.shared, &facts).await.unwrap();
        git(
            &facts.root,
            &[
                "remote",
                "set-url",
                &facts.remote,
                "git@github-work:octocat/demo.git",
            ],
        );
        let resolved = known_forge(&world.shared, &facts).await;
        assert_eq!(resolved.forge, Some(Forge::Github));
        assert_eq!(resolved.repos.len(), 0);
        lock(&world.shared.review.forge.inner.state)
            .repos
            .remove(&facts.project);
        assert_eq!(
            known_forge(&world.shared, &facts).await.forge,
            Some(Forge::Github)
        );
        assert_eq!(known_forge(&world.shared, &facts).await.repos.len(), 0);
    }

    /// A remote that can't be read keeps the cached answer instead of hiding the review.
    #[tokio::test]
    async fn an_unreadable_remote_keeps_the_cached_forge() {
        let world = World::new().await;
        let mut facts = facts::live(&world.shared, world.workspace).unwrap();
        refresh::repo(&world.shared, &facts).await.unwrap();
        facts.root = facts.root.join("missing-directory");
        assert_eq!(
            known_forge(&world.shared, &facts).await.forge,
            Some(Forge::Github)
        );
    }

    /// A stored pull request of another repository is not shown for the current one, a redirect excepted.
    #[tokio::test]
    async fn a_snapshot_of_another_repository_is_hidden() {
        let world = World::new().await;
        let facts = facts::live(&world.shared, world.workspace).unwrap();
        refresh(&world.shared, world.workspace, false)
            .await
            .unwrap();
        assert!(
            checks_view(&world.shared, world.workspace)
                .await
                .pr
                .is_some()
        );
        git(
            &facts.root,
            &[
                "remote",
                "set-url",
                &facts.remote,
                "https://github.com/other/repo.git",
            ],
        );
        forget_known(&world.shared, facts.project);
        assert!(
            checks_view(&world.shared, world.workspace)
                .await
                .pr
                .is_none()
        );
    }

    /// Drops the project's cached repository and remembered remotes so the view reads its remote afresh.
    fn forget_known(shared: &Shared, project: ensemblr_core::ProjectId) {
        refresh::forget_repo(shared, project);
    }

    /// After a remote switch the old repository's preview and checking state are not shown.
    #[tokio::test]
    async fn a_remote_switch_hides_the_old_preview_and_checking() {
        let world = World::new().await;
        let facts = facts::live(&world.shared, world.workspace).unwrap();
        refresh(&world.shared, world.workspace, false)
            .await
            .unwrap();
        world
            .shared
            .review
            .forge
            .inner
            .with(world.workspace, |watched| {
                watched.deployment = Some("https://preview.example.test".to_owned());
            });
        assert!(
            checks_view(&world.shared, world.workspace)
                .await
                .deployment
                .is_some()
        );
        git(
            &facts.root,
            &[
                "remote",
                "set-url",
                &facts.remote,
                "https://github.com/other/repo.git",
            ],
        );
        forget_known(&world.shared, facts.project);
        let view = checks_view(&world.shared, world.workspace).await;
        assert!(view.pr.is_none());
        assert!(view.deployment.is_none());
        assert!(!view.checking);
    }

    /// The remote is remembered with `.git/config`'s stamp, and a rewritten config is read again.
    #[tokio::test]
    async fn the_remote_is_remembered_until_the_config_changes() {
        let world = World::new().await;
        let facts = facts::live(&world.shared, world.workspace).unwrap();
        refresh::remembered_remote(&world.shared, &facts)
            .await
            .unwrap();
        let cached = world
            .shared
            .review
            .forge
            .inner
            .with(world.workspace, |watched| watched.remote_cache.clone());
        assert!(cached.is_some_and(|cache| cache.config.is_some()));
        git(
            &facts.root,
            &[
                "remote",
                "set-url",
                &facts.remote,
                "https://github.com/other/repo.git",
            ],
        );
        let after = known_forge(&world.shared, &facts).await;
        assert_eq!(after.repos[0].path, "other/repo");
    }
}
