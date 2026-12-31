//! The data scenes draw, fed through `AppState::offline` the way the
//! daemon's answers are (phase 7, Builder B): fixed ids, literal paths, no
//! emoji or CJK (phase 7 §4.2 rule 4).

#![cfg_attr(
    any(test, feature = "ui-snapshots"),
    expect(clippy::unwrap_used, reason = "literal snapshot fixtures are valid")
)]

use std::path::PathBuf;

use ensemblr_client::{
    ChangeTotals, ClientError, ForgeInfo, HarnessInfo, ProjectInfo, Readiness, Running,
    SessionState, SessionSummary, WorkspacePickup, WorkspaceSummary, WorkspacesEvent,
};
use ensemblr_core::activity::{Activity, Mark, NeedsYou};
use ensemblr_core::forge::{Forge, ForgeCapabilities};
use ensemblr_core::integrations::TrackerKey;
use ensemblr_core::review::pr::PrPill;
use ensemblr_core::timeline::TurnFailure;
use ensemblr_core::{AutomationName, BoardColumn, HarnessId, Lifecycle, SessionId, WorkspaceId};

use crate::model::workspaces::testing::{project, workspace, workspace_id};
use crate::state::app::{AppState, Feed};

/// The ten Projects.
const PROJECTS: [&str; 10] = [
    "ensemblr",
    "concierge",
    "website",
    "infra",
    "mobile-app",
    "design-system",
    "docs",
    "billing-service",
    "data-pipeline",
    "playground",
];

/// Fifty Workspace names, some long enough to be cut short.
const NAMES: [&str; 50] = [
    "Virtualize the sidebar and splice one row per change",
    "Board drag and drop",
    "Status marks",
    "Footer health popover",
    "Command table",
    "Rename the tray item",
    "Single instance socket",
    "Fix the dock height at the minimum window",
    "Landing card",
    "History list",
    "Pricing page copy",
    "Hero image",
    "Blog index pagination",
    "Terraform state lock",
    "Rotate the deploy keys",
    "Cut node pool costs",
    "Push notifications",
    "Offline sync for the inbox",
    "Login with passkeys",
    "Tokens for the dark theme",
    "Button sizes",
    "Icon audit",
    "Getting started guide",
    "API reference for the client",
    "Invoices in EUR and CHF",
    "Dunning emails",
    "Proration on plan changes",
    "Backfill the events table",
    "Nightly export to the warehouse",
    "Schema drift alerts",
    "Try the new GPUI list",
    "Spike on WebGPU",
    "Keyboard map",
    "Release notes",
    "Crash on resume",
    "Retry the flaky test",
    "Bump the toolchain",
    "Archive old workspaces",
    "Clean up the logs",
    "Audit the env variables",
    "Rate limit handling",
    "Answer the question card",
    "Settings search",
    "Window frame on GNOME",
    "Tray icon on macOS",
    "Open at login",
    "Quit dialog",
    "Notification actions",
    "Bench the switch time",
    "Snapshot harness",
];

/// Six archived Workspaces, for History.
const ARCHIVED: [&str; 6] = [
    "Migrate the settings file",
    "Old onboarding flow",
    "Spike on a canvas renderer for the Board that never shipped",
    "Fix the flaky login test",
    "Draft pricing tiers",
    "Remove the legacy exporter",
];

/// What a working agent might be doing now.
const WORKING_LINES: [&str; 4] = [
    "Reading crates/ensemblr-app/src/model/sidebar.rs",
    "Running cargo nextest -p ensemblr-daemon",
    "Editing ui/board/card.rs",
    "Searching the docs for uniform_list",
];

/// What an agent whose turn ended said last.
const ENDED_LINES: [&str; 3] = [
    "Done: 4 files changed, tests pass",
    "Summarized the diff for review",
    "Opened a pull request against main",
];

