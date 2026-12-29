//! Phase 14's Backlog scenes: mixed Tracker issue cards, stale cached
//! GitHub data with its banner, and New Workspace's Issues tab; climb
//! 3's: Linear issues of three teams, so the toolbar offers the team
//! facet, and the Backlog refreshing, Refresh's icon turning; and the
//! repository choice for an issue several repositories take.

use ensemblr_client::WorkspacesEvent;
use ensemblr_client::integrations::{SourceFreshness, SourceProblem, TrackerSource, TrackersEvent};
use ensemblr_core::forge::Forge;
use ensemblr_core::integrations::{
    IssueState, LinearIssueId, LinearOrganizationId, LinearTeamId, Person, TeamRef, TrackerIssue,
    TrackerKey,
};
use ensemblr_ui::title_bar::Chrome;
use gpui::{AnyView, App, AppContext as _, Window};

use super::fixtures::pickup;
use super::{Scene, scene};
use crate::model::View;
use crate::model::workspaces::testing::{project, project_id, workspace};
use crate::state::app::{AppState, Feed};
use crate::state::layout::Layout;
use crate::ui::create_from::testing::github_issue;
use crate::ui::main_window::MainWindow;

/// Returns the tracker integration scenes.
pub(super) fn scenes() -> Vec<Scene> {
    vec![
        scene("backlog-issues", backlog),
        scene("board-kaneo", |c, w, x| kaneo(false, c, w, x)),
        scene("create-from-kaneo", |c, w, x| kaneo(true, c, w, x)),
        scene("backlog-stale", stale),
        scene("backlog-issue-selected", issue_selected),
        scene("new-workspace-issues", picker),
        scene("new-workspace-issues-empty", picker_empty),
        scene("backlog-teams", teams),
        scene("backlog-refreshing", refreshing),
        scene("backlog-choose-repository", choose_repository),
        scene("board-gitlab-backlog", |chrome, window, cx| {
            gitlab(None, chrome, window, cx)
        }),
        scene("board-gitlab-banner-missing", |chrome, window, cx| {
            gitlab(Some(SourceProblem::GlabMissing), chrome, window, cx)
        }),
        scene("board-gitlab-banner-signed-out", |chrome, window, cx| {
            gitlab(
                Some(SourceProblem::GlabNotAuthenticated {
                    host: "gitlab.com".to_owned(),
                }),
                chrome,
                window,
                cx,
            )
        }),
        scene("board-gitlab-banner-rate-limited", |chrome, window, cx| {
            gitlab(Some(SourceProblem::GlabRateLimited), chrome, window, cx)
        }),
        scene("board-gitlab-banner-failed", |chrome, window, cx| {
            gitlab(Some(SourceProblem::GlabFailed), chrome, window, cx)
        }),
        scene("board-issue-held", issue_held),
        scene("board-gitlab-issues-off", |chrome, window, cx| {
            gitlab_issues_off(chrome, window, cx)
        }),
    ]
}

/// Returns the scene's GitHub issue `number` called `title`, which Project 1
/// takes. Like every one the daemon lists, it has no priority and no assignee.
fn issue(number: u64, title: &str) -> TrackerIssue {
    TrackerIssue {
        key: TrackerKey::Github {
            repo: "ensemblr-hq/ensemblr".to_owned(),
            number,
        },
        title: title.to_owned(),
        url: format!("https://github.com/ensemblr-hq/ensemblr/issues/{number}"),
        updated_at: format!("2026-10-{:02}T09:30:00Z", 20 + number.min(7)),
        ..github_issue(number, project_id(1))
    }
}

/// Returns Linear issue `<key>-<n>` of team `key`, called `title` at
/// `priority` and taken by Project 1; Sam has the even ones.
fn linear(n: u32, key: &str, title: &str, priority: u8) -> TrackerIssue {
    TrackerIssue {
        key: TrackerKey::Linear {
            organization: LinearOrganizationId::new("org-acme"),
            issue: LinearIssueId::new(format!("issue-{n}")),
        },
        identifier: format!("{key}-{n}"),
        title: title.to_owned(),
        url: format!("https://linear.app/acme/issue/{key}-{n}"),
        container: Some(
            TeamRef {
                id: LinearTeamId::new(format!("team-{}", key.to_ascii_lowercase())),
                key: key.to_owned(),
            }
            .into(),
        ),
        project_name: Some("Ensemblr Next".to_owned()),
        priority,
        state: IssueState::Unstarted,
        state_name: String::new(),
        assignee: n.is_multiple_of(2).then(|| Person {
            id: "sam".to_owned(),
            name: "Sam Rivera".to_owned(),
        }),
        viewer: None,
        owner: Some("Acme".to_owned().into()),
        account: None,
        takers: vec![project_id(1)],
        updated_at: format!("2026-10-{:02}T11:00:00Z", 10 + n % 15),
    }
}

