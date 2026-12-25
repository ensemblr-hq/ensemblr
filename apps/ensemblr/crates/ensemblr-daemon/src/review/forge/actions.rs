//! The review actions an agent does: the prompt from
//! `ensemblr_core::review::prompts`, sent to the chat the app picked or to
//! a new Session (the Review action's on the review model, named
//! "Review"); and the three the daemon does itself, the compare link for
//! Create PR manually, Mark ready, and retargeting the pull request when
//! its Workspace's Base branch changes.

use std::sync::Arc;

use ensemblr_core::followup::SendHow;
use ensemblr_core::forge::{self, Forge, ForgeRepo};
use ensemblr_core::message::Message;
use ensemblr_core::review::pr::{PrRef, PrState};
use ensemblr_core::review::prompts::{self, BriefContext, PromptAction};
use ensemblr_core::{SessionId, WorkspaceId};
use ensemblr_protocol::{Failure, NewSession, Request, Response, ReviewFailure, ReviewResponse};

use super::facts::{self, Facts};
use super::monitor::{AFTER_COMMAND, Extra};
use super::{fetch, refresh, view};
use crate::sessions;
use crate::shared::Shared;

/// The name of the Review action's Session.
const REVIEW_SESSION: &str = "Review";

/// The pull request the log linked, if any, while it is still the
/// branch's: a Workspace continued onto a successor (ADR 0156) leaves its
/// merged one behind.
fn linked(shared: &Shared, facts: &Facts) -> Option<PrRef> {
    shared.review.records.read(facts.workspace, |state| {
        state
            .pr
            .as_ref()
            .filter(|record| record.pr.head == facts.branch)
            .map(|record| record.pr.clone())
    })
}

/// `SendAction`: to `session`, else to a new Session that takes `new_id`
/// when the app named one. Pull request actions use GitHub's canonical
/// repository when available and fall back to the Workspace's remote slug.
///
/// # Errors
///
/// [`Failure::UnknownSession`] for a Session of another Workspace, and
/// what starting or sending to a Session fails with.
pub(in crate::review) async fn send(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
    session: Option<SessionId>,
    new_id: Option<SessionId>,
    action: PromptAction,
) -> Result<ReviewResponse, Failure> {
    let facts = facts::live(shared, workspace)?;
    let text = prompt(shared, &facts, &action).await?;
    let session = match session {
        Some(session) => {
            let ours = shared
                .state
                .records()
                .workspaces
                .get(&workspace)
                .is_some_and(|entry| entry.workspace.sessions.contains_key(&session));
            if !ours {
                return Err(Failure::UnknownSession { session });
            }
            session
        }
        None => open(shared, workspace, new_id, &action).await?,
    };
    let sent = sessions::handle(
        shared,
        Request::SendMessage {
            prompt_id: None,
            session,
            message: Message::text(text),
            how: SendHow::Auto,
        },
    )
    .await?;
    let Response::Sent { disposition } = sent else {
        tracing::error!(?sent, "SendMessage answered something else");
        return Err(Failure::Internal);
    };
    if matches!(
        action,
        PromptAction::CreatePr { .. } | PromptAction::UpdatePr { .. }
    ) {
        expect_command(shared, workspace);
    }
    Ok(ReviewResponse::ActionSent {
        session,
        disposition,
    })
}

/// Selects the pull request repository for `facts` using `shared`. A failed
/// metadata lookup keeps the remote slug and its github.com URL. `None` when
/// there is no repository to name; the git or `gh` read that failed is an
/// error.
async fn prompt_repository(shared: &Shared, facts: &Facts) -> Result<Option<ForgeRepo>, Failure> {
    let Some(asked) = refresh::forge_of(shared, facts).await? else {
        return Ok(None);
    };
    Ok(Some(
        match refresh::repo_for(shared, facts, Some(&asked)).await {
            Ok(repo) => repo.forge,
            Err(_) => asked,
        },
    ))
}

/// Composes `action` for `facts`' Workspace, using `shared` for the target
/// repository, linked pull request, and user settings. Refuses forge actions
/// with `NotGithub` when no verified target can be named, and names the linked
/// pull request only while it may be shown ([`view::shown`]).
async fn prompt(shared: &Shared, facts: &Facts, action: &PromptAction) -> Result<String, Failure> {
    let repository = match action {
        PromptAction::CreatePr { .. }
        | PromptAction::UpdatePr { .. }
        | PromptAction::FixErrors { .. } => Some(
            prompt_repository(shared, facts)
                .await?
                .ok_or(Failure::Review(ReviewFailure::NotGithub))?,
        ),
        _ => None,
    };
    let pr = match linked(shared, facts) {
        Some(pr) if view::shown(shared, facts.workspace).await.owns(&pr) => Some(pr),
        _ => None,
    };
    let co_author = shared.state.user_config().git.co_author_ensemblr;
    let steering = ensemblr_core::layers::prompts::resolved(&facts.layers.layers());
    let carried = facts.carried(None).await;
    let context = BriefContext {
        prompts: &steering,
        co_author,
        branch: &facts.branch,
        base: facts.base.as_ref(),
        remote: &facts.remote,
        repository: repository.as_ref().map(ForgeRepo::prompt_argument),
        pr: pr.as_ref(),
        carried: carried.as_ref(),
    };
    Ok(prompts::compose_for_forge(
        action,
        &context,
        repository.as_ref().map_or(Forge::Github, |repo| repo.forge),
    ))
}