/// What Workspace `n`'s agent said last, as its mark makes believable: a
/// question for a question, the failure for a failure.
fn last_line(n: u128, mark: Mark) -> &'static str {
    let at = usize::try_from(n).unwrap();
    match mark {
        Mark::Working => WORKING_LINES[at % WORKING_LINES.len()],
        Mark::NeedsYou {
            why: NeedsYou::Approval,
        } => "Wants to write Cargo.toml",
        Mark::NeedsYou {
            why: NeedsYou::Question,
        } => "Which of the two layouts should the Board keep?",
        Mark::NeedsYou {
            why: NeedsYou::Password,
        } => "[sudo] password for you:",
        Mark::NeedsYou {
            why: NeedsYou::Plan,
        } => "Plan ready: move the queue into the daemon",
        Mark::NeedsYou {
            why: NeedsYou::Notification,
        } => "Left you a message: the release needs your call",
        Mark::Failed {
            failure: TurnFailure::RateLimit { .. },
        } => "Rate limited until 14:05",
        Mark::Failed { .. } => "The build failed: a lifetime in state/app.rs",
        Mark::Finished | Mark::Idle => ENDED_LINES[at % ENDED_LINES.len()],
    }
}

/// Workspace `n`'s mark: every kind, two that need the user.
fn mark(n: u128) -> Mark {
    match n {
        3 => Mark::NeedsYou {
            why: NeedsYou::Approval,
        },
        17 => Mark::NeedsYou {
            why: NeedsYou::Question,
        },
        8 | 35 => Mark::Failed {
            failure: TurnFailure::Crash { exit: Some(101) },
        },
        41 => Mark::Failed {
            failure: TurnFailure::RateLimit { resets_at: None },
        },
        14 => Mark::Failed {
            failure: TurnFailure::Interrupted,
        },
        _ if n % 4 == 1 => Mark::Working,
        _ if n % 7 == 2 => Mark::Finished,
        _ => Mark::Idle,
    }
}

/// Workspace `n`'s pull request: every state on the first Projects'
/// rows at rest, so the sidebar shows each git mark (ADR 0138).
const fn pr(n: u128) -> Option<PrPill> {
    match n {
        2 | 18 => Some(PrPill::Ready),
        6 | 22 => Some(PrPill::Draft),
        7 | 23 => Some(PrPill::Open),
        10 | 26 => Some(PrPill::Failing),
        11 | 27 | 53 => Some(PrPill::Merged),
        12 | 28 => Some(PrPill::Closed),
        15 | 30 => Some(PrPill::Checking),
        _ => None,
    }
}

/// Workspace `n`'s column.
const fn column(n: u128) -> BoardColumn {
    match n % 10 {
        0 | 7 => BoardColumn::InReview,
        4 => BoardColumn::Done,
        9 if n > 30 => BoardColumn::Canceled,
        6 => BoardColumn::Backlog,
        _ => BoardColumn::InProgress,
    }
}

/// What runs in Workspace `n`'s dock: a dev server on the first pinned one
/// and in the first Project, a Shell's program beside another.
fn running(n: u128) -> Vec<Running> {
    let dev = || Running::RunScript {
        script: "dev".to_owned(),
        port: Some(3000),
    };
    let bun = || Running::Shell {
        ordinal: 1,
        command: "bun".to_owned(),
    };
    match n {
        2 => vec![dev()],
        4 => vec![bun()],
        12 => vec![dev(), bun()],
        _ => Vec::new(),
    }
}

