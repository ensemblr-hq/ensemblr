//! Builder A's scenes (phase 11): at every size, light and dark, both
//! chromes, from fixtures alone: the composer with Plan on; with AFK on
//! and the tab strip tinted; the plan's review pending, with its card in
//! the timeline; the card opened with the decision's line under it;
//! refining; the compute queue's panel, queued and running.

use std::sync::Arc;

use ensemblr_client::{
    JobState, JobView, SessionDetail, SessionState, SessionSummary, WorkspacesEvent,
};
use ensemblr_core::catalogue::{Catalogue, ModelEntry};
use ensemblr_core::modes::SessionModes;
use ensemblr_core::plan::{PlanDecision, PlanRecord, PlanState};
use ensemblr_core::queue::JobId;
use ensemblr_core::timeline::{EntryKind, TimelineSeq};
use ensemblr_core::{HarnessId, ThinkingLevel};
use ensemblr_ui::snapshots::SIZES;
use ensemblr_ui::title_bar::Chrome;
use gpui::{AnyView, App, AppContext as _, Window};

use super::super::chat::{fixtures, timeline};
use super::super::fixtures::SELECTED;
use super::super::surface::{Driver, Surface};
use super::super::{Chromes, Scene};
use crate::model::chat::timeline::Row;
use crate::model::chat::timeline::rows::EntryRow;
use crate::model::workspaces::testing::workspace_id;
use crate::state::agent::modes::Queue;
use crate::state::app::{AppState, Feed};
use crate::state::chat::timeline::SessionTimeline;
use crate::state::layout::Layout;
use crate::ui::main_window::MainWindow;

/// Plan Mode on.
const PLAN: SessionModes = SessionModes {
    plan: true,
    afk: false,
};

/// AFK on.
const AFK: SessionModes = SessionModes {
    plan: false,
    afk: true,
};

/// The plan the scenes review: a real one's length, cut at its twelfth line.
const MARKDOWN: &str = "# Fix the login redirect

The OAuth callback drops `next` when the session cookie is refreshed, so a
user who signs in from a deep link lands on the dashboard instead.

## Steps

1. Keep `next` in the signed state cookie, not the query string.
2. Validate it against the allow-list in `auth/redirect.rs` before use.
3. Read it back in `callback()` after the token exchange.
4. Add a test for a deep link that survives a cookie refresh.

## Risks

- Old cookies carry no `next`: fall back to the dashboard, as now.
- The allow-list must reject `//evil.example` and `javascript:` targets.

## Checks

- `cargo test -p auth` and the end-to-end login suite.
";

/// Every scene of the modes, the plan's review and the queue.
pub(super) fn scenes() -> Vec<Scene> {
    let scene = |name, build| Scene {
        name,
        sizes: &SIZES,
        chromes: Chromes::Both,
        build,
    };
    vec![
        scene("modes-plan-on", plan_on),
        scene("modes-afk-tabs", afk_tabs),
        scene("plan-review-pending", review_pending),
        scene("plan-card-decided", card_decided),
        scene("plan-refining", refining),
        scene("queue-panel", queue_panel),
    ]
}

/// The plan's record in `state`.
fn record(state: PlanState) -> PlanRecord {
    PlanRecord {
        path: ".context/plans/20261025-1412-fix-the-login-redirect.md".to_owned(),
        title: "Fix the login redirect".to_owned(),
        revision: 2,
        state,
    }
}

/// `kind` as row `seq` of turn `turn`, standing on its own.
fn row(seq: u64, turn: u32, kind: EntryKind) -> Row {
    Row::Entry(Arc::new(EntryRow {
        entry: fixtures::entry(seq, turn, kind),
        followers: Vec::new(),
        steps: Vec::new(),
    }))
}

/// A planning turn: the prompt, what the agent read, the plan's card.
pub(super) fn planning() -> Vec<Row> {
    vec![
        fixtures::prompt(
            1,
            1,
            "Users who sign in from a deep link land on the dashboard. Plan a fix before touching anything.",
        ),
        fixtures::text(
            2,
            1,
            "I read `auth/callback.rs` and `auth/redirect.rs`. The `next` parameter is lost when the \
             cookie refreshes; here is a plan.",
        ),
        row(
            3,
            1,
            EntryKind::Plan {
                title: "Fix the login redirect".to_owned(),
                path: ".context/plans/20261025-1412-fix-the-login-redirect.md".to_owned(),
                revision: 2,
                markdown: MARKDOWN.to_owned(),
            },
        ),
    ]
}

