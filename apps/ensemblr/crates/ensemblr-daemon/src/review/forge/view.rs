//! The Checks tab as the daemon sends it: the pull request as last seen,
//! its pill, the branch against its upstream and base, the conflicts, the
//! deployment preview and the last refresh's failure.

use std::str::FromStr as _;
use std::sync::Arc;

use ensemblr_core::WorkspaceId;
use ensemblr_core::forge::{Forge, ForgeRepo};
use ensemblr_core::review::merge::GitlabMergePolicy;
use ensemblr_core::review::pr::{PrRef, PrSnapshot};
use ensemblr_core::review::{CommitId, pr};
use ensemblr_protocol::{ChecksView, Failure, GitStatusView, GithubThreads, ReviewUpdate};
use gix::ObjectId;

use super::facts::{self, Facts};
use super::monitor::{Known, Watched};
use super::refresh;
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
/// Cached forge fields are suppressed when the current remote or settings
/// resolve no forge, and the last refresh's failure alone stays when that
/// couldn't be read.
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
    let resolved = match facts.as_ref() {
        Some(facts) => known_forge(shared, facts).await,
        None => Ok(Resolved::default()),
    };
    shared.review.forge.inner.with(workspace, |watched| {
        let Ok(resolved) = resolved else {
            return ChecksView {
                failure: watched.stored.failure.clone(),
                ..view
            };
        };
        if resolved.forge.is_none() {
            return view;
        }
        let now = facts::now();
        let snapshot = resolved.snapshot(watched);
        let awaiting = snapshot.and_then(|_| watched.awaiting_head(now));
        let checking = snapshot.is_some() && watched.checking(now);
        ChecksView {
            github: resolved.forge == Some(Forge::Github),
            forge: resolved.forge,
            pushed_head: awaiting,
            merge_policy: resolved.merge_policy,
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

/// Whose review a Workspace may show: its forge, its cached GitLab merge
/// policy and every repository identity a stored pull request may belong to
/// (the remote's address and the repository the forge resolved it to, which
/// differs after a redirect). The default names none, so it shows nothing.
#[derive(Debug, Clone, PartialEq, Default)]
pub(super) struct Resolved {
    /// The forge to show, if any.
    forge: Option<Forge>,
    /// The cached GitLab merge policy of the matching repository.
    merge_policy: Option<GitlabMergePolicy>,
    /// The repositories a shown snapshot must belong to one of.
    repos: Vec<ForgeRepo>,
}

impl Resolved {
    /// Whether `pr` belongs to one of the repositories.
    pub(super) fn owns(&self, pr: &PrRef) -> bool {
        self.repos.iter().any(|repo| pr.belongs_to(repo))
    }

    /// The stored pull request of `watched`, when it may be shown.
    pub(super) fn snapshot<'a>(&self, watched: &'a Watched) -> Option<&'a PrSnapshot> {
        let snapshot = watched.stored.snapshot.as_ref();
        snapshot.filter(|snapshot| self.owns(&snapshot.pr))
    }

    /// The threads of `watched`'s pull request, none when it may not be shown.
    pub(super) fn threads(&self, watched: &Watched) -> GithubThreads {
        self.snapshot(watched)
            .map(|_| watched.threads())
            .unwrap_or_default()
    }
}

/// What `workspace` in `shared` may show of its stored review now: nothing
/// when its repository can't be read.
pub(super) async fn shown(shared: &Shared, workspace: WorkspaceId) -> Resolved {
    match facts::of(shared, workspace) {
        Ok(facts) => known_forge(shared, &facts).await.unwrap_or_default(),
        Err(_) => Resolved::default(),
    }
}

/// Returns the forge, cached merge policy and repository identities for
/// `facts`' selected remote in `shared`, none of them when it names no
/// verified repository. Repository identity ignores path case and display
/// URLs.
///
/// # Errors
///
/// The git or `gh` read that failed.
async fn known_forge(shared: &Shared, facts: &Facts) -> Result<Resolved, Failure> {
    let Some(current) = refresh::forge_of(shared, facts).await? else {
        return Ok(Resolved::default());
    };
    let known = lock(&shared.review.forge.inner.state)
        .repos
        .get(&facts.project)
        .cloned();
    Ok(match known {
        Some(Known { repo, asked, .. })
            if refresh::same_repo(&repo.forge, &current)
                || refresh::same_repo(&asked, &current) =>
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
    })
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
    use ensemblr_core::forge::ForgeSetting;
    use ensemblr_core::review::prompts::PromptAction;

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
        lock(&world.shared.review.forge.inner.state)
            .repos
            .insert(facts.project, Known { repo, asked: forge });
        let resolved = known_forge(&world.shared, &facts).await.unwrap();
        assert_eq!(resolved.forge, Some(Forge::Gitlab));
        assert_eq!(resolved.merge_policy, expected);
    }

    /// Auto rejects absent or mismatched remotes, and an explicit opt-out disables forge actions.
    #[tokio::test]
    async fn absent_or_mismatched_remotes_have_no_forge_actions() {
        let world = World::new().await;
        let mut facts = facts::live(&world.shared, world.workspace).unwrap();
        refresh::repo(&world.shared, &facts).await.unwrap();
        git(&facts.root, &["remote", "remove", &facts.remote]);
        assert_eq!(
            known_forge(&world.shared, &facts).await.unwrap().forge,
            None
        );
        facts.layers.committed.git.forge = Some(ForgeSetting::None);
        assert_eq!(
            known_forge(&world.shared, &facts).await.unwrap(),
            Resolved::default()
        );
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
        assert_eq!(
            known_forge(&world.shared, &facts).await.unwrap(),
            Resolved::default()
        );
    }

    /// An alias whose gh default matches its path retains explicit GitHub targeting.
    #[tokio::test]
    async fn an_alias_with_a_matching_default_keeps_explicit_github_targeting() {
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
        let resolved = known_forge(&world.shared, &facts).await.unwrap();
        assert_eq!(resolved.forge, Some(Forge::Github));
        assert!(
            resolved
                .repos
                .iter()
                .all(|repo| repo.host_path() == "github.com/octocat/demo")
        );
        refresh(&world.shared, world.workspace, false)
            .await
            .unwrap();
        assert!(world.log().lines().any(|line| {
            line.starts_with("pr view ") && line.contains("--repo github.com/octocat/demo")
        }));
        lock(&world.shared.review.forge.inner.state)
            .repos
            .remove(&facts.project);
        assert_eq!(
            known_forge(&world.shared, &facts).await.unwrap().forge,
            Some(Forge::Github)
        );
        assert_eq!(
            known_forge(&world.shared, &facts)
                .await
                .unwrap()
                .repos
                .len(),
            1
        );
    }

    /// An alias pointing at another path must not use gh's default repository.
    #[tokio::test]
    async fn alias_with_a_parent_default_has_no_forge_actions() {
        let world = World::new().await;
        let facts = facts::live(&world.shared, world.workspace).unwrap();
        refresh::repo(&world.shared, &facts).await.unwrap();
        git(
            &facts.root,
            &[
                "remote",
                "set-url",
                &facts.remote,
                "git@github-work:fork/demo.git",
            ],
        );
        assert_eq!(
            known_forge(&world.shared, &facts).await.unwrap(),
            Resolved::default()
        );
        assert!(refresh::repo(&world.shared, &facts).await.is_err());
        for action in [
            PromptAction::CreatePr {
                draft: false,
                title: String::new(),
                body: String::new(),
            },
            PromptAction::UpdatePr {
                title: String::new(),
                body: String::new(),
                title_touched: false,
                body_touched: false,
            },
            PromptAction::FixErrors { failing: vec![] },
        ] {
            assert_eq!(
                crate::review::forge::actions::send(
                    &world.shared,
                    world.workspace,
                    None,
                    None,
                    action
                )
                .await,
                Err(Failure::Review(
                    ensemblr_protocol::ReviewFailure::NotGithub
                ))
            );
        }
        assert!(!world.log().contains("pr create"));
        let metadata = world.gh.join("repo.json");
        let own = std::fs::read_to_string(&metadata)
            .unwrap()
            .replace("octocat/demo", "fork/demo");
        std::fs::write(&metadata, own).unwrap();
        git(
            &facts.root,
            &["config", "remote.origin.gh-resolved", "base"],
        );
        let repo = refresh::repo(&world.shared, &facts).await.unwrap();
        assert_eq!(repo.forge.host_path(), "github.com/fork/demo");
        git(
            &facts.root,
            &[
                "remote",
                "set-url",
                &facts.remote,
                "https://github.com/octocat/demo.git",
            ],
        );
        assert_eq!(
            known_forge(&world.shared, &facts).await.unwrap().repos[0].path,
            "octocat/demo"
        );
    }

    /// A cached target alone authorizes nothing: an unreadable remote hides the forge.
    #[tokio::test]
    async fn an_unreadable_remote_hides_the_forge() {
        let world = World::new().await;
        let mut facts = facts::live(&world.shared, world.workspace).unwrap();
        refresh::repo(&world.shared, &facts).await.unwrap();
        facts.root = facts.root.join("missing-directory");
        assert!(known_forge(&world.shared, &facts).await.is_err());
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

    /// A remote changed without the watcher hearing is read by the next view,
    /// as is an address an included config supplies.
    #[tokio::test]
    async fn a_changed_remote_is_read_on_the_next_view() {
        let world = World::new().await;
        let mut facts = facts::live(&world.shared, world.workspace).unwrap();
        assert_eq!(
            known_forge(&world.shared, &facts).await.unwrap().repos[0].path,
            "octocat/demo"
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
        assert_eq!(
            known_forge(&world.shared, &facts).await.unwrap().repos[0].path,
            "other/repo"
        );
        let included = world.temp.path().join("included");
        git(
            &facts.root,
            &["config", "include.path", included.to_str().unwrap()],
        );
        facts.remote = "review".to_owned();
        for path in ["more/repo", "third/repo"] {
            std::fs::write(
                &included,
                format!("[remote \"review\"]\n\turl = https://github.com/{path}.git\n"),
            )
            .unwrap();
            assert_eq!(
                known_forge(&world.shared, &facts).await.unwrap().repos[0].path,
                path
            );
        }
    }
}
