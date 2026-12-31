//! A Session's title from the Text generation model (ADR 0147): once its
//! first line names the tab, the daemon asks the setting's model, else
//! the default `ensemblr_core::text_generation::default_model` picks, for a
//! title in the background, and the answer replaces the first line if
//! nothing renamed the tab meanwhile. A model that fails falls back to the
//! Session's own; when no model answers, the first line stays.
//!
//! Each ask is a one-shot through the user's own CLI, as a Session is: a
//! new process in an empty folder of the daemon's, with every tool call
//! asked of `ensemblr_policy::gate` and then refused, so the model only
//! writes text.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use ensemblr_core::permission::PermissionMode;
use ensemblr_core::queue::QueueSettings;
use ensemblr_core::text_generation::{self, title, title_prompt};
use ensemblr_core::{HarnessId, SessionId, ThinkingLevel, WorkspaceId};
use ensemblr_harness::{
    ContentBlock, Event, PermissionDecision, PermissionRequest, SessionStart, SpawnSettings,
};
use ensemblr_policy::{Call, Gate, Moment, Role, Spelling};

use super::harness::HarnessBackend;
use crate::shared::Shared;

/// The folder under the daemon's data directory each ask runs in.
const FOLDER: &str = "text-generation";

/// How long one ask may take, start to answer.
const ASK_TIMEOUT: Duration = Duration::from_secs(60);

/// What a refused tool call tells the model.
const NO_TOOLS: &str = "This request takes no tools. Reply with the title only.";

/// One model to ask: its Harness, the id the Harness takes, the level.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Ask {
    harness: HarnessId,
    model: Option<String>,
    thinking: Option<ThinkingLevel>,
}

/// Titles `session` from its first message `text` in the background,
/// replacing `provisional`, the first-line name it has now. With
/// `names_workspace`, the title names the Workspace too (ADR 0152).
pub(super) fn generate(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
    session: SessionId,
    text: &str,
    provisional: String,
    names_workspace: bool,
) {
    let asks = asks(shared, session);
    if asks.is_empty() {
        return;
    }
    let config = shared.state.user_config();
    let prompt = title_prompt(text, &config.title_instructions);
    let asking = Arc::clone(shared);
    let task = tokio::spawn(async move {
        let shared = asking;
        for ask in asks {
            match ask_once(&shared, workspace, &ask, &prompt).await {
                Ok(name) => {
                    super::naming::rename_if(&shared, workspace, session, &provisional, &name);
                    if names_workspace
                        && let Err(failure) =
                            crate::workspaces::retitle(&shared, workspace, &name).await
                    {
                        tracing::warn!(%workspace, ?failure, "couldn't name a Workspace from its title");
                    }
                    return;
                }
                Err(why) => tracing::warn!(
                    %session,
                    harness = ask.harness.word(),
                    model = ask.model.as_deref().unwrap_or("default"),
                    why,
                    "the Text generation model didn't title a Session"
                ),
            }
        }
    });
    shared.state.keep_task(task.abort_handle());
}

/// The models to ask, in order: the setting's, else the default; then
/// the Session's own, as long as a model was chosen to fall back from.
/// Empty when no small model runs here: the first line stays, as it did
/// before ADR 0147.
fn asks(shared: &Shared, session: SessionId) -> Vec<Ask> {
    let config = shared.state.user_config();
    let harnesses = &shared.sessions.harnesses;
    let catalogue = harnesses.catalogue();
    let chosen = config
        .text_generation_model
        .clone()
        .or_else(|| text_generation::default_model(&catalogue).map(|entry| entry.id.clone()));
    let Some(chosen) = chosen else {
        return Vec::new();
    };
    let quickest = catalogue
        .groups
        .iter()
        .flat_map(|group| &group.models)
        .find(|entry| entry.id == chosen)
        .and_then(|entry| entry.levels.first().copied());
    let thinking = config.text_generation_thinking.or(quickest);
    let mut asks = Vec::with_capacity(2);
    match harnesses.choose(Some(&chosen), thinking, &config) {
        Ok(choice) => asks.push(Ask {
            harness: choice.harness,
            model: choice.harness_model,
            thinking: choice.thinking,
        }),
        Err(failure) => tracing::warn!(
            model = chosen,
            ?failure,
            "the Text generation model can't run here; the Session's own titles it"
        ),
    }
    asks.extend(own(shared, session).filter(|own| !asks.contains(own)));
    asks
}

/// `session`'s own Harness, model and level, as recorded in `shared`.
fn own(shared: &Shared, session: SessionId) -> Option<Ask> {
    let records = shared.state.records();
    let (_, record) = records.session(session)?;
    Some(Ask {
        harness: record.harness,
        model: super::open::harness_model(record),
        thinking: record.thinking,
    })
}

