//! The composer's Connectors panel (ADR 0145): closed with its count,
//! open with mixed statuses and settings, open with servers that failed,
//! a Codex Session's, read-only, a Pi Session's listed with none, and
//! before the Harness reports: no list yet, then the repository's alone.
//! At every size.

use ensemblr_client::{McpServerInfo, SessionState, SessionSummary, WorkspacesEvent};
use ensemblr_core::HarnessId;
use ensemblr_core::connector::{
    ConnectorKind, ConnectorLock, ConnectorSetting, ConnectorSource, ConnectorStatus,
};
use ensemblr_core::modes::SessionModes;
use ensemblr_ui::snapshots::SIZES;
use ensemblr_ui::title_bar::Chrome;
use gpui::{AnyView, App, Window};

use super::super::chat::fixtures;
use super::super::{Chromes, Scene};
use super::modes::{app, planning, shown_then};
use crate::state::app::Feed;

/// Every Connectors scene, at every size: the panel's list scrolls in the
/// room above the composer, which each window height changes (ADR 0116).
pub(super) fn scenes() -> Vec<Scene> {
    let scene = |name, build| Scene {
        name,
        sizes: &SIZES,
        chromes: Chromes::Both,
        build,
    };
    vec![
        scene("connectors-closed", closed),
        scene("connectors-open", open),
        scene("connectors-failed", failed),
        scene("connectors-read-only", read_only),
        scene("connectors-unlisted-closed", unlisted_closed),
        scene("connectors-unlisted", unlisted),
        scene("connectors-empty", empty),
        scene("connectors-repository", repository),
    ]
}

/// One Connector.
fn server(
    name: &str,
    source: ConnectorSource,
    kind: ConnectorKind,
    state: ConnectorStatus,
    tools: Option<u32>,
) -> McpServerInfo {
    McpServerInfo {
        state,
        tools,
        source,
        kind,
        ..McpServerInfo::named(name, "connected")
    }
}

/// A Session's mixed list: one of each status, Ask first and Off among
/// them.
fn mixed() -> Vec<McpServerInfo> {
    use ConnectorKind::{AppOnThisComputer, OnlineService, ProgramOnThisComputer};
    use ConnectorSource::{ClaudeAi, Plugin, Project, User};
    use ConnectorStatus::{Connected, Failed, NeedsAuth, Pending};
    vec![
        McpServerInfo {
            error: Some("connect ECONNREFUSED 127.0.0.1:8931".to_owned()),
            ..server("browser", Project, AppOnThisComputer, Failed, None)
        },
        server("docs", Project, ProgramOnThisComputer, Connected, Some(6)),
        McpServerInfo {
            setting: ConnectorSetting::AskFirst,
            ..server("linear", User, OnlineService, Connected, Some(23))
        },
        McpServerInfo {
            setting: ConnectorSetting::Off,
            ..server("postgres", User, ProgramOnThisComputer, Connected, Some(4))
        },
        server("plugin:hm:sentry", Plugin, OnlineService, NeedsAuth, None),
        server("claude.ai Slack", ClaudeAi, OnlineService, Pending, None),
    ]
}

/// The composer of a Session whose detail lists `servers`, or not yet,
/// on `harness`, the panel open when `open`.
fn with(
    servers: Option<Vec<McpServerInfo>>,
    harness: HarnessId,
    open: bool,
    chrome: Chrome,
    window: &mut Window,
    cx: &mut App,
) -> AnyView {
    let mut app = app(SessionState::Idle, SessionModes::default(), &[]);
    if let Some(summary) = app.store().sessions.get(&fixtures::session()).cloned() {
        let summary = SessionSummary { harness, ..summary };
        app.fold(Feed::Event(WorkspacesEvent::SessionsChanged(vec![summary])));
    }
    let mut detail = fixtures::idle_detail();
    detail.mcp_servers = servers;
    let rows = planning().into_iter().take(2).collect();
    shown_then(
        app,
        rows,
        detail,
        &[],
        chrome,
        window,
        cx,
        |composer, cx| {
            if open {
                composer.update(cx, crate::ui::chat::composer::ComposerView::show_connectors);
            }
        },
    )
}

/// The trigger closed, its count leaving out the Off one.
fn closed(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    with(
        Some(mixed()),
        HarnessId::ClaudeCode,
        false,
        chrome,
        window,
        cx,
    )
}

/// The panel open on the mixed list.
fn open(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    with(
        Some(mixed()),
        HarnessId::ClaudeCode,
        true,
        chrome,
        window,
        cx,
    )
}

/// Every server of the repository failed, one with a long reason.
fn failed(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let servers = vec![
        McpServerInfo {
            error: Some(
                "MCP error -32000: Connection closed. The server exited with code 1 before \
                 it answered initialize."
                    .to_owned(),
            ),
            ..server(
                "playwright",
                ConnectorSource::Project,
                ConnectorKind::ProgramOnThisComputer,
                ConnectorStatus::Failed,
                None,
            )
        },
        McpServerInfo {
            error: Some("spawn uvx ENOENT".to_owned()),
            ..server(
                "search",
                ConnectorSource::Project,
                ConnectorKind::ProgramOnThisComputer,
                ConnectorStatus::Failed,
                None,
            )
        },
    ];
    with(
        Some(servers),
        HarnessId::ClaudeCode,
        true,
        chrome,
        window,
        cx,
    )
}

/// A Codex Session's Connectors: listed, their settings locked.
fn read_only(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let lock = |info: McpServerInfo| McpServerInfo {
        lock: Some(ConnectorLock::HarnessSkipsGate),
        ..info
    };
    let servers = vec![
        lock(server(
            "github",
            ConnectorSource::Codex,
            ConnectorKind::OnlineService,
            ConnectorStatus::Connected,
            Some(41),
        )),
        lock(server(
            "files",
            ConnectorSource::Codex,
            ConnectorKind::ProgramOnThisComputer,
            ConnectorStatus::Connected,
            Some(3),
        )),
    ];
    with(Some(servers), HarnessId::Codex, true, chrome, window, cx)
}

/// Before the daemon lists them: the button without a count.
fn unlisted_closed(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    with(None, HarnessId::ClaudeCode, false, chrome, window, cx)
}

/// Before the daemon lists them, the panel open: they show once it starts.
fn unlisted(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    with(None, HarnessId::ClaudeCode, true, chrome, window, cx)
}

/// A Pi Session the daemon listed with none: the panel open on the empty
/// list, not on the wait for the Session to start.
fn empty(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    with(Some(Vec::new()), HarnessId::Pi, true, chrome, window, cx)
}

/// The repository's `.mcp.json` alone, before the Harness reports: status
/// unknown, and the user's own still to come.
fn repository(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let servers = ["docs", "playwright"]
        .into_iter()
        .map(|name| {
            server(
                name,
                ConnectorSource::Project,
                ConnectorKind::ProgramOnThisComputer,
                ConnectorStatus::Unknown,
                None,
            )
        })
        .collect();
    with(
        Some(servers),
        HarnessId::ClaudeCode,
        true,
        chrome,
        window,
        cx,
    )
}
