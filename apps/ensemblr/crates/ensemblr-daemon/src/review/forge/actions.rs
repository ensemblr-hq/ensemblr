//! The review actions an agent does: the prompt from
//! `ensemblr_core::review::prompts`, sent to the chat the app picked or to
//! a new Session (the Review action's on the review model, named
//! "Review"); and the three the daemon does itself, the compare link for
//! Create PR manually, Mark ready, and retargeting the pull request when
//! its Workspace's Base branch changes.

use std::sync::Arc;

use ensemblr_core::control::{Lineage, SpawnKind};
use ensemblr_core::followup::SendHow;
use ensemblr_core::forge::{self, Forge, ForgeRepo};
use ensemblr_core::message::Message;
use ensemblr_core::review::pr::{PrSnapshot, PrState};
use ensemblr_core::review::prompts::{self, BriefContext, PromptAction};
use ensemblr_core::{SessionId, WorkspaceId};
use ensemblr_protocol::{Failure, NewSession, Request, Response, ReviewFailure, ReviewResponse};

use super::facts::{self, Facts};
use super::monitor::{AFTER_COMMAND, Extra};
use super::{fetch, refresh};
use crate::sessions;
use crate::shared::Shared;

/// The name of the Review action's Session.
const REVIEW_SESSION: &str = "Review";

/// `SendAction`: to `session`, else to a new Session that takes `new_id`
/// when the app named one. Pull request actions use GitHub's canonical
/// repository when available and fall back to the Workspace's remote slug.
/// `shared` supplies the daemon; `claim` briefs a Task’s review at Harness delivery.
/// Returns the Session and disposition of the sent action.
///
/// # Errors
///
/// [`Failure::UnknownSession`] for a Session of another Workspace, and
/// what starting or sending to a Session fails with.
pub(crate) async fn send(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
    session: Option<SessionId>,
    new_id: Option<SessionId>,
    action: PromptAction,
    claim: Option<crate::control::bridge::Claim>,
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
    let sent =
        sessions::send_agent(shared, session, Message::text(text), SendHow::Auto, claim).await?;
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

/// The repository a prompt has the agent act on for `facts`: the forge's own
/// name for it, or the remote's when that can't be read.
///
/// # Errors
///
/// The git or `gh` read that failed, or `NotGithub` when no verified target can
/// be named.
async fn prompt_repository(shared: &Shared, facts: &Facts) -> Result<ForgeRepo, Failure> {
    let asked = refresh::forge_of(shared, facts).await?;
    Ok(refresh::repo_for(shared, facts, &asked)
        .await
        .map_or(asked, |repo| repo.forge))
}

/// Composes `action` for `facts`' Workspace, using `shared` for the target
/// repository, the pull request that may be shown ([`refresh::current`]), and
/// user settings. Refuses forge actions when no verified target can be named.
async fn prompt(shared: &Shared, facts: &Facts, action: &PromptAction) -> Result<String, Failure> {
    let repository = match action {
        PromptAction::CreatePr { .. }
        | PromptAction::UpdatePr { .. }
        | PromptAction::FixErrors { .. } => Some(prompt_repository(shared, facts).await?),
        _ => None,
    };
    let pr = refresh::current(shared, facts.workspace)
        .await
        .map(|snapshot| snapshot.pr);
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
/// "Review". With Shared memory on it is marked a review, so it recalls and
/// never saves.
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
    let lineage = if review && crate::memory::on(shared)? {
        Lineage {
            spawn: Some(SpawnKind::Review),
            ..Lineage::ROOT
        }
    } else {
        Lineage::ROOT
    };
    let started = sessions::start_on(shared, new, None, lineage).await?;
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
    let base = refresh::current(shared, workspace)
        .await
        .filter(|seen| seen.pr.belongs_to(&repo.forge))
        .map(|seen| seen.pr.base.as_str().to_owned())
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
    let number = refresh::current(shared, workspace)
        .await
        .filter(|seen| seen.pr.belongs_to(&repo.forge))
        .map(|seen| seen.pr.number)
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
/// `base` is left alone, and so is one of a repository the remote no longer
/// names.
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
    let open = refresh::current(shared, workspace)
        .await
        .filter(|seen| seen.pr.base.as_str() != base)
        .filter(|seen| matches!(seen.state, PrState::Open | PrState::Draft));
    let Some(PrSnapshot { pr, .. }) = open else {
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
    use crate::review::forge::fixture::World;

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

        world.set_origin("https://github.com/fork/demo.git");
        let asked = prompt(&world.shared, &facts, &action).await.unwrap();
        assert!(!asked.contains("release-9"), "{asked}");
    }
}
