//! The Checks tab as the daemon sends it: the pull request as last seen,
//! its pill, the branch against its upstream and base, the conflicts, the
//! deployment preview and the last refresh's failure.

use std::str::FromStr as _;
use std::sync::Arc;

use ensemblr_core::WorkspaceId;
use ensemblr_core::forge::{Forge, ForgeSetting};
use ensemblr_core::review::merge::GitlabMergePolicy;
use ensemblr_core::review::{CommitId, pr};
use ensemblr_protocol::{ChecksView, GitStatusView, ReviewUpdate};
use gix::ObjectId;

use super::facts::{self, Facts};
use super::monitor::Known;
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
    let (forge, merge_policy) = match facts.as_ref() {
        Some(facts) => known_forge(shared, facts).await,
        None => (None, None),
    };
    if forge.is_none() {
        return view;
    }
    inner.with(workspace, |watched| {
        let now = facts::now();
        let awaiting = watched.awaiting_head(now);
        let checking = watched.checking(now);
        ChecksView {
            github: forge == Some(Forge::Github),
            forge,
            pushed_head: awaiting,
            merge_policy,
            pill: pr::pill(
                watched.stored.snapshot.as_ref(),
                checking,
                awaiting.is_some(),
            ),
            pr: watched.stored.snapshot.clone(),
            checking,
            deployment: watched.deployment.clone(),
            fetched_at: watched.stored.fetched_at,
            failure: watched.stored.failure.clone(),
            ..view
        }
    })
}

/// Returns the forge and cached merge policy for `facts`' selected remote in `shared`.
/// Repository identity ignores path case and display URLs. Only an absent remote
/// with automatic detection retains the checkout's GitHub CLI fallback.
async fn known_forge(shared: &Shared, facts: &Facts) -> (Option<Forge>, Option<GitlabMergePolicy>) {
    let setting = ensemblr_core::layers::forge(&facts.layers.layers()).0;
    if setting == ForgeSetting::None {
        return (None, None);
    }
    let Ok(url) = crate::git::cli::remote_url(&shared.config, &facts.root, &facts.remote).await
    else {
        return (None, None);
    };
    let known = lock(&shared.review.forge.inner.state)
        .repos
        .get(&facts.project)
        .cloned();
    let Some(url) = url else {
        return match (setting, known) {
            (ForgeSetting::Auto, Some(Known::Forge { repo, .. }))
                if repo.forge.forge == Forge::Github =>
            {
                (Some(Forge::Github), None)
            }
            (ForgeSetting::Auto, None) => (Some(Forge::Github), None),
            _ => (None, None),
        };
    };
    let Some(current) = crate::forge::classify_url(shared, &url, setting) else {
        return (None, None);
    };
    match known {
        Some(Known::Forge { repo, asked })
            if super::refresh::same_repo(&repo.forge, &current)
                || asked
                    .as_ref()
                    .is_some_and(|asked| super::refresh::same_repo(asked, &current)) =>
        {
            (Some(current.forge), repo.merge_policy)
        }
        _ => (Some(current.forge), None),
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
            },
        );
        assert_eq!(
            known_forge(&world.shared, &facts).await,
            (Some(Forge::Gitlab), expected)
        );
    }

    /// Auto retains the absent-remote GitHub fallback but rejects explicit unclassified addresses and opt-outs.
    #[tokio::test]
    async fn only_an_absent_auto_remote_keeps_the_github_fallback() {
        let world = World::new().await;
        let mut facts = facts::live(&world.shared, world.workspace).unwrap();
        refresh::repo(&world.shared, &facts).await.unwrap();
        git(&facts.root, &["remote", "remove", &facts.remote]);
        assert_eq!(
            known_forge(&world.shared, &facts).await.0,
            Some(Forge::Github)
        );
        facts.layers.committed.git.forge = Some(ForgeSetting::None);
        assert_eq!(known_forge(&world.shared, &facts).await, (None, None));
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
        assert_eq!(known_forge(&world.shared, &facts).await, (None, None));
    }
}
