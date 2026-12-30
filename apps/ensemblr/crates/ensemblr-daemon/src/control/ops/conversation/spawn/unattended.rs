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
use rusqlite::Transaction;

use super::Picked;
use crate::sessions::{self, Opened, Unpicked};
use crate::shared::Shared;
use crate::store::StoreError;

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
    let choice = harnesses
        .implicit(&config)
        .map_err(|unpicked| match unpicked {
            Unpicked::Unavailable(_) => unstartable(&harnesses.infos(), wanted),
            Unpicked::FrontierOnly(harness) => only_frontier(harness),
        })?;
    Ok(Picked {
        harness: choice.harness,
        model: choice.model,
        thinking: choice.thinking,
    })
}

/// Why nothing starts on a `harness` with no standard model.
fn only_frontier(harness: HarnessId) -> String {
    format!("{} offers only frontier models", harness.word())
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
/// * `may` - what the transaction that records it must agree to
///   ([`sessions::open_if`]); its result stays held until the Session record is
///   installed and drops before its Harness starts.
///
/// # Errors
///
/// A [`Failure`] when the message is one an agent may not send or the open
/// fails.
pub(crate) async fn start_unattended<G: Send>(
    shared: &Arc<Shared>,
    root: UnattendedRoot,
    may: impl FnOnce(&Transaction<'_>) -> Result<G, StoreError> + Send,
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
        name: Some(title),
        prompt: Some(message),
        prompt_id: None,
        start: true,
        started_by: None,
        brief: None,
    };
    sessions::open_if(shared, opened, may).await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use ensemblr_control::{Origin, OriginKind};

    use super::super::{Caller, pick};
    use super::*;
    use crate::control::ops::workspace::tests::fixture::Fixture;

    /// What the daemon knows of `harness`.
    fn info(harness: HarnessId, readiness: Readiness) -> HarnessInfo {
        HarnessInfo {
            harness,
            readiness,
            program: None,
            can_branch: false,
        }
    }

    /// The Concierge, as it calls through the Ensemblr Bridge.
    fn concierge() -> Origin {
        Origin {
            memory: ensemblr_control::audience::MemoryUse::Off,
            kind: OriginKind::Concierge {
                task: "task".to_owned(),
                title: "Title".to_owned(),
                lease: ensemblr_control::LeaseId::from_bytes([1; 16]),
                projects: Vec::new(),
            },
            workspace: None,
            lineage: Lineage::ROOT,
            has_chat_tab: false,
            spelling: ensemblr_policy::Spelling::Mcp,
        }
    }

    #[tokio::test]
    async fn a_catalogue_that_marks_no_default_starts_only_a_standard_model_of_its_harness() {
        let (pro, plain) = (("gpt-6-pro", "GPT-6 Pro"), ("gpt-6", "GPT-6"));
        for (codex, standard) in [(vec![pro], None), (vec![pro, plain], Some("gpt-6"))] {
            let fixture = Fixture::new().await;
            let shared = &fixture.shared;
            shared.sessions.harnesses.pretend(&[
                (HarnessId::ClaudeCode, &[("sonnet", "Sonnet 5.6")]),
                (HarnessId::Codex, &codex),
            ]);
            shared.sessions.harnesses.unmark(HarnessId::Codex);
            shared
                .state
                .set_user_config(ensemblr_core::config::UserConfig {
                    default_model: Some("gpt-6-pro".to_owned()),
                    ..shared.state.user_config()
                });
            let origin = concierge();
            let caller = Caller::of(shared, &origin).unwrap();

            let listed = crate::control::ops::conversation::read::models(shared, &origin).unwrap();
            let pickup = unattended_model(shared).await;
            let spawn = pick(shared, &origin, &caller, None, None);

            assert_eq!(listed["defaultModelId"], serde_json::json!(standard));
            let Some(standard) = standard else {
                assert_eq!(
                    pickup.err(),
                    Some("codex offers only frontier models".to_owned())
                );
                assert!(spawn.is_err());
                continue;
            };
            for picked in [pickup.unwrap(), spawn.unwrap()] {
                assert_eq!(picked.harness, HarnessId::Codex);
                assert_eq!(picked.model.as_deref(), Some(standard));
            }
        }
    }

    #[tokio::test]
    async fn a_pickup_and_a_concierge_spawn_keep_the_harness_of_a_frontier_default() {
        let fixture = Fixture::new().await;
        let shared = &fixture.shared;
        shared.sessions.harnesses.pretend(&[
            (HarnessId::ClaudeCode, &[("sonnet", "Sonnet 5.6")]),
            (
                HarnessId::Codex,
                &[("gpt-6-pro", "GPT-6 Pro"), ("gpt-6", "GPT-6")],
            ),
        ]);
        shared
            .state
            .set_user_config(ensemblr_core::config::UserConfig {
                default_model: Some("gpt-6-pro".to_owned()),
                ..shared.state.user_config()
            });
        let origin = concierge();
        let caller = Caller::of(shared, &origin).unwrap();

        let pickup = unattended_model(shared).await.unwrap();
        let spawn = pick(shared, &origin, &caller, None, None).unwrap();

        for picked in [pickup, spawn] {
            assert_eq!(picked.harness, HarnessId::Codex);
            assert_eq!(picked.model.as_deref(), Some("gpt-6"));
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