/// What the Backlog holds in a scene.
struct Held {
    issues: Vec<TrackerIssue>,
    failed: bool,
    refreshing: bool,
    /// The Projects, by name, numbered from 1.
    projects: &'static [&'static str],
    /// The forge the first Project's source is on.
    forge: Forge,
    /// Why that source fails, when `failed`.
    problem: SourceProblem,
}

/// Returns GitLab issue `iid` of `gitlab.com/ensemblr-hq/ensemblr`, called
/// `title` and taken by Project 1; its identifier reads `#iid`.
fn gitlab_issue(iid: u64, title: &str) -> TrackerIssue {
    TrackerIssue {
        key: TrackerKey::Gitlab {
            repo: "gitlab.com/ensemblr-hq/ensemblr".to_owned(),
            iid,
        },
        url: format!("https://gitlab.com/ensemblr-hq/ensemblr/-/issues/{iid}"),
        ..issue(iid, title)
    }
}

/// The three GitLab issues the GitLab Backlog scenes hold.
fn gitlab_issues() -> Vec<TrackerIssue> {
    vec![
        gitlab_issue(12, "Package the AppImage for aarch64"),
        gitlab_issue(27, "Keep the Board responsive with 500 issues"),
        gitlab_issue(41, "Show the pipeline of a merge request"),
    ]
}

/// The Backlog of a GitLab Project: its issues, and the banner `problem`
/// says when the source failed.
fn gitlab(
    problem: Option<SourceProblem>,
    chrome: Chrome,
    window_handle: &mut Window,
    cx: &mut App,
) -> AnyView {
    let held = Held {
        issues: gitlab_issues(),
        failed: problem.is_some(),
        refreshing: false,
        projects: &["ensemblr"],
        forge: Forge::Gitlab,
        problem: problem.unwrap_or(SourceProblem::GlabFailed),
    };
    window_holding(held, chrome, window_handle, cx).1.into()
}

/// A GitLab Project whose issues are off: the source answered with no
/// issues, which is no failure, so no banner shows.
fn gitlab_issues_off(chrome: Chrome, window_handle: &mut Window, cx: &mut App) -> AnyView {
    let held = Held {
        issues: Vec::new(),
        failed: false,
        refreshing: false,
        projects: &["ensemblr"],
        forge: Forge::Gitlab,
        problem: SourceProblem::GlabFailed,
    };
    window_holding(held, chrome, window_handle, cx).1.into()
}

/// The three GitHub issues every Backlog scene starts from.
fn github_issues() -> Vec<TrackerIssue> {
    vec![
        issue(312, "Finish the NixOS package and module"),
        issue(327, "Keep the Board responsive with 500 issues"),
        issue(341, "Polish the issue attachment in the first draft"),
    ]
}

/// The GitHub issues, and Linear's of three teams.
fn team_issues() -> Vec<TrackerIssue> {
    let mut issues = github_issues();
    issues.extend([
        linear(41, "ENG", "Stream the Board's issues in pages", 2),
        linear(42, "ENG", "Cache team keys per organization", 3),
        linear(7, "OPS", "Rotate the release signing key", 1),
        linear(15, "DES", "Draw the empty Backlog state", 4),
    ]);
    issues
}

fn window(
    failed: bool,
    chrome: Chrome,
    window: &mut Window,
    cx: &mut App,
) -> (gpui::Entity<AppState>, gpui::Entity<MainWindow>) {
    let held = Held {
        issues: github_issues(),
        failed,
        refreshing: false,
        projects: &["ensemblr"],
        forge: Forge::Github,
        problem: SourceProblem::GhNotAuthenticated,
    };
    window_holding(held, chrome, window, cx)
}