/// The fifty live Workspaces, five a Project, then the six archived ones.
fn workspaces() -> Vec<WorkspaceSummary> {
    (1..=50u128)
        .map(|n| {
            let at = usize::try_from(n - 1).unwrap();
            let mut summary = workspace(n, (n - 1) / 5 + 1, NAMES[at]);
            let mark = mark(n);
            summary.activity = Activity {
                mark,
                last_line: (mark != Mark::Idle || n % 3 == 0)
                    .then(|| last_line(n, mark).to_owned()),
                unread: matches!(mark, Mark::Finished | Mark::NeedsYou { .. }) || n % 11 == 0,
                running: u32::from(mark == Mark::Working),
                waiting: u32::from(matches!(mark, Mark::NeedsYou { .. })),
            };
            summary.column = column(n);
            summary.pinned = matches!(n, 2 | 12);
            summary.pr = pr(n);
            summary.pr_number = pr(n).map(|_| 60 + u64::try_from(n).unwrap_or(0));
            summary.running = running(n);
            summary.changes = (n % 6 != 0).then(|| ChangeTotals {
                files: u32::try_from(n % 9 + 1).unwrap(),
                added: u64::try_from(n * 37 % 500).unwrap(),
                removed: u64::try_from(n * 13 % 90).unwrap(),
                ahead: 1,
                behind: 0,
            });
            summary
        })
        .chain((51..=56u128).map(|n| {
            let at = usize::try_from(n - 51).unwrap();
            let mut summary = workspace(n, n % 10 + 1, ARCHIVED[at]);
            summary.lifecycle = Lifecycle::Archived;
            summary.pr = pr(n);
            summary.pr_number = pr(n).map(|_| 40 + u64::try_from(n).unwrap_or(0));
            summary.column = BoardColumn::Done;
            summary.changes = (n != 53).then(|| ChangeTotals {
                files: u32::try_from(n % 7 + 1).unwrap(),
                added: u64::try_from(n * 11 % 300).unwrap(),
                removed: u64::try_from(n * 7 % 60).unwrap(),
                ahead: 2,
                behind: 0,
            });
            summary
        }))
        .collect()
}

/// A Session behind each Workspace an agent works or waits in, so the
/// counts the commands and the stop-all question read agree with the marks.
fn sessions(workspaces: &[WorkspaceSummary]) -> Vec<SessionSummary> {
    workspaces
        .iter()
        .filter_map(|workspace| {
            let state = match workspace.activity.mark {
                Mark::Working => SessionState::Running,
                Mark::NeedsYou {
                    why: NeedsYou::Approval,
                } => SessionState::AwaitingApproval,
                Mark::NeedsYou {
                    why: NeedsYou::Question,
                } => SessionState::AwaitingAnswer,
                _ => return None,
            };
            Some(SessionSummary {
                id: SessionId::from_uuid(workspace.id.uuid()),
                workspace: workspace.id,
                harness: HarnessId::ClaudeCode,
                model: None,
                thinking: None,
                name: None,
                rank: String::new(),
                state,
                unread: 0,
                last_line: workspace.activity.last_line.clone().unwrap_or_default(),
                queued: 0,
                context: None,
                modes: ensemblr_core::modes::SessionModes::OFF,
                closed_at: None,
                depth: 0,
                parent: None,
                worktree: None,
                activity: ensemblr_client::ActivityBrief::default(),
                problem: None,
                continue_at: None,
                unresponsive_since: None,
                started_by_automation: None,
            })
        })
        .collect()
}

/// Returns the Harnesses of the fixtures: Claude Code ready, Codex not signed
/// in, Pi and Muse Code not installed.
pub(super) fn harnesses() -> Vec<HarnessInfo> {
    let info = |harness, readiness| HarnessInfo {
        harness,
        readiness,
        program: None,
        can_branch: false,
    };
    vec![
        info(
            HarnessId::ClaudeCode,
            Readiness::Ready {
                version: "2.4.1".to_owned(),
                fit: ensemblr_client::VersionFit::Tested,
            },
        ),
        info(HarnessId::Codex, Readiness::NotSignedIn),
        info(HarnessId::Pi, Readiness::NotInstalled),
        info(HarnessId::Muse, Readiness::NotInstalled),
    ]
}

/// The selected Workspace in [`crowded`].
pub(crate) const SELECTED: u128 = 1;

/// 10 Projects and 50 live Workspaces, one selected, every mark, two that
/// need the user, unread rows, long names; their Sessions; and 6 archived.
pub(crate) fn crowded() -> AppState {
    welcome().selecting(workspace_id(SELECTED))
}