/// The models the daemon would have answered with.
pub(super) fn catalogue() -> Catalogue {
    let model = |id: &str, harness, provider: &str, name: &str, default| ModelEntry {
        id: id.to_owned(),
        harness,
        provider: provider.to_owned(),
        display_name: name.to_owned(),
        levels: vec![
            ThinkingLevel::Low,
            ThinkingLevel::Medium,
            ThinkingLevel::High,
        ],
        default_level: Some(ThinkingLevel::High),
        is_default: default,
        context_window: Some(200_000),
    };
    Catalogue::of([
        model(
            "claude-opus-4-1",
            HarnessId::ClaudeCode,
            "Anthropic",
            "Opus 4.1",
            true,
        ),
        model(
            "claude-sonnet-4-5",
            HarnessId::ClaudeCode,
            "Anthropic",
            "Sonnet 4.5",
            false,
        ),
        model(
            "gpt-5-codex",
            HarnessId::Codex,
            "OpenAI",
            "GPT-5 Codex",
            false,
        ),
    ])
}

/// The timeline scenes' app with its open Session in `state` with
/// `modes`; `more` changes the other two tabs.
pub(super) fn app(
    state: SessionState,
    modes: SessionModes,
    more: &[(usize, SessionState, SessionModes)],
) -> AppState {
    let mut app = timeline::app(state);
    let mut changed: Vec<SessionSummary> = app
        .store()
        .sessions
        .values()
        .filter(|summary| {
            summary.workspace == workspace_id(SELECTED) && summary.state != SessionState::Closed
        })
        .cloned()
        .collect();
    changed.sort_by(|a, b| a.rank.cmp(&b.rank));
    for (at, summary) in changed.iter_mut().enumerate() {
        if summary.id == fixtures::session() {
            summary.modes = modes;
        } else if let Some((_, state, modes)) = more.iter().find(|(n, ..)| *n == at) {
            summary.state = *state;
            summary.modes = *modes;
        }
    }
    app.fold(Feed::Event(WorkspacesEvent::SessionsChanged(changed)));
    app
}

/// The Main window on `app` in `chrome`, its open tab showing `rows` with
/// `detail`, the rows in `open` toggled open.
pub(super) fn shown(
    app: AppState,
    rows: Vec<Row>,
    detail: SessionDetail,
    open: &[TimelineSeq],
    chrome: Chrome,
    window: &mut Window,
    cx: &mut App,
) -> AnyView {
    shown_then(app, rows, detail, open, chrome, window, cx, |_, _| {})
}

/// [`shown`], then `then` on its composer.
#[expect(
    clippy::too_many_arguments,
    reason = "shown's arguments and the step after"
)]
pub(super) fn shown_then(
    app: AppState,
    rows: Vec<Row>,
    detail: SessionDetail,
    open: &[TimelineSeq],
    chrome: Chrome,
    window: &mut Window,
    cx: &mut App,
    then: impl FnOnce(&gpui::Entity<crate::ui::chat::composer::ComposerView>, &mut App),
) -> AnyView {
    let app = cx.new(|_| app);
    let layout = cx.new(|_| Layout::in_memory());
    let main = cx.new(|cx| MainWindow::new(app, layout, chrome, window, cx));
    let chat = main.read(cx).chat().clone();
    if let Some(tabs) = chat.read(cx).current().cloned() {
        let timeline = cx.new(|_| {
            SessionTimeline::with_rows(fixtures::session(), rows, Vec::new(), Some(detail))
        });
        for seq in open {
            timeline.update(cx, |timeline, cx| timeline.toggle(*seq, cx));
        }
        tabs.update(cx, |tabs, cx| tabs.show_timeline(timeline, cx));
    }
    chat.update(cx, |chat, cx| chat.build_views(window, cx));
    if let Some(composer) = chat.read(cx).composer().cloned() {
        let state = composer.read(cx).state().clone();
        state.update(cx, |state, _| state.set_catalogue(catalogue()));
        then(&composer, cx);
    }
    main.into()
}

/// The composer with Plan Mode on, the agent reading.
fn plan_on(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let rows = planning().into_iter().take(2).collect();
    let app = app(SessionState::Idle, PLAN, &[]);
    shown(app, rows, fixtures::idle_detail(), &[], chrome, window, cx)
}

/// AFK on in the open tab, settled (the keyboard-off mark), and in a
/// working one beside it; the third tab plain.
fn afk_tabs(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let app = app(SessionState::Idle, AFK, &[(1, SessionState::Running, AFK)]);
    shown(
        app,
        fixtures::kinds(),
        fixtures::idle_detail(),
        &fixtures::KINDS_OPEN,
        chrome,
        window,
        cx,
    )
}

/// A plan waits: the review bar over the locked draft, the card above.
fn review_pending(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let app = app(SessionState::AwaitingPlanReview, PLAN, &[]);
    let detail = SessionDetail {
        plan: Some(record(PlanState::Pending)),
        ..fixtures::idle_detail()
    };
    shown(app, planning(), detail, &[], chrome, window, cx)
}