/// A new Session for `action`, as `id` when the app named one: the Review
/// action's on the review model and level (else the defaults), and named
/// "Review".
async fn open(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
    id: Option<SessionId>,
    action: &PromptAction,
) -> Result<SessionId, Failure> {
    let review = matches!(action, PromptAction::Review);
    let config = shared.state.user_config();
    let new = NewSession {
        prompt_id: None,
        id,
        workspace,
        model: if review { config.review_model } else { None },
        thinking: if review { config.review_thinking } else { None },
        prompt: None,
        modes: None,
        linked: Vec::new(),
        worktree: None,
    };
    let started = sessions::handle(shared, Request::StartSession(new)).await?;
    let Response::SessionStarted { summary } = started else {
        tracing::error!(?started, "StartSession answered something else");
        return Err(Failure::Internal);
    };
    if review {
        let rename = Request::RenameSession {
            session: summary.id,
            name: REVIEW_SESSION.to_owned(),
        };
        if let Err(failure) = sessions::handle(shared, rename).await {
            tracing::warn!(%failure, "couldn't name the Review Session");
        }
    }
    Ok(summary.id)
}

/// A pull request command ran, or an agent was asked to run one: ask the
/// forge again at [`AFTER_COMMAND`]'s offsets from now.
pub(super) fn expect_command(shared: &Shared, workspace: WorkspaceId) {
    shared
        .review
        .forge
        .inner
        .poke_and_follow(workspace, Extra::Command, &AFTER_COMMAND);
}

/// `CompareUrl`: the forge's page for a new pull request from the branch
/// into its base.
///
/// # Errors
///
/// [`ReviewFailure::NotGithub`], or what the forge CLI fails with reading
/// the repository.
pub(in crate::review) async fn compare_url(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
) -> Result<ReviewResponse, Failure> {
    let facts = facts::live(shared, workspace)?;
    let repo = refresh::repo(shared, &facts).await?;
    let base = linked(shared, &facts)
        .filter(|pr| pr.belongs_to(&repo.forge))
        .map(|pr| pr.base.as_str().to_owned())
        .or_else(|| facts.base_name());
    let url = forge::new_change_url(&repo.forge, base.as_deref(), facts.branch.as_str());
    Ok(ReviewResponse::Url { url })
}

/// `MarkReady`: `gh pr ready`, then a refresh.
///
/// # Errors
///
/// [`ReviewFailure::NoPullRequest`], or what `gh` fails with.
pub(in crate::review) async fn mark_ready(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
) -> Result<Response, Failure> {
    let facts = facts::live(shared, workspace)?;
    let repo = refresh::repo(shared, &facts).await?;
    refresh::load(shared, workspace);
    let number = shared
        .review
        .forge
        .inner
        .with(workspace, |watched| {
            watched
                .stored
                .snapshot
                .as_ref()
                .filter(|snapshot| snapshot.pr.belongs_to(&repo.forge))
                .map(|snapshot| snapshot.pr.number)
        })
        .or_else(|| {
            linked(shared, &facts)
                .filter(|pr| pr.belongs_to(&repo.forge))
                .map(|pr| pr.number)
        })
        .ok_or(Failure::Review(ReviewFailure::NoPullRequest))?;
    fetch::pr_ready(&shared.config, &facts.worktree, &repo, number).await?;
    if let Err(failure) = refresh(shared, workspace, false).await {
        tracing::debug!(%failure, "the refresh after Mark ready failed");
    }
    Ok(Response::Done)
}

/// `SetBase`'s half on GitHub: the branch's open pull request, as last
/// seen, moves to `base` (`gh pr edit --base`), and is asked for again
/// soon. No pull request, a merged or closed one, or one already into
/// `base` is left alone. A cached pull request on a different repository
/// triggers a refresh.
///
/// # Errors
///
/// What `gh` fails with.
pub(crate) async fn retarget(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
    base: &str,
) -> Result<(), Failure> {
    let facts = facts::of(shared, workspace)?;
    refresh::load(shared, workspace);
    let open = shared.review.forge.inner.with(workspace, |watched| {
        watched
            .stored
            .snapshot
            .as_ref()
            .filter(|seen| seen.pr.head == facts.branch && seen.pr.base.as_str() != base)
            .filter(|seen| matches!(seen.state, PrState::Open | PrState::Draft))
            .map(|seen| seen.pr.clone())
    });
    let Some(pr) = open else {
        return Ok(());
    };
    let repo = refresh::repo(shared, &facts).await?;
    if pr.belongs_to(&repo.forge) {
        fetch::pr_edit_base(&shared.config, &facts.worktree, &repo, pr.number, base).await?;
    }
    super::poke(shared, workspace);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::review::forge::fixture::{World, git};

    /// A prompt takes the linked pull request's base only while the remote
    /// still names that pull request's repository.
    #[tokio::test]
    async fn a_prompt_leaves_out_another_repositorys_pull_request() {
        let world = World::new().await;
        let name = format!("pr-{}.json", world.branch);
        let request = std::fs::read_to_string(world.gh.join(&name)).unwrap();
        world.write(
            &name,
            &request.replace(r#""baseRefName":"main""#, r#""baseRefName":"release-9""#),
        );
        refresh(&world.shared, world.workspace, false)
            .await
            .unwrap();
        let facts = facts::live(&world.shared, world.workspace).unwrap();
        let action = PromptAction::ResolveConflicts { files: Vec::new() };
        let asked = prompt(&world.shared, &facts, &action).await.unwrap();
        assert!(asked.contains("release-9"), "{asked}");

        let other = "https://github.com/fork/demo.git";
        git(&facts.root, &["remote", "set-url", &facts.remote, other]);
        let asked = prompt(&world.shared, &facts, &action).await.unwrap();
        assert!(!asked.contains("release-9"), "{asked}");
    }
}