fn window_holding(
    held: Held,
    chrome: Chrome,
    window: &mut Window,
    cx: &mut App,
) -> (gpui::Entity<AppState>, gpui::Entity<MainWindow>) {
    let Held {
        issues,
        failed,
        refreshing,
        projects,
        forge,
        problem,
    } = held;
    let app = cx.new(|_| AppState::offline());
    app.update(cx, |app, cx| {
        app.receive(
            Feed::Event(WorkspacesEvent::Resubscribed {
                projects: (1..)
                    .zip(projects)
                    .map(|(n, name)| project(n, name))
                    .collect(),
                workspaces: Vec::new(),
                sessions: Vec::new(),
                harnesses: Vec::new(),
            }),
            cx,
        );
        crate::state::trackers::receive(
            &mut app.trackers.backlog,
            TrackersEvent::Resubscribed {
                issues,
                freshness: vec![SourceFreshness {
                    source: match forge {
                        Forge::Github => TrackerSource::Github {
                            project: project_id(1),
                            repo: Some("ensemblr-hq/ensemblr".to_owned()),
                        },
                        Forge::Gitlab => TrackerSource::Gitlab {
                            project: project_id(1),
                            repo: Some("gitlab.com/ensemblr-hq/ensemblr".to_owned()),
                        },
                    },
                    // A failing source last answered before it began to
                    // fail; a working one, two minutes before the clock.
                    fetched_at: Some(FROZEN - 60_000 * if failed { 4 } else { 2 }),
                    refreshing: false,
                    failure: failed.then_some(problem),
                    failure_since: failed.then_some(FROZEN),
                }],
            },
        );
        app.trackers.backlog.refreshing = refreshing;
        app.show(View::Board, cx);
    });
    let layout = cx.new(|_| Layout::in_memory());
    let main = cx.new(|cx| MainWindow::new(app.clone(), layout, chrome, window, cx));
    (app, main)
}

pub(super) fn backlog(chrome: Chrome, window_handle: &mut Window, cx: &mut App) -> AnyView {
    window(false, chrome, window_handle, cx).1.into()
}

/// The Board with the first Tracker issue selected: the toolbar's primary
/// button reads Create Workspace from Issue.
fn issue_selected(chrome: Chrome, window_handle: &mut Window, cx: &mut App) -> AnyView {
    let (app, main) = window(false, chrome, window_handle, cx);
    app.update(cx, |app, cx| {
        let first = app
            .trackers
            .backlog
            .issues()
            .first()
            .map(|issue| issue.key.clone());
        app.trackers.backlog.selected = first;
        cx.notify();
    });
    main.into()
}

/// The snapshots' frozen clock, as the trackers' timestamps count it.
#[expect(
    clippy::cast_possible_wrap,
    reason = "a fixed instant in 2026 fits an i64"
)]
const FROZEN: i64 = ensemblr_ui::snapshots::FROZEN_AT as i64;

fn stale(chrome: Chrome, window_handle: &mut Window, cx: &mut App) -> AnyView {
    window(true, chrome, window_handle, cx).1.into()
}

/// Shows the Issues picker with the Board faceted to the second Project.
fn picker(chrome: Chrome, window_handle: &mut Window, cx: &mut App) -> AnyView {
    let issues = team_issues()
        .into_iter()
        .map(|issue| TrackerIssue {
            takers: vec![project_id(2)],
            ..issue
        })
        .collect();
    picker_at(issues, chrome, window_handle, cx)
}

/// Shows the Issues picker for a repository with nothing waiting to start.
fn picker_empty(chrome: Chrome, window_handle: &mut Window, cx: &mut App) -> AnyView {
    picker_at(Vec::new(), chrome, window_handle, cx)
}

/// Renders the Board and opens its Issues picker with `issues` for Website.
fn picker_at(
    issues: Vec<TrackerIssue>,
    chrome: Chrome,
    window_handle: &mut Window,
    cx: &mut App,
) -> AnyView {
    let held = Held {
        issues,
        failed: false,
        refreshing: false,
        projects: &["ensemblr", "website"],
        forge: Forge::Github,
        problem: SourceProblem::GhNotAuthenticated,
    };
    let (app, main) = window_holding(held, chrome, window_handle, cx);
    app.update(cx, |app, cx| {
        app.set_issues_fixture(crate::ui::create_from::testing::two_organizations(), cx);
        app.trackers.backlog.board_project = Some(project_id(2));
        cx.notify();
    });
    window_handle.defer(cx, move |window, cx| {
        crate::ui::integrations::trackers::choose(&app, None, window, cx);
    });
    main.into()
}

