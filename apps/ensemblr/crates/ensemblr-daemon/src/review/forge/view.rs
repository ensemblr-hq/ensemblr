//! The Checks tab as the daemon sends it: the pull request as last seen,
//! its pill, the branch against its upstream and base, the conflicts, the
//! deployment preview and the last refresh's failure.

use std::str::FromStr as _;
use std::sync::Arc;

use ensemblr_core::WorkspaceId;
use ensemblr_core::forge::Forge;
use ensemblr_core::review::{CommitId, pr};
use ensemblr_protocol::{ChecksView, GitStatusView, ReviewUpdate};
use gix::ObjectId;

use super::facts::{self, Facts};
use super::refresh;
use crate::forge::Remote;
use crate::git::read;
use crate::review::feeds::Topic;
use crate::review::{changes, comments};
use crate::shared::Shared;
use crate::state::lock;

/// The tip of the ref `name` in `facts`' worktree, if there is one.
pub(super) async fn tip(facts: &Facts, name: String) -> Option<ObjectId> {
    let worktree = facts.worktree.clone();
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

/// What the Checks tab counts when git can't say what is uncommitted: the
/// smallest count that is not "nothing", so a ready pull request is offered
/// Commit and Push rather than Merge until a later view counts.
const UNCOUNTED_FILES: u32 = 1;

/// Returns `workspace`'s current Checks tab from the daemon state in `shared`,
/// waiting for git at most: the pull request only while it is the one of the
/// repository the remote names, and without one to name the last refresh's
/// failure alone, unless the forge is turned off or there is none to reach.
///
/// The uncommitted files are counted after the conflicts are read, because
/// those wait for the Workspace's turn and the count doesn't: made first, it
/// would be old by the time they are in.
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
        view.conflicts = changes::conflicts(shared, workspace)
            .await
            .unwrap_or_else(|failure| {
                tracing::debug!(%workspace, %failure, "couldn't list the conflicts");
                ensemblr_protocol::ConflictList::default()
            });
        view.git.uncommitted = changes::uncommitted(shared, workspace)
            .await
            .unwrap_or_else(|failure| {
                tracing::debug!(%workspace, %failure, "couldn't count the uncommitted files");
                UNCOUNTED_FILES
            });
    }
    if let Err(failure) = refresh::look(shared, workspace).await {
        tracing::debug!(%workspace, %failure, "no Checks to show");
        return view;
    }
    let state = lock(&shared.review.forge.inner.state);
    let Some((watched, scope)) = state
        .watched
        .get(&workspace)
        .and_then(|watched| Some((watched, watched.scope.as_ref()?)))
    else {
        return view;
    };
    let Some(repo) = watched.repository() else {
        let nowhere = scope.remote.as_ref().is_ok_and(Remote::is_nowhere);
        return ChecksView {
            failure: watched.stored.failure.clone().filter(|_| !nowhere),
            ..view
        };
    };
    let now = facts::now();
    let snapshot = watched.current();
    let awaiting = watched.awaiting_head(now);
    let checking = watched.checking(now);
    let known = state.repos.get(&scope.project).filter(|known| {
        refresh::same_repo(&known.repo.forge, repo) || refresh::same_repo(&known.asked, repo)
    });
    ChecksView {
        github: repo.forge == Forge::Github,
        forge: Some(repo.forge),
        pushed_head: awaiting,
        merge_policy: known.and_then(|known| known.repo.merge_policy),
        pill: pr::pill(snapshot, checking, awaiting.is_some()),
        pr: snapshot.cloned(),
        checking,
        deployment: snapshot.and(watched.deployment.clone()),
        fetched_at: watched.stored.fetched_at,
        failure: watched.stored.failure.clone(),
        ..view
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
    use std::os::unix::fs::PermissionsExt as _;

    use ensemblr_core::forge::{ForgeRepo, ForgeSetting};

    use super::*;
    use crate::review::forge::fixture::{World, git};
    use crate::review::forge::monitor::Known;

    /// A project's cached GitLab policy is kept across a different case in the address.
    #[tokio::test]
    async fn a_matching_repository_keeps_its_gitlab_policy_across_case() {
        let world = World::new().await;
        world.set_forge(Some(ForgeSetting::Gitlab));
        world.set_origin("https://git.example.test/Group/Repo.git");
        let forge = ForgeRepo::new(Forge::Gitlab, "git.example.test", "group/repo");
        let repo = super::super::gitlab::parse::repo(
            br#"{"id":42,"path_with_namespace":"group/repo","web_url":"https://git.example.test/group/repo/","merge_method":"merge","squash_option":"always"}"#,
            &forge,
        ).unwrap();
        let expected = repo.merge_policy;
        assert!(expected.is_some());
        let project = facts::live(&world.shared, world.workspace).unwrap().project;
        lock(&world.shared.review.forge.inner.state)
            .repos
            .insert(project, Known { repo, asked: forge });
        let view = checks_view(&world.shared, world.workspace).await;
        assert_eq!(view.forge, Some(Forge::Gitlab));
        assert_eq!(view.merge_policy, expected);
    }

    /// A worktree git can't scan is never reported clean.
    #[tokio::test]
    async fn an_uncountable_worktree_is_not_reported_clean() {
        let world = World::new().await;
        let worktree = facts::live(&world.shared, world.workspace)
            .unwrap()
            .worktree;
        let unreadable = worktree.join("unreadable");
        std::fs::write(&unreadable, "secret").unwrap();
        std::fs::set_permissions(&unreadable, std::fs::Permissions::from_mode(0o000)).unwrap();
        let view = checks_view(&world.shared, world.workspace).await;
        assert_eq!(view.git.uncommitted, UNCOUNTED_FILES);
    }

    /// A cached target authorizes nothing by itself: no forge shows for a host
    /// nobody knows, a forge turned off, no remote and a checkout git can't read.
    #[tokio::test]
    async fn a_remote_that_names_no_repository_shows_no_forge() {
        let world = World::new().await;
        let facts = facts::live(&world.shared, world.workspace).unwrap();
        refresh::repo(&world.shared, &facts).await.unwrap();
        let root = world.root();
        let forge = async || checks_view(&world.shared, world.workspace).await.forge;
        assert_eq!(forge().await, Some(Forge::Github));
        world.set_forge(Some(ForgeSetting::None));
        assert_eq!(forge().await, None);
        world.set_forge(None);
        std::fs::rename(root.join(".git/config"), root.join(".git/kept")).unwrap();
        std::fs::write(root.join(".git/config"), "[unreadable").unwrap();
        assert_eq!(forge().await, None);
        std::fs::rename(root.join(".git/kept"), root.join(".git/config")).unwrap();
        world.set_origin("https://unknown.example.test/octocat/demo.git");
        assert_eq!(forge().await, None);
        git(&root, &["remote", "remove", "origin"]);
        assert_eq!(forge().await, None);
    }
}