/// The card opened whole, then the decision's line and the turn Approve
/// started.
fn card_decided(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let mut rows = planning();
    rows.push(row(
        4,
        2,
        EntryKind::PlanDecided {
            decision: PlanDecision::Approved,
        },
    ));
    rows.push(fixtures::text(
        5,
        2,
        "Implementing the approved plan: `next` now rides in the signed state cookie.",
    ));
    let app = app(SessionState::Running, SessionModes::OFF, &[]);
    let detail = SessionDetail {
        plan: Some(record(PlanState::Approved)),
        ..fixtures::idle_detail()
    };
    shown(app, rows, detail, &[TimelineSeq(3)], chrome, window, cx)
}

/// The user asked for changes: the slim line over the open composer.
fn refining(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let mut rows = planning();
    rows.push(row(
        4,
        2,
        EntryKind::PlanDecided {
            decision: PlanDecision::Refining,
        },
    ));
    let app = app(SessionState::Idle, PLAN, &[]);
    let detail = SessionDetail {
        plan: Some(record(PlanState::Refining)),
        ..fixtures::idle_detail()
    };
    shown(app, rows, detail, &[], chrome, window, cx)
}

/// How long the pointer rests: GPUI shows a tooltip half a second after it
/// stops.
const REST: u64 = 600;

/// A job of the queue: job `n`, of Workspace `workspace`, called `label`
/// and running `command`, in `state`.
fn queue_job(n: u128, workspace: u128, label: &str, command: &str, state: JobState) -> JobView {
    JobView {
        id: JobId::from_uuid(uuid::Uuid::from_u128(
            0x0197_0000_0000_7000_8000_0000_0000_0000 + n,
        )),
        workspace: workspace_id(workspace),
        session: None,
        label: label.to_owned(),
        command: command.to_owned(),
        state,
        queued_at: fixtures::NOW - 300_000,
        log: format!(".context/compute-queue/{n}.log"),
    }
}

/// The window with `jobs` in the sidebar's queue.
fn queue_shown(jobs: Vec<JobView>, chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let _queue = Queue::showing(jobs, cx);
    let app = app(SessionState::Running, SessionModes::OFF, &[]);
    shown(
        app,
        fixtures::kinds(),
        fixtures::idle_detail(),
        &fixtures::KINDS_OPEN,
        chrome,
        window,
        cx,
    )
}

/// The sidebar's queue: a test run running for 1:42, two jobs queued.
fn queue_panel(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let job = |n, workspace, label: &str, state| queue_job(n, workspace, label, label, state);
    let jobs = vec![
        job(
            1,
            SELECTED,
            "cargo nextest run",
            JobState::Running {
                started_at: fixtures::NOW - 102_000,
            },
        ),
        job(
            2,
            2,
            "cargo clippy --all-targets",
            JobState::Queued { position: 1 },
        ),
        job(
            3,
            3,
            "nix build .#ensemblr",
            JobState::Queued { position: 2 },
        ),
    ];
    queue_shown(jobs, chrome, window, cx)
}

/// The queue the command tips are hovered over: a short command running,
/// a long `&&` chain queued first, and a two-line one queued second.
fn queue_commands(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let jobs = vec![
        queue_job(
            1,
            SELECTED,
            "cargo nextest run",
            "cargo nextest run -p ensemblr-app",
            JobState::Running {
                started_at: fixtures::NOW - 102_000,
            },
        ),
        queue_job(
            2,
            2,
            "just check",
            "nix develop -c just check && cargo nextest run --workspace --no-fail-fast \
             -E 'not test(/live/)' && cargo clippy --workspace --all-targets -- -D warnings \
             && cargo doc --workspace --no-deps --document-private-items",
            JobState::Queued { position: 1 },
        ),
        queue_job(
            3,
            3,
            "nix build .#ensemblr",
            "cd apps/ensemblr &&\n  nix build .#ensemblr --print-build-logs",
            JobState::Queued { position: 2 },
        ),
    ];
    queue_shown(jobs, chrome, window, cx)
}

/// The scenes that hover the queue: each job's command tip, and an action's
/// own tip winning over the row's.
pub(super) fn surfaces() -> Vec<Surface> {
    let scene = |name, act: fn(&mut Driver<'_>)| Surface {
        name,
        sizes: &SIZES,
        chromes: Chromes::Both,
        build: queue_commands,
        act: Some(act),
    };
    vec![
        scene("queue-command-short", |d| {
            d.hover("compute-job-0");
            d.wait(REST);
        }),
        scene("queue-command-long", |d| {
            d.hover("compute-job-1");
            d.wait(REST);
        }),
        scene("queue-command-lines", |d| {
            d.hover("compute-job-2");
            d.wait(REST);
        }),
        scene("queue-command-action", |d| {
            d.hover("compute-job-1");
            d.wait(REST);
            d.hover("compute-job-1-cancel");
            d.wait(REST);
        }),
    ]
}
