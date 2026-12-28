//! The screens, covers, notices and questions no other scene draws.

use ensemblr_client::{ClientError, SessionState, WorkState, WorkspaceSummary, WorkspacesEvent};
use ensemblr_core::integrations::{LinearIssueId, LinearOrganizationId, TrackerKey};
use ensemblr_ui::title_bar::Chrome;
use gpui::{AnyView, App, AppContext as _, Window};
use gpui_component::WindowExt as _;
use gpui_component::notification::Notification;

use super::{existing, guide};
use crate::model::workspaces::testing::workspace_id;
use crate::state::app::Feed;
use crate::state::layout::Layout;
use crate::ui::main_window::MainWindow;
use crate::ui::snapshots::surface::{Driver, Surface};
use crate::ui::snapshots::worktrees::{failed_window, window_on};
use crate::ui::snapshots::{chat, fixtures};

/// The open Workspace in the work state `state`, drawn with `chrome` in
/// `window` through `cx`. Returns the view.
fn busy(state: WorkState, chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let mut app = chat::timeline::app(SessionState::Idle);
    let selected = workspace_id(fixtures::SELECTED);
    let summary = app
        .store()
        .workspace(selected)
        .map(|summary| WorkspaceSummary {
            state,
            ..summary.clone()
        });
    if let Some(summary) = summary {
        app.fold(Feed::Event(WorkspacesEvent::WorkspaceChanged(summary)));
    }
    let app = cx.new(|_| app);
    let layout = cx.new(|_| Layout::in_memory());
    let main = cx.new(|cx| MainWindow::new(app, layout, chrome, window, cx));
    chat::timeline::open_kinds(&main, window, cx);
    main.into()
}

/// No daemon, because the service manager didn't start it, in `chrome` in
/// `window` through `cx`. Returns the view.
fn service(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let error = ClientError::Service {
        reason: "ensemblr-daemon.service: systemctl start failed; its log is \
                 `journalctl --user --unit ensemblr-daemon.service`"
            .to_owned(),
    };
    failed_window(error, chrome, window, cx)
}

/// Raises `note` through the window `d` drives.
fn toast(d: &mut Driver<'_>, note: Notification) {
    d.in_window("a toast", move |window, cx| {
        window.push_notification(note, cx);
    });
}

/// The toast an issue taken off the Backlog raises, with its Undo, through
/// the window `d` drives.
fn hidden_issue(d: &mut Driver<'_>) {
    d.in_window("the hidden issue's toast", |window, cx| {
        let app = cx.new(|_| fixtures::crowded());
        let key = TrackerKey::Linear {
            organization: LinearOrganizationId::new("org-1".to_owned()),
            issue: LinearIssueId::new("issue-1".to_owned()),
        };
        crate::state::trackers::undo_toast(&app, key, Some(window.window_handle()), cx);
    });
}

/// The plain crowded window in `chrome`, `window` and `cx`. Returns the view.
fn crowded(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    window_on(fixtures::crowded(), chrome, window, cx)
}

/// Returns this file's scenes.
pub(super) fn surfaces() -> Vec<Surface> {
    vec![
        guide(
            "guide-cover-creating",
            |c, w, cx| busy(WorkState::Creating, c, w, cx),
            None,
        ),
        guide(
            "guide-cover-archiving",
            |c, w, cx| busy(WorkState::Archiving, c, w, cx),
            None,
        ),
        guide(
            "guide-cover-moving",
            |c, w, cx| busy(WorkState::Moving, c, w, cx),
            None,
        ),
        guide("guide-no-daemon-service", service, None),
        guide(
            "guide-copy-menu",
            |c, w, cx| existing("timeline-kinds", c, w, cx),
            Some(|d| {
                d.hover("copy-more");
                d.click("copy-more");
            }),
        ),
        guide("guide-toast-issue-hidden", crowded, Some(hidden_issue)),
        guide(
            "guide-toast-fleet-shared",
            crowded,
            Some(|d| {
                let note = Notification::info(crate::strings::fleet::SHARED_NOTICE.get());
                toast(d, note.autohide(false));
            }),
        ),
        guide(
            "guide-issues-empty",
            crate::ui::snapshots::issues_view::issues_view_empty,
            None,
        ),
        guide(
            "guide-identity-remove",
            |c, w, cx| existing("integrations-secrets", c, w, cx),
            Some(|d| {
                d.scroll_into_view("infisical-remove", "settings-pane");
                d.click("infisical-remove");
                d.expect_dialog();
            }),
        ),
    ]
}