/// The Workspaces of [`crowded`] that pickups started, with the pickup's
/// name.
const PICKED: [(u128, &str); 6] = [
    (1, "implement"),
    (2, "implement"),
    (6, "triage"),
    (10, "implement-website"),
    (12, "triage"),
    (14, "implement"),
];

/// [`crowded`] with some of its Workspaces started by pickups.
pub(crate) fn pickups() -> AppState {
    with_workspaces(
        workspaces()
            .into_iter()
            .map(|mut summary| {
                summary.pickup = PICKED
                    .iter()
                    .find(|(n, _)| workspace_id(*n) == summary.id)
                    .map(|(_, name)| pickup(name, Vec::new()));
                summary
            })
            .collect(),
    )
    .selecting(workspace_id(SELECTED))
}

/// The pickup `name` as a Workspace records it, holding `issues`.
#[expect(clippy::expect_used, reason = "literal snapshot fixtures are valid")]
pub(super) fn pickup(name: &str, issues: Vec<TrackerKey>) -> WorkspacePickup {
    WorkspacePickup {
        automation: AutomationName::new(name).expect("a valid name"),
        issues,
        pages: Vec::new(),
        released: false,
    }
}

/// [`crowded`] with no agent at work in the selected Workspace, so its PR
/// band shows its buttons rather than the agents' spinner.
pub(crate) fn idle_selected() -> AppState {
    selected_as(|_| {})
}

/// [`idle_selected`] with the selected Workspace's worktree gone: its
/// banner over the chat tabs.
pub(crate) fn missing_worktree() -> AppState {
    selected_as(|workspace| workspace.state = ensemblr_client::WorkState::Missing)
}

/// [`crowded`] with the selected Workspace idle, then as `change` makes it.
fn selected_as(change: impl Fn(&mut WorkspaceSummary)) -> AppState {
    let selected = workspace_id(SELECTED);
    with_workspaces(
        workspaces()
            .into_iter()
            .map(|mut workspace| {
                if workspace.id == selected {
                    workspace.activity.mark = Mark::Idle;
                    workspace.activity.running = 0;
                    change(&mut workspace);
                }
                workspace
            })
            .collect(),
    )
    .selecting(selected)
}

/// [`crowded`] with nothing selected: the welcome screen beside the full
/// sidebar.
pub(crate) fn welcome() -> AppState {
    with_workspaces(workspaces())
}

/// [`welcome`] with nothing archived: History's empty state beside a full
/// sidebar.
pub(crate) fn nothing_archived() -> AppState {
    with_workspaces(
        workspaces()
            .into_iter()
            .filter(|workspace| workspace.lifecycle != Lifecycle::Archived)
            .collect(),
    )
}

/// Project `n`, called `name`, with the forge the daemon would decide for
/// it: every third on GitLab, every third on GitHub, the rest on none, so
/// the scenes show each badge and its absence.
fn forged(n: u128, name: &str) -> ProjectInfo {
    let mut project = project(n, name);
    let (forge, host) = match n % 3 {
        0 => (Forge::Gitlab, "gitlab.com"),
        1 => (Forge::Github, "github.com"),
        _ => return project,
    };
    if forge == Forge::Gitlab {
        project.remote = None;
    }
    project.forge = Some(ForgeInfo {
        forge,
        host: host.to_owned(),
        path: format!("you/{name}"),
        web_url: format!("https://{host}/you/{name}"),
        capabilities: ForgeCapabilities::default(),
    });
    project
}

fn with_workspaces(workspaces: Vec<WorkspaceSummary>) -> AppState {
    let mut app = AppState::offline();
    app.fold(Feed::Event(WorkspacesEvent::Resubscribed {
        projects: PROJECTS
            .iter()
            .zip(1u128..)
            .map(|(name, n)| forged(n, name))
            .collect(),
        sessions: sessions(&workspaces),
        workspaces,
        harnesses: harnesses(),
    }));
    app
}

