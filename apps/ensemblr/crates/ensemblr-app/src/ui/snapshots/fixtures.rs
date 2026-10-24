//! The data scenes draw, fed through `AppState::offline` the way the
//! daemon's answers are (phase 7, Builder B): fixed ids, literal paths, no
//! emoji or CJK (phase 7 §4.2 rule 4).

use std::path::PathBuf;

use ensemblr_client::{ChangeTotals, ClientError, HarnessInfo, Readiness, WorkspacesEvent};
use ensemblr_core::activity::{Activity, Mark, NeedsYou};
use ensemblr_core::timeline::TurnFailure;
use ensemblr_core::{BoardColumn, HarnessId, WorkspaceId};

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

/// What fifty agents might have said last.
const LAST_LINES: [&str; 10] = [
    "Reading crates/ensemblr-app/src/model/sidebar.rs",
    "Running cargo nextest -p ensemblr-daemon",
    "Wants to write Cargo.toml",
    "Which of the two layouts should the Board keep?",
    "Rate limited until 14:05",
    "Done: 4 files changed, tests pass",
    "Editing ui/board/card.rs",
    "The build failed: a lifetime in state/app.rs",
    "Searching the docs for uniform_list",
    "Summarized the diff for review",
];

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
        _ if n % 4 == 1 => Mark::Working,
        _ if n % 7 == 2 => Mark::Finished,
        _ => Mark::Idle,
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

/// The fifty Workspaces, five a Project.
fn workspaces() -> Vec<ensemblr_client::WorkspaceSummary> {
    (1..=50u128)
        .map(|n| {
            let at = usize::try_from(n - 1).unwrap();
            let mut summary = workspace(n, (n - 1) / 5 + 1, NAMES[at]);
            let mark = mark(n);
            summary.activity = Activity {
                mark,
                last_line: (mark != Mark::Idle || n % 3 == 0)
                    .then(|| LAST_LINES[at % LAST_LINES.len()].to_owned()),
                unread: matches!(mark, Mark::Finished | Mark::NeedsYou { .. }) || n % 11 == 0,
                running: u32::from(mark == Mark::Working),
                waiting: u32::from(matches!(mark, Mark::NeedsYou { .. })),
            };
            summary.column = column(n);
            summary.pinned = matches!(n, 2 | 12);
            summary.changes = (n % 6 != 0).then(|| ChangeTotals {
                files: u32::try_from(n % 9 + 1).unwrap(),
                added: u64::try_from(n * 37 % 500).unwrap(),
                removed: u64::try_from(n * 13 % 90).unwrap(),
                ahead: 1,
                behind: 0,
            });
            summary
        })
        .collect()
}

/// Claude Code ready, Codex not signed in, Pi not installed.
fn harnesses() -> Vec<HarnessInfo> {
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
                untested: false,
            },
        ),
        info(HarnessId::Codex, Readiness::NotSignedIn),
        info(HarnessId::Pi, Readiness::NotInstalled),
    ]
}

/// The selected Workspace in [`crowded`].
pub(super) const SELECTED: u128 = 1;

/// 10 Projects and 50 Workspaces, one selected, every mark, two that need
/// the user, unread rows, long names.
pub(super) fn crowded() -> AppState {
    let mut app = AppState::offline();
    app.fold(Feed::Event(WorkspacesEvent::Resubscribed {
        projects: PROJECTS
            .iter()
            .zip(1u128..)
            .map(|(name, n)| project(n, name))
            .collect(),
        workspaces: workspaces(),
        sessions: Vec::new(),
        harnesses: harnesses(),
    }));
    app.selecting(workspace_id(SELECTED))
}

/// Connected, no Projects.
pub(super) fn empty() -> AppState {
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
pub(super) fn connecting() -> AppState {
    AppState::offline()
}

/// The daemon can't be reached.
pub(super) fn unreachable() -> AppState {
    let mut app = AppState::offline();
    app.fold(Feed::Failed(ClientError::Unreachable {
        socket: PathBuf::from("/run/user/1000/ensemblr-next/daemon.sock"),
        source: std::io::Error::from(std::io::ErrorKind::ConnectionRefused),
    }));
    app
}

/// A Workspace of [`crowded`] that sits In progress, for the drag and menu
/// scenes.
pub(super) fn in_progress() -> WorkspaceId {
    workspace_id(5)
}