/// Asks `ask`'s model for a title from `prompt`. Every tool call reaches the
/// gate, which [`run`] refuses, and a Codex whose hook can't run isn't
/// asked. `workspace` supplies the plain-variable Contributor mode opt-outs.
async fn ask_once(
    shared: &Shared,
    workspace: WorkspaceId,
    ask: &Ask,
    prompt: &str,
) -> Result<String, String> {
    let backend = shared
        .sessions
        .harnesses
        .backend(ask.harness)
        .ok_or("its Harness doesn't run here")?;
    let folder = folder(shared).await?;
    let layers = crate::settings::workspace_layers(shared, workspace)
        .map_err(|failure| failure.to_string())?;
    let settings = SpawnSettings {
        native_memory: !crate::memory::on(shared).map_err(|failure| failure.to_string())?,
        model: ask.model.clone(),
        effort: ask.thinking,
        contributor_mode: super::contributor_mode(shared, Some(&layers)),
        environment: super::harnesses::without_inherited_ensemblr(),
        gate_tool_calls: true,
        gate_fails_closed: true,
        ..SpawnSettings::new(&folder)
    };
    let answer = tokio::time::timeout(ASK_TIMEOUT, run(&backend, &settings, &folder, prompt))
        .await
        .map_err(|_| "it didn't answer in time".to_owned())??;
    title(&answer).ok_or_else(|| "its answer held no title".to_owned())
}

/// The empty folder the asks run in.
async fn folder(shared: &Shared) -> Result<PathBuf, String> {
    let folder = shared.config.places.data_dir.join(FOLDER);
    tokio::fs::create_dir_all(&folder)
        .await
        .map_err(|error| format!("its folder couldn't be made: {error}"))?;
    Ok(folder)
}

/// Starts a session, sends `prompt`, and reads the turn's text until it
/// ends. Every tool call is refused.
async fn run(
    backend: &HarnessBackend,
    settings: &SpawnSettings,
    folder: &Path,
    prompt: &str,
) -> Result<String, String> {
    let mut session = backend
        .start(settings, SessionStart::new_session())
        .await
        .map_err(|error| format!("it didn't start: {error}"))?;
    session
        .send_user_message(prompt)
        .await
        .map_err(|error| format!("the prompt wasn't sent: {error}"))?;
    let mut text = String::new();
    let outcome = loop {
        match session.next_event().await {
            None => break Err("it exited before answering".to_owned()),
            Some(Event::Result(result)) if result.is_error => {
                break Err(format!("its turn failed: {:?}", result.subtype));
            }
            Some(Event::Result(_)) => break Ok(std::mem::take(&mut text)),
            Some(Event::Assistant(message)) if message.parent_tool_use_id.is_none() => {
                if let Some(said) = said(&message.message.content) {
                    text = said;
                }
            }
            Some(Event::ToolGate(request) | Event::PermissionRequest(request)) => {
                let decision =
                    PermissionDecision::deny(refusal(backend.harness(), folder, &request));
                if let Err(error) = session.answer_permission(&request.id, decision).await {
                    break Err(format!("a tool call couldn't be refused: {error}"));
                }
            }
            Some(Event::Question(_)) => break Err("it asked a question".to_owned()),
            Some(_) => {}
        }
    };
    if let Err(error) = session.stop().await {
        tracing::debug!(%error, "a Text generation process didn't stop cleanly");
    }
    outcome
}

/// The text blocks of an assistant message, joined; `None` when it holds
/// none.
fn said(content: &[ContentBlock]) -> Option<String> {
    let text: String = content
        .iter()
        .filter_map(|block| match block {
            ContentBlock::Text { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect();
    (!text.trim().is_empty()).then_some(text)
}

/// What the model is told of a tool call: the gate's refusal, judged as a
/// Read only, AFK leaf in the empty folder, or, where the gate would let
/// it through, that this request takes no tools. Nothing here runs a tool.
fn refusal(harness: HarnessId, folder: &Path, request: &PermissionRequest) -> String {
    let moment = Moment {
        stopped: false,
        plan: false,
        afk: true,
        mode: PermissionMode::ReadOnly,
        role: Role::Leaf,
        harness,
        spelling: Spelling::of(harness),
        trusted: &[],
        queue: &QueueSettings {
            enabled: false,
            ..QueueSettings::default()
        },
        linked: &[],
        worktree: folder,
        root: None,
        memory_folders: &[],
        connectors: &[],
        annotated: &[],
    };
    let call = Call {
        tool: &request.tool_name,
        input: &request.input,
        sub_agent: request.agent_id.is_some(),
    };
    match ensemblr_policy::gate(&moment, &call) {
        Gate::Refuse(refusal) => refusal.message,
        Gate::Pass | Gate::Stopped | Gate::AskFirst { .. } | Gate::SubmitPlan { .. } => {
            NO_TOOLS.to_owned()
        }
    }
}
