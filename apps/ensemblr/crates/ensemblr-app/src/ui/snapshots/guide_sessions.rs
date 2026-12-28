//! The guide's pictures of Sessions, approvals, the timeline and the Compute
//! queue settings, at 1440x900 only.

use ensemblr_client::{
    ConfirmationKind, PendingApproval, PendingConfirmation, SessionDetail, SessionState,
    SessionSummary,
};
use ensemblr_core::HarnessId;
use ensemblr_core::checkpoint::TurnId;
use ensemblr_core::config::resolve::Source;
use ensemblr_core::config::spec::SettingId;
use ensemblr_core::control::ConfirmationId;
use ensemblr_core::modes::SessionModes;
use ensemblr_core::permission::AskReason;
use ensemblr_core::timeline::{EntryKind, SessionNotice};
use ensemblr_ui::snapshots::SIZES;
use ensemblr_ui::title_bar::Chrome;
use gpui::{AnyView, App, AppContext as _, Entity, Global, Window};
use serde_json::json;

use super::chat::composer::{self, MakeTimeline};
use super::chat::{fixtures, timeline};
use super::fixtures::SELECTED;
use super::surface::{Act, Build, Surface};
use super::{Chromes, settings};
use crate::model::chat::TabKey;
use crate::model::chat::timeline::Row;
use crate::model::settings::Pane;
use crate::model::workspaces::testing::workspace_id;
use crate::state::app::AppState;
use crate::state::chat::timeline::SessionTimeline;
use crate::state::control::Confirmations;
use crate::state::layout::Layout;
use crate::ui::chat::tabs::TabStrip;
use crate::ui::main_window::MainWindow;

/// The one size the guide is pictured at.
const GUIDE: &[(&str, f32, f32)] = &[SIZES[2]];

/// The chat tab strip of the window a scene built, for its act to reach.
struct Strip(Entity<TabStrip>);

impl Global for Strip {}

/// Returns every scene of this file.
pub(super) fn surfaces() -> Vec<Surface> {
    let scene = |name, build: Build, act: Option<Act>| Surface {
        name,
        sizes: GUIDE,
        chromes: Chromes::Both,
        build,
        act,
    };
    vec![
        scene("guide-sessions-tab-group", tab_group, None),
        scene(
            "guide-sessions-tab-rename",
            renaming,
            Some(|d| {
                d.in_window("the rename of the second tab", |window, cx| {
                    window.activate_window();
                    let strip = cx.global::<Strip>().0.clone();
                    let second = ensemblr_core::SessionId::from_uuid(uuid::Uuid::from_u128(
                        0x0194_0000_0000_7000_8000_0000_0000_0002,
                    ));
                    strip.update(cx, |strip, cx| strip.start_rename(second, window, cx));
                });
            }),
        ),
        scene(
            "guide-sessions-prompt-menu",
            prompt_menu,
            Some(|d| d.right_click_above_bottom("chat-timeline", 252.)),
        ),
        scene("guide-sessions-approval-connector", connector_ask, None),
        scene("guide-sessions-confirm-merge", confirm_merge, None),
        scene("guide-sessions-mode-dividers", mode_dividers, None),
        scene(
            "guide-sessions-compute-queue",
            compute_queue,
            Some(|d| d.scroll_down("settings-pane", 700.)),
        ),
    ]
}

/// The Main window in `chrome` on `app`, its open tab showing `rows` with
/// `detail`, built in `window` through `cx`.
fn shown(
    app: AppState,
    rows: Vec<Row>,
    detail: SessionDetail,
    chrome: Chrome,
    window: &mut Window,
    cx: &mut App,
) -> AnyView {
    let app = cx.new(|_| app);
    let layout = cx.new(|_| Layout::in_memory());
    let main = cx.new(|cx| MainWindow::new(app, layout, chrome, window, cx));
    let make: MakeTimeline = Box::new(move |session, cx| {
        cx.new(|_| SessionTimeline::with_rows(session, rows, Vec::new(), Some(detail)))
    });
    composer::open_tab(&main, Some(make), window, cx, |_, _, _, _| {});
    main.into()
}

/// An Orchestrator's tab with two sub-agents beside it, the first open, and
/// another root chat after the divider.
fn tab_group(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let id = |n: u128| {
        ensemblr_core::SessionId::from_uuid(uuid::Uuid::from_u128(
            0x0194_0000_0000_7000_8000_0000_0000_0d00 + n,
        ))
    };
    let tab = |n: u128, name: &str, state, depth, parent: Option<u128>| SessionSummary {
        name: Some(name.to_owned()),
        rank: format!("{n:0>4}"),
        depth,
        parent: parent.map(id),
        ..SessionSummary::new(
            id(n),
            workspace_id(SELECTED),
            HarnessId::ClaudeCode,
            Some("claude-opus-4-1".to_owned()),
            state,
        )
    };
    let sessions = vec![
        tab(1, "Ship the login fix", SessionState::Running, 0, None),
        tab(2, "Fix the redirect", SessionState::Running, 1, Some(1)),
        tab(3, "Review the diff", SessionState::Idle, 1, Some(1)),
        tab(4, "Release notes", SessionState::Idle, 0, None),
    ];
    let app = composer::app_with(sessions, TabKey::Session(id(2)), None);
    let rows = vec![
        fixtures::prompt(1, 1, "Keep the deep link through the sign-in redirect."),
        fixtures::text(2, 1, "Reading `auth/redirect.rs` and its tests first."),
    ];
    shown(app, rows, fixtures::idle_detail(), chrome, window, cx)
}