/// Asks where to create an issue that three repositories take on an
/// unfiltered Board, with the first taker already selected.
fn choose_repository(chrome: Chrome, window_handle: &mut Window, cx: &mut App) -> AnyView {
    let mut issues = team_issues();
    let key = issues.get_mut(3).map(|issue| {
        issue.takers = vec![project_id(1), project_id(2), project_id(3)];
        issue.key.clone()
    });
    let held = Held {
        issues,
        failed: false,
        refreshing: false,
        projects: &["ensemblr", "concierge", "website"],
        forge: Forge::Github,
        problem: SourceProblem::GhNotAuthenticated,
    };
    let (app, main) = window_holding(held, chrome, window_handle, cx);
    window_handle.defer(cx, move |window, cx| {
        crate::ui::integrations::trackers::choose(&app, key, window, cx);
    });
    main.into()
}

/// Issues of the Backlog that the batches of two pickups' Workspaces hold:
/// those cards name their holder.
fn issue_held(chrome: Chrome, window_handle: &mut Window, cx: &mut App) -> AnyView {
    let issues = team_issues();
    let keys: Vec<TrackerKey> = issues.iter().map(|issue| issue.key.clone()).collect();
    let held = Held {
        issues,
        failed: false,
        refreshing: false,
        projects: &["website"],
        forge: Forge::Github,
        problem: SourceProblem::GhNotAuthenticated,
    };
    let (app, main) = window_holding(held, chrome, window_handle, cx);
    app.update(cx, |app, cx| {
        for (n, name, at) in [(1, "warm-otter", [0, 3]), (2, "quiet-heron", [5, 1])] {
            let mut summary = workspace(n, 1, name);
            summary.pickup = Some(pickup(
                "implement",
                at.iter().filter_map(|at| keys.get(*at).cloned()).collect(),
            ));
            app.receive(Feed::Event(WorkspacesEvent::WorkspaceChanged(summary)), cx);
        }
        app.show(View::Board, cx);
    });
    main.into()
}

/// Linear issues of three teams: the toolbar offers the team facet.
pub(super) fn teams(chrome: Chrome, window_handle: &mut Window, cx: &mut App) -> AnyView {
    let held = Held {
        issues: team_issues(),
        failed: false,
        refreshing: false,
        projects: &["ensemblr"],
        forge: Forge::Github,
        problem: SourceProblem::GhNotAuthenticated,
    };
    window_holding(held, chrome, window_handle, cx).1.into()
}

/// The Backlog refreshing: Refresh's own icon turns, held still here as
/// reduced motion holds it.
fn refreshing(chrome: Chrome, window_handle: &mut Window, cx: &mut App) -> AnyView {
    let held = Held {
        issues: team_issues(),
        failed: false,
        refreshing: true,
        projects: &["ensemblr"],
        forge: Forge::Github,
        problem: SourceProblem::GhNotAuthenticated,
    };
    window_holding(held, chrome, window_handle, cx).1.into()
}

/// Shows a Kaneo card, or its Create from picker when `picker` is true.
fn kaneo(picker: bool, chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let model = super::issues_view::kaneo_fixture(false);
    let app = cx.new(|_| super::fixtures::empty());
    app.update(cx, |app, cx| {
        app.receive(
            Feed::Event(WorkspacesEvent::Resubscribed {
                projects: vec![project(1, "ensemblr")],
                workspaces: vec![],
                sessions: vec![],
                harnesses: vec![],
            }),
            cx,
        );
        app.set_issues_fixture(model.clone(), cx);
        crate::state::trackers::receive(
            &mut app.trackers.backlog,
            TrackersEvent::Resubscribed {
                issues: model
                    .issues
                    .into_iter()
                    .filter(|row| {
                        row.key.source() == ensemblr_core::integrations::IssueSource::Kaneo
                    })
                    .map(|row| TrackerIssue {
                        takers: vec![project_id(1)],
                        ..row
                    })
                    .collect(),
                freshness: vec![SourceFreshness {
                    source: TrackerSource::Kaneo {
                        account: ensemblr_core::integrations::KaneoAccountId::from_uuid(
                            uuid::Uuid::from_u128(30),
                        ),
                    },
                    fetched_at: None,
                    refreshing: false,
                    failure: None,
                    failure_since: None,
                }],
            },
        );
        app.show(View::Board, cx);
    });
    let layout = cx.new(|_| Layout::in_memory());
    let main = cx.new(|cx| MainWindow::new(app.clone(), layout, chrome, window, cx));
    if picker {
        window.defer(cx, move |window, cx| {
            let dialog = crate::ui::create_from::open(&app, project_id(1), window, cx);
            dialog.update(cx, |dialog, cx| {
                dialog.receive(
                    crate::model::create_from::Tab::Issues,
                    (vec![], vec![]),
                    0,
                    window,
                    cx,
                );
            });
        });
    }
    main.into()
}
