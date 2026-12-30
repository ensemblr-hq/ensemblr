//! The README's picture of the Main window: an Orchestrator at work, its
//! transcript in the open tab and its delegation in the Agents tab. `just
//! readme-image` writes it into the guide.

use ensemblr_client::{WorkspaceSummary, WorkspacesEvent};
use ensemblr_core::activity::Mark;
use ensemblr_core::catalogue::{Catalogue, ModelEntry};
use ensemblr_core::review::pr::PrPill;
use ensemblr_core::{BaseBranch, BranchName, HarnessId, ThinkingLevel, WorkspaceName};
use ensemblr_ui::title_bar::Chrome;
use gpui::{AnyView, App, AppContext as _, Window};
use serde_json::json;

use super::super::chat::composer::{MakeTimeline, open_tab};
use super::super::chat::fixtures::{idle_detail, prompt, text, tool_call};
use super::super::chat::timeline::control_calls::row;
use super::super::fixtures::SELECTED;
use super::super::review::agents::{agent_id, agents_app};
use super::super::review::window_of;
use super::super::surface::Surface;
use super::agents::change_sessions;
use super::guide;
use crate::model::chat::TabKey;
use crate::model::chat::timeline::Row;
use crate::model::review::PanelTab;
use crate::model::workspaces::testing::workspace_id;
use crate::state::app::{AppState, Feed};
use crate::state::chat::timeline::SessionTimeline;
use crate::state::prefs::Prefs;

/// The Orchestrators' and the Manager's model.
const OPUS: &str = "claude-opus-5-6";

/// The model of the Leaf that waits and of the second tree's Manager.
const SONNET: &str = "claude-sonnet-5-6";

/// The Codex model of the settled Leaf and the reviewing chat.
const SOL: &str = "gpt-6.1-sol";

/// What the Orchestrator says of its Manager's split.
const SPLIT: &str = "The Manager split it between two Leaves:

| Part | Agent | State |
| --- | --- | --- |
| Row model and its tests | GPT-6.1 Sol | Done, six tests added |
| Strip above the composer | Sonnet 5.6 | Wants to run `cargo fmt` |";

/// What it says of the code, an entry of its own.
const WALK: &str =
    "One pass walks the tree, so a sub-agent always sits under the agent that started it:

```rust
fn rows(&self, parent: Option<SessionId>, out: &mut Vec<AgentRow>) {
    for agent in self.children(parent) {
        out.push(AgentRow::new(agent));
        self.rows(Some(agent.id), out);
    }
}
```";

/// Returns the README's scene.
pub(super) fn surfaces() -> Vec<Surface> {
    vec![guide("guide-readme-main-window", main_window, None)]
}

/// Returns the three models the scene's agents run on.
fn catalogue() -> Catalogue {
    let model = |id: &str, harness, provider: &str, name: &str| ModelEntry {
        id: id.to_owned(),
        harness,
        provider: provider.to_owned(),
        display_name: name.to_owned(),
        levels: vec![ThinkingLevel::High],
        default_level: Some(ThinkingLevel::High),
        is_default: id == OPUS,
        context_window: Some(200_000),
    };
    Catalogue::of([
        model(OPUS, HarnessId::ClaudeCode, "Anthropic", "Opus 5.6"),
        model(SONNET, HarnessId::ClaudeCode, "Anthropic", "Sonnet 5.6"),
        model(SOL, HarnessId::Codex, "OpenAI", "GPT-6.1 Sol"),
    ])
}

/// Folds Workspace `n` into `app` as `change` leaves it.
fn change_workspace(app: &mut AppState, n: u128, change: impl FnOnce(&mut WorkspaceSummary)) {
    if let Some(mut summary) = app.store().workspace(workspace_id(n)).cloned() {
        change(&mut summary);
        app.fold(Feed::Event(WorkspacesEvent::WorkspaceChanged(summary)));
    }
}

/// Returns the Agents scene's delegation on current models, in a working
/// Workspace named after its task and set to merge into `main`, with the
/// Orchestrator's tab open and no failure in the sidebar.
#[expect(clippy::unwrap_used, reason = "fixture names are valid")]
fn app() -> AppState {
    let mut app = agents_app();
    change_workspace(&mut app, SELECTED, |summary| {
        summary.name = WorkspaceName::new("Agents panel").unwrap();
        summary.branch = BranchName::new("you/agents-panel".to_owned()).unwrap();
        summary.base = BaseBranch::new("main").ok();
        summary.activity.mark = Mark::Working;
        summary.activity.running = 1;
    });
    change_workspace(&mut app, 8, |summary| summary.activity.mark = Mark::Idle);
    change_workspace(&mut app, 10, |summary| summary.pr = Some(PrPill::Ready));
    change_sessions(&mut app, |session| {
        let (harness, model) = if [3, 6].map(agent_id).contains(&session.id) {
            (HarnessId::Codex, SOL)
        } else if [4, 8].map(agent_id).contains(&session.id) {
            (HarnessId::ClaudeCode, SONNET)
        } else {
            (HarnessId::ClaudeCode, OPUS)
        };
        session.harness = harness;
        session.model = Some(model.to_owned());
        session.unread = 0;
    });
    app.chat_mut()
        .workspaces
        .entry(workspace_id(SELECTED))
        .or_default()
        .active = Some(TabKey::Session(agent_id(1)));
    app
}

/// Returns the Orchestrator's running turn: the hand-off to its Manager,
/// what came of it, and the wait it is in.
fn rows() -> Vec<Row> {
    let manager = agent_id(2).to_string();
    let title = "Build the Agents tab";
    vec![
        prompt(1, 1, "Ship the Agents panel: one row per sub-agent."),
        text(
            2,
            1,
            "I'll hand the tab and the strip to a Manager, then review the whole diff myself.",
        ),
        row(
            3,
            "ensemblr_start_conversation",
            json!({"title": title, "model": OPUS}),
            &json!({"chatTabId": manager, "model": {"displayName": "Opus 5.6"}}),
        ),
        row(
            4,
            "ensemblr_send_follow_up",
            json!({"agentSessionId": manager, "prompt": "Keep the rows in delegation order."}),
            &json!({"delivered": true}),
        ),
        text(5, 1, SPLIT),
        text(6, 1, WALK),
        tool_call(
            7,
            1,
            "ensemblr_wait_for_agents",
            json!({"targets": [manager]}),
            &[],
        ),
        Row::Live,
    ]
}

/// Returns the Main window over [`app`], [`rows`] in its open tab and the
/// right panel on Agents, in `chrome`, built in `window` through `cx`.
fn main_window(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let (main, review) = window_of(app(), chrome, true, PanelTab::Agents, window, cx);
    let app = review.read(cx).app().clone();
    Prefs::offline(&app, cx);
    if let Some(config) = Prefs::get(cx).map(|prefs| prefs.config.clone()) {
        config.update(cx, |config, cx| config.set_catalogue(catalogue(), cx));
    }
    let make: MakeTimeline = Box::new(|session, cx| {
        cx.new(|_| SessionTimeline::with_rows(session, rows(), Vec::new(), Some(idle_detail())))
    });
    open_tab(&main, Some(make), window, cx, |_, composer, _, cx| {
        if let Some(composer) = composer {
            let state = composer.read(cx).state().clone();
            state.update(cx, |state, _| state.set_catalogue(catalogue()));
        }
    });
    main.into()
}