/// Connected, no Projects.
pub(crate) fn empty() -> AppState {
    let mut app = AppState::offline();
    app.fold(Feed::Event(WorkspacesEvent::Resubscribed {
        projects: Vec::new(),
        workspaces: Vec::new(),
        sessions: Vec::new(),
        harnesses: harnesses(),
    }));
    app
}

/// Still connecting.
pub(crate) fn connecting() -> AppState {
    AppState::offline()
}

/// The daemon can't be reached.
pub(crate) fn unreachable() -> AppState {
    let mut app = AppState::offline();
    app.fold(Feed::Failed(ClientError::Unreachable {
        socket: PathBuf::from("/run/user/1000/ensemblr/daemon.sock"),
        source: std::io::Error::from(std::io::ErrorKind::ConnectionRefused),
    }));
    app
}

/// No Project, and the daemon refused to start: its folder is one of
/// Concierge's, as with `ENSEMBLR_DIRS=~/.local/share/concierge`.
pub(crate) fn refused() -> AppState {
    let mut app = AppState::offline();
    app.fold(Feed::Failed(ClientError::DaemonRefused {
        refusal: ensemblr_client::StartRefusal::ForbiddenPlace,
        place: Some(PathBuf::from("/home/me/.local/share/concierge/root")),
        log: PathBuf::from("/home/me/.local/share/concierge/data/daemon.log"),
    }));
    app
}

/// No Project, and the daemon stopped as it started for a reason the app
/// doesn't know.
pub(crate) fn stopped() -> AppState {
    let mut app = AppState::offline();
    app.fold(Feed::Failed(ClientError::DaemonFailed {
        status: Some(1),
        log: PathBuf::from("/home/me/.local/share/dev.ensemblr.app/daemon.log"),
    }));
    app.set_daemon_log_tail(vec![
        "2026-11-07T09:14:02.118Z  INFO ensemblr_daemon: starting version=0.9.5".to_owned(),
        "2026-11-07T09:14:02.140Z ERROR ensemblr_daemon: the daemon stopped error=couldn't \
         open the store at /home/me/.local/share/dev.ensemblr.app/store.sqlite3: database disk \
         image is malformed"
            .to_owned(),
    ]);
    app
}

/// No Project, and the daemon on the socket speaks another protocol.
pub(crate) fn incompatible() -> AppState {
    let mut app = AppState::offline();
    app.fold(Feed::Failed(ClientError::Incompatible {
        daemon: 99,
        reason: "protocol_mismatch".to_owned(),
    }));
    app
}

/// A Workspace of [`crowded`] that sits In progress, for the drag and menu
/// scenes.
pub(super) fn in_progress() -> WorkspaceId {
    workspace_id(5)
}

/// A file a scene loads, `name` under `target/ui-snapshots/fixtures/`, with
/// `bytes` in it: written only when they differ, to a file of this
/// process's own first and renamed over it, so another shard's window
/// never reads half a file. Panics, failing the shot, when it can't.
pub(super) fn fixture_file(name: &str, bytes: &[u8]) -> PathBuf {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../../target/ui-snapshots/fixtures")
        .join(name);
    if std::fs::read(&path).ok().as_deref() == Some(bytes) {
        return path;
    }
    let part = path.with_extension(format!("{}.part", std::process::id()));
    let written = path
        .parent()
        .map_or(Ok(()), std::fs::create_dir_all)
        .and_then(|()| std::fs::write(&part, bytes))
        .and_then(|()| std::fs::rename(&part, &path));
    if let Err(error) = written {
        panic!("couldn't write the fixture {}: {error}", path.display());
    }
    path
}

/// [`fixture_file`] for a picture, as a PNG.
pub(super) fn picture_file(name: &str, picture: &image::RgbaImage) -> PathBuf {
    let mut png = Vec::new();
    if let Err(error) =
        picture.write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
    {
        panic!("couldn't encode the fixture {name}: {error}");
    }
    fixture_file(name, &png)
}
