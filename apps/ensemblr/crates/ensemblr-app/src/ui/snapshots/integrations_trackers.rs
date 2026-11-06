//! Phase 14's Backlog scenes: mixed Tracker issue cards, stale cached
//! GitHub data with its banner, and New Workspace's Issues tab.

use ensemblr_client::WorkspacesEvent;
use ensemblr_client::integrations::{SourceFreshness, SourceProblem, TrackerSource, TrackersEvent};
use ensemblr_core::integrations::{IssueState, Person, TrackerIssue, TrackerKey};
use ensemblr_ui::snapshots::SIZES;
use ensemblr_ui::title_bar::Chrome;
use gpui::{AnyView, App, AppContext as _, Window};

use super::{Chromes, Scene};
use crate::model::View;
use crate::model::workspaces::testing::{project, project_id};
use crate::state::app::{AppState, Feed};
use crate::state::layout::Layout;
use crate::ui::main_window::MainWindow;

pub(super) fn scenes() -> Vec<Scene> {
    let scene = |name, build| Scene {
        name,
        sizes: &SIZES,
        chromes: Chromes::Both,
        build,
    };
    vec![
        scene("backlog-issues", backlog),
        scene("backlog-stale", stale),
        scene("new-workspace-issues", picker),
    ]
}

fn issue(number: u64, title: &str, priority: u8) -> TrackerIssue {
    TrackerIssue {
        key: TrackerKey::Github {
            repo: "ensemblr-hq/ensemblr".to_owned(),
            number,
        },
        identifier: format!("#{number}"),
        title: title.to_owned(),
        url: format!("https://github.com/ensemblr-hq/ensemblr/issues/{number}"),
        team: None,
        project_name: None,
        priority,
        state: IssueState::Open,
        assignee: number.is_multiple_of(2).then(|| Person {
            id: "sam".to_owned(),
            name: "Sam Rivera".to_owned(),
        }),
        organization_name: None,
        account: None,
        takers: vec![project_id(1)],
        updated_at: format!("2026-10-{:02}T09:30:00Z", 20 + number.min(7)),
    }
}

fn window(
    failed: bool,
    chrome: Chrome,
    window: &mut Window,
    cx: &mut App,
) -> (gpui::Entity<AppState>, gpui::Entity<MainWindow>) {
    let app = cx.new(|_| AppState::offline());
    app.update(cx, |app, cx| {
        app.receive(
            Feed::Event(WorkspacesEvent::Resubscribed {
                projects: vec![project(1, "ensemblr")],
                workspaces: Vec::new(),
                sessions: Vec::new(),
                harnesses: Vec::new(),
            }),
            cx,
        );
        crate::state::trackers::receive(
            &mut app.trackers.backlog,
            TrackersEvent::Resubscribed {
                issues: vec![
                    issue(312, "Finish the NixOS package and module", 1),
                    issue(327, "Keep the Board responsive with 500 issues", 2),
                    issue(341, "Polish the issue attachment in the first draft", 0),
                ],
                freshness: vec![SourceFreshness {
                    source: TrackerSource::Github {
                        project: project_id(1),
                        repo: Some("ensemblr-hq/ensemblr".to_owned()),
                    },
                    fetched_at: Some(1_793_088_000_000),
                    refreshing: false,
                    failure: failed.then_some(SourceProblem::GhNotAuthenticated),
                    failure_since: failed.then_some(1_793_088_000_000),
                }],
            },
        );
        app.show(View::Board, cx);
    });
    let layout = cx.new(|_| Layout::in_memory());
    let main = cx.new(|cx| MainWindow::new(app.clone(), layout, chrome, window, cx));
    (app, main)
}

pub(super) fn backlog(chrome: Chrome, window_handle: &mut Window, cx: &mut App) -> AnyView {
    window(false, chrome, window_handle, cx).1.into()
}

fn stale(chrome: Chrome, window_handle: &mut Window, cx: &mut App) -> AnyView {
    window(true, chrome, window_handle, cx).1.into()
}

fn picker(chrome: Chrome, window_handle: &mut Window, cx: &mut App) -> AnyView {
    let (app, main) = window(false, chrome, window_handle, cx);
    window_handle.defer(cx, move |window, cx| {
        crate::ui::integrations::trackers::choose(&app, None, window, cx);
    });
    main.into()
}
