//! A root Session no one watches, what issue pickup starts (ADR 0275). It
//! goes through the daemon's own open, with no Control token, and follows the
//! model rules of a spawn that names no model.

use std::sync::Arc;

use ensemblr_core::automation::AutomationRef;
use ensemblr_core::control::Lineage;
use ensemblr_core::message::Message;
use ensemblr_core::modes::SessionModes;
use ensemblr_core::session::resolve;
use ensemblr_core::{HarnessId, SessionId, WorkspaceId};
use ensemblr_protocol::{Failure, HarnessInfo, Readiness};

use super::{Picked, standard};
use crate::sessions::{self, Opened};
use crate::shared::Shared;

/// The root Session to start.
pub(crate) struct UnattendedRoot {
    /// The id the caller picked.
    pub(crate) id: SessionId,
    /// Its Workspace.
    pub(crate) workspace: WorkspaceId,
    /// The automation run that starts it.
    pub(crate) automation: AutomationRef,
    /// Its model, from [`unattended_model`].
    pub(crate) picked: Picked,
    /// Its tab's name, which the agent may replace.
    pub(crate) title: String,
    /// Its first message.
    pub(crate) message: Message,
}

/// The model and level an unattended start opens on: the app's default, never
/// of the frontier tier, on a Harness that runs.
///
/// # Errors
///
/// Why none can start, naming the Harness the daemon knows to be missing or
/// signed out.
pub(crate) async fn unattended_model(shared: &Shared) -> Result<Picked, String> {
    let harnesses = &shared.sessions.harnesses;
    harnesses.probed(None).await;
    let config = shared.state.user_config();
    let wanted = config
        .default_model
        .as_deref()
        .and_then(resolve)
        .map(|(harness, _)| harness);
    let config = standard(shared, config);
    let choice = harnesses
        .choose(None, None, &config)
        .map_err(|_| unstartable(&harnesses.infos(), wanted))?;
    Ok(Picked {
        harness: choice.harness,
        model: choice.model,
        thinking: choice.thinking,
    })
}

/// Why no Harness could be chosen: what `infos` says of the `wanted` one, else
/// of one that is signed out.
fn unstartable(infos: &[HarnessInfo], wanted: Option<HarnessId>) -> String {
    let named = infos
        .iter()
        .find(|info| Some(info.harness) == wanted)
        .or_else(|| {
            infos
                .iter()
                .find(|info| matches!(info.readiness, Readiness::NotSignedIn))
        });
    match named.map(|info| (info.harness.word(), &info.readiness)) {
        Some((harness, Readiness::NotSignedIn)) => format!("{harness} isn't signed in"),
        Some((harness, Readiness::NotInstalled)) => format!("{harness} isn't installed"),
        Some((harness, _)) => format!("{harness} can't run here"),
        None => "no Harness can run here".to_owned(),
    }
}

/// Opens `root` as an Orchestrator with AFK on and sends it its first message.
///
/// # Arguments
///
/// * `shared` - the daemon's state.
/// * `root` - the Session to start.
///
/// # Errors
///
/// A [`Failure`] when the message is one an agent may not send or the open
/// fails.
pub(crate) async fn start_unattended(
    shared: &Arc<Shared>,
    root: UnattendedRoot,
) -> Result<(), Failure> {
    sessions::check_agent_message(&root.message)?;
    let UnattendedRoot {
        id,
        workspace,
        automation,
        picked,
        title,
        message,
    } = root;
    let opened = Opened {
        id: Some(id),
        workspace,
        harness: picked.harness_alone(),
        model: picked.model,
        thinking: picked.thinking,
        modes: SessionModes {
            plan: false,
            afk: true,
        },
        linked: Vec::new(),
        worktree: None,
        lineage: Lineage::started_by(automation),
        name: Some(title.clone()),
        prompt: Some(message),
        prompt_id: None,
        start: true,
        started_by: None,
        brief: None,
    };
    sessions::open(shared, opened).await?;
    super::super::named(shared, id, &title);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What the daemon knows of `harness`.
    fn info(harness: HarnessId, readiness: Readiness) -> HarnessInfo {
        HarnessInfo {
            harness,
            readiness,
            program: None,
            can_branch: false,
        }
    }

    #[test]
    fn a_start_that_cannot_happen_names_the_harness() {
        let infos = [
            info(HarnessId::ClaudeCode, Readiness::NotInstalled),
            info(HarnessId::Codex, Readiness::NotSignedIn),
        ];
        assert_eq!(unstartable(&infos, None), "codex isn't signed in");
        assert_eq!(
            unstartable(&infos, Some(HarnessId::ClaudeCode)),
            "claude-code isn't installed"
        );
        assert_eq!(unstartable(&[], None), "no Harness can run here");
    }
}