/// Two chat tabs, the second of which the menu renames.
fn renaming(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let rows = vec![
        fixtures::prompt(1, 1, "Keep the deep link through the sign-in redirect."),
        fixtures::text(2, 1, "Done. The path is read back after sign-in."),
    ];
    let app = timeline::app(SessionState::Idle);
    let view = shown(app, rows, fixtures::idle_detail(), chrome, window, cx);
    if let Some(strip) = view
        .clone()
        .downcast::<MainWindow>()
        .ok()
        .and_then(|main| main.read(cx).chat().read(cx).strip().cloned())
    {
        cx.set_global(Strip(strip));
    }
    view
}

/// A prompt with a Checkpoint in a Session that can branch, for its menu.
fn prompt_menu(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let prompt = fixtures::alone(fixtures::entry(
        1,
        1,
        EntryKind::UserPrompt {
            text: "Keep the deep link through the sign-in redirect, and add a test that signs in from a shared link.".to_owned(),
            steered: false,
            tokens: Vec::new(),
            tray: Vec::new(),
            linked: Vec::new(),
            checkpoint: Some(TurnId::from_uuid(uuid::Uuid::from_u128(
                0x0196_0000_0000_7000_8000_0000_0000_0001,
            ))),
            prompt_id: None,
            continued_by: None,
        },
    ));
    let rows = vec![
        prompt,
        fixtures::text(
            2,
            1,
            "Done. The path is stored before the redirect and read back after sign-in.",
        ),
    ];
    let app = timeline::app(SessionState::Idle);
    shown(app, rows, fixtures::idle_detail(), chrome, window, cx)
}

/// A pending call to a tool of a Connector set to Ask first.
fn connector_ask(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let tool = "mcp__linear__create_issue";
    let input = json!({"title": "Deep links are lost at sign-in", "team": "Studio"});
    let rows = vec![
        fixtures::prompt(1, 1, "File an issue for the lost deep links."),
        fixtures::text(2, 1, "Creating it in Linear."),
        fixtures::alone(fixtures::entry(
            3,
            1,
            EntryKind::ApprovalRequested {
                request: "perm-1".to_owned(),
                tool: tool.to_owned(),
                input: input.clone(),
                reason: AskReason::ConnectorAskFirst,
            },
        )),
    ];
    let detail = SessionDetail {
        approvals: vec![PendingApproval {
            request: "perm-1".to_owned(),
            tool: tool.to_owned(),
            input,
            reason: AskReason::ConnectorAskFirst,
            parent_call: None,
        }],
        ..fixtures::idle_detail()
    };
    let app = timeline::app(SessionState::AwaitingApproval);
    shown(app, rows, detail, chrome, window, cx)
}

/// The open tab's own request to merge the pull request, awaiting the user.
fn confirm_merge(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    Confirmations::showing(
        vec![PendingConfirmation {
            id: ConfirmationId::from_uuid(uuid::Uuid::from_u128(
                0x0197_0000_0000_7000_8000_0000_0000_0d01,
            )),
            workspace: Some(workspace_id(SELECTED)),
            session: Some(fixtures::session()),
            kind: ConfirmationKind::ControlWrite {
                op: "mergePullRequest".to_owned(),
            },
        }],
        cx,
    );
    let rows = vec![
        fixtures::prompt(1, 1, "The checks passed. Merge the pull request."),
        fixtures::text(2, 1, "All checks are green. Asking to merge it."),
    ];
    let app = timeline::app(SessionState::AwaitingApproval);
    shown(app, rows, fixtures::idle_detail(), chrome, window, cx)
}

/// Three turns, a mode divider before the second and before the third.
fn mode_dividers(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let plan = SessionModes {
        plan: true,
        afk: false,
    };
    let afk = SessionModes {
        plan: false,
        afk: true,
    };
    let changed = |seq, turn, modes, before| {
        fixtures::alone(fixtures::entry(
            seq,
            turn,
            EntryKind::Notice {
                notice: SessionNotice::ModesChanged { modes, before },
                detail: None,
            },
        ))
    };
    let rows = vec![
        fixtures::prompt(1, 1, "Where is the sign-in redirect handled?"),
        fixtures::text(
            2,
            1,
            "In `auth/redirect.rs`, called from `auth/callback.rs`.",
        ),
        changed(3, 2, plan, SessionModes::OFF),
        fixtures::prompt(4, 2, "Plan how to keep deep links through it."),
        fixtures::text(
            5,
            2,
            "Store the path before redirecting, then read it back.",
        ),
        changed(6, 3, afk, plan),
        fixtures::prompt(7, 3, "Go ahead. I'll be back in an hour."),
        fixtures::text(8, 3, "Working on it, and I'll note any assumption I make."),
    ];
    let app = timeline::app(SessionState::Idle);
    shown(app, rows, fixtures::idle_detail(), chrome, window, cx)
}

/// Settings, General, with one pattern in each of the Compute queue's lists.
fn compute_queue(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let set = |id, value| (id, value, Source::Config, false);
    let mut values = settings::usual();
    values.extend([
        set(SettingId::QueueExtraPatterns, json!(["just e2e*"])),
        set(SettingId::QueueExemptPatterns, json!(["cargo fmt*"])),
    ]);
    settings::on_settings(
        Pane::General,
        settings::snapshot(&values),
        |_, _| {},
        chrome,
        window,
        cx,
    )
}
