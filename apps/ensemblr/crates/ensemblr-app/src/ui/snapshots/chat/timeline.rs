//! The chat tabs' scenes of part B (phase 8): the timeline with every entry kind, streaming, failures, empty, 10,000 entries scrolled up, expanded, Subagents, a clamped prompt (T1–T8), answers with tables, and the approval and question cards (A1–A3); and the shared timeline's (ADR 0131): the prompt expanded, a settled turn folded and its ledger open, a failed last call, a chart.
//!
//! Each is the Main window on the crowded fixtures, the selected
//! Workspace's own Session open in its chat tabs with B's rows in part A's
//! `TimelineView`, under it part C's composer or the card that takes its
//! place.

pub(in crate::ui::snapshots) mod control_calls;
mod failure_scenes;

use ensemblr_client::{ContextUsage, SessionDetail, SessionState, SessionSummary, WorkspacesEvent};
use ensemblr_core::timeline::TimelineSeq;
use ensemblr_core::{HarnessId, ThinkingLevel};
use ensemblr_ui::question::{QuestionCard, Staged};
use ensemblr_ui::snapshots::SIZES;
use ensemblr_ui::title_bar::Chrome;
use gpui::{AnyView, App, AppContext as _, Entity, Window};

use super::super::{Chromes, Scene, fixtures as app_fixtures};
use super::composer::{self, MakeTimeline, open_tab, timeline_window};
use super::fixtures;
use crate::model::chat::TabKey;
use crate::model::chat::echo::EchoState;
use crate::model::chat::timeline::Row;
use crate::model::workspaces::testing::workspace_id;
use crate::state::app::{AppState, Feed};
use crate::state::chat::timeline::{LiveView, SessionTimeline};
use crate::ui::chat::view::ChatTabsView;
use crate::ui::main_window::MainWindow;

/// This part's scenes.
pub(super) fn scenes() -> Vec<Scene> {
    let scene = |name, build| Scene {
        name,
        sizes: &SIZES,
        chromes: Chromes::Both,
        build,
    };
    vec![
        scene("timeline-kinds", kinds),
        scene("timeline-streaming", streaming),
        scene("timeline-working-empty", working_empty),
        scene("timeline-failures", failures),
        scene("timeline-failures-codes-1", failure_scenes::codes_one),
        scene("timeline-failures-codes-2", failure_scenes::codes_two),
        scene("timeline-failures-codes-3", failure_scenes::codes_three),
        scene("timeline-failures-codes-4", failure_scenes::codes_four),
        scene("timeline-failures-details", failure_scenes::details),
        scene("timeline-failure-signing-in", failure_scenes::signing_in),
        scene("timeline-notices-harness", failure_scenes::notices),
        scene(
            "timeline-notices-plan-tool",
            failure_scenes::notice_plan_tool,
        ),
        scene(
            "timeline-notices-connectors",
            failure_scenes::notices_connectors,
        ),
        scene("timeline-refused-actions", failure_scenes::refused),
        scene(
            "timeline-refused-actions-modes-off",
            failure_scenes::refused_modes_off,
        ),
        scene(
            "timeline-continue-at-reset-off",
            failure_scenes::continue_off,
        ),
        scene(
            "timeline-continue-at-reset-user",
            failure_scenes::continue_user,
        ),
        scene(
            "timeline-continue-at-reset-afk",
            failure_scenes::continue_afk,
        ),
        scene(
            "timeline-continue-at-reset-sent",
            failure_scenes::continue_sent,
        ),
        scene("timeline-empty", empty_tab),
        scene("timeline-branching", branching),
        scene("timeline-long", long),
        scene("timeline-rail-awake", rail_awake),
        scene("timeline-expanded-all", expanded_all),
        scene("timeline-subagents", subagents),
        scene("timeline-subagent-failed-closed", subagent_failed_closed),
        scene("timeline-subagent-failed-open", subagent_failed_open),
        scene("timeline-subagent-failed-details", subagent_failed_details),
        scene("timeline-prompt-clamped", clamped),
        scene("timeline-prompt-expanded", expanded),
        scene("timeline-settled", settled),
        scene("timeline-changes", changes),
        scene("timeline-changes-open", changes_open),
        scene("timeline-ledger-open", ledger_open),
        scene("timeline-failed-call", failed_call),
        scene("timeline-chart", chart),
        scene("timeline-control-calls", control_calls::scene),
        scene("timeline-memory", control_calls::memory),
        scene("timeline-tables", tables),
        scene("timeline-echo-sending", echo_sending),
        scene("timeline-echo-failed", echo_failed),
        scene("approval-pending", approval),
        scene("question-single", question_single),
        scene("question-multi-other", question_multi),
    ]
}

/// The crowded fixtures with the selected Workspace's own Session named,
/// in `state` and open, and two more tabs beside it.
pub(crate) fn app(state: SessionState) -> AppState {
    let mut app = app_fixtures::crowded();
    let ours = SessionSummary {
        name: Some("Fix the login redirect".to_owned()),
        rank: "0000".to_owned(),
        thinking: Some(ThinkingLevel::High),
        context: Some(ContextUsage {
            used: 64_210,
            window: 200_000,
        }),
        ..SessionSummary::new(
            fixtures::session(),
            workspace_id(app_fixtures::SELECTED),
            HarnessId::ClaudeCode,
            Some("claude-opus-4-1".to_owned()),
            state,
        )
    };
    app.fold(Feed::Event(WorkspacesEvent::SessionsChanged(vec![
        ours,
        composer::session(2, "Review the diff", SessionState::Idle, 4),
        composer::session(3, "Bench the switch time", SessionState::Idle, 0),
    ])));
    app.chat_mut()
        .workspaces
        .entry(workspace_id(app_fixtures::SELECTED))
        .or_default()
        .active = Some(TabKey::Session(fixtures::session()));
    app
}

/// A timeline of `rows` with `live` and `detail`, its rows in `open`
/// toggled open.
fn timeline(
    rows: Vec<Row>,
    live: Vec<LiveView>,
    detail: SessionDetail,
    open: &[TimelineSeq],
    cx: &mut App,
) -> Entity<SessionTimeline> {
    let timeline =
        cx.new(|_| SessionTimeline::with_rows(fixtures::session(), rows, live, Some(detail)));
    timeline.update(cx, |timeline, cx| {
        for seq in open {
            timeline.toggle(*seq, cx);
        }
    });
    timeline
}

/// The Main window on `app(state)`, its open tab showing what `make`
/// makes; `then` sets the chat tabs up once their views are made.
fn scene(
    state: SessionState,
    chrome: Chrome,
    window: &mut Window,
    cx: &mut App,
    make: impl FnOnce(&mut App) -> Entity<SessionTimeline> + 'static,
    then: impl FnOnce(&Entity<ChatTabsView>, &mut Window, &mut App),
) -> AnyView {
    let make: MakeTimeline = Box::new(move |_, cx| make(cx));
    timeline_window(
        app(state),
        Some(make),
        chrome,
        window,
        cx,
        |chat, _, window, cx| {
            then(chat, window, cx);
        },
    )
}

/// The Main window on an idle Session whose timeline is `rows`.
pub(in crate::ui::snapshots) fn idle_with(
    rows: Vec<Row>,
    chrome: Chrome,
    window: &mut Window,
    cx: &mut App,
) -> AnyView {
    with_open(SessionState::Idle, (rows, &[]), chrome, window, cx)
}

/// The Main window on a Session in `state` whose timeline is `rows`, the
/// entries `open` opened.
pub(in crate::ui::snapshots) fn with_open(
    state: SessionState,
    (rows, open): (Vec<Row>, &'static [TimelineSeq]),
    chrome: Chrome,
    window: &mut Window,
    cx: &mut App,
) -> AnyView {
    let make = move |cx: &mut App| timeline(rows, Vec::new(), fixtures::idle_detail(), open, cx);
    scene(state, chrome, window, cx, make, as_made)
}

/// The Main window on a Session whose turn runs `rows`, with `detail`, its
/// activity marked in the window, and the moves of the calls in `asked` on
/// their way.
pub(super) fn running_with(
    rows: Vec<Row>,
    detail: SessionDetail,
    asked: &'static [&'static str],
    (chrome, window, cx): (Chrome, &mut Window, &mut App),
) -> AnyView {
    let app = composer::with_marks(
        app(SessionState::Running),
        fixtures::session(),
        &detail.activity,
    );
    let built: MakeTimeline = Box::new(move |_, cx| {
        let timeline = timeline(rows, Vec::new(), detail, &[], cx);
        timeline.update(cx, |timeline, _| timeline.seed_moves(asked));
        timeline
    });
    timeline_window(app, Some(built), chrome, window, cx, |_, _, _, _| {})
}

/// The Main window over the first permission request, its Session's
/// detail carrying `activity`: the strip over the approval card.
/// The Session runs on Codex, the Harness that reports a goal: Claude Code
/// reports none, so its tab never carries a goal glyph. In `chrome` and
/// `window`, through `cx`.
pub(in crate::ui::snapshots) fn approval_with_activity(
    activity: ensemblr_client::SessionActivity,
    chrome: Chrome,
    window: &mut Window,
    cx: &mut App,
) -> AnyView {
    let (rows, mut detail) = fixtures::approvals();
    let mut app = composer::with_marks(
        app(SessionState::AwaitingApproval),
        fixtures::session(),
        &activity,
    );
    update_session(&mut app, |summary| summary.harness = HarnessId::Codex);
    detail.activity = activity;
    let built: MakeTimeline = Box::new(move |_, cx| timeline(rows, Vec::new(), detail, &[], cx));
    timeline_window(app, Some(built), chrome, window, cx, |_, _, _, _| {})
}

/// Applies `change` to the fixture Session's summary and tells `app`.
fn update_session(app: &mut AppState, change: impl Fn(&mut SessionSummary)) {
    let workspace = workspace_id(app_fixtures::SELECTED);
    let sessions: Vec<SessionSummary> = app
        .store()
        .sessions_of(workspace)
        .cloned()
        .map(|mut summary| {
            if summary.id == fixtures::session() {
                change(&mut summary);
            }
            summary
        })
        .collect();
    app.fold(Feed::Event(WorkspacesEvent::SessionsChanged(sessions)));
}

/// The Main window on an idle Session whose timeline is `rows`, the
/// ledger of turn `turn` open.
pub(in crate::ui::snapshots) fn idle_with_ledger(
    rows: Vec<Row>,
    turn: u32,
    chrome: Chrome,
    window: &mut Window,
    cx: &mut App,
) -> AnyView {
    let make = move |cx: &mut App| {
        let timeline = timeline(rows, Vec::new(), fixtures::idle_detail(), &[], cx);
        timeline.update(cx, |timeline, cx| timeline.toggle_turn(turn, cx));
        timeline
    };
    scene(SessionState::Idle, chrome, window, cx, make, as_made)
}

/// The moment Send was pressed: the prompt and its file chip in the
/// timeline, "Sending…" under it, before the daemon recorded it.
pub(in crate::ui::snapshots) fn echo_sending(
    chrome: Chrome,
    window: &mut Window,
    cx: &mut App,
) -> AnyView {
    echoed(None, chrome, window, cx)
}

/// A prompt that couldn't be sent: why, with Retry and Edit prompt.
fn echo_failed(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let why = crate::strings::tr("failures-lost-daemon");
    echoed(Some(why), chrome, window, cx)
}

/// [`app`] idle, the owner's prompt echoed after a short exchange, failed
/// with `failed`.
fn echoed(failed: Option<&str>, chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let mut app = app(SessionState::Idle);
    let key = TabKey::Session(fixtures::session());
    let chat = app.chat_mut();
    let prompt_id = crate::model::chat::echo::new_prompt_id();
    let id = chat.echo(
        key,
        fixtures::echoed_message(),
        (prompt_id, EchoState::Sending),
    );
    if let Some(why) = failed {
        chat.set_echo(id, EchoState::Failed(why.to_owned()));
    }
    let make: MakeTimeline = Box::new(|_, cx| {
        timeline(
            fixtures::before_echo(),
            Vec::new(),
            fixtures::idle_detail(),
            &[],
            cx,
        )
    });
    timeline_window(app, Some(make), chrome, window, cx, |_, _, _, _| {})
}

/// Nothing more to set up.
fn as_made(_: &Entity<ChatTabsView>, _: &mut Window, _: &mut App) {}

/// T1: every kind, the Edit and a thought open.
pub(super) fn kinds(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let make = |cx: &mut App| {
        timeline(
            fixtures::kinds(),
            Vec::new(),
            fixtures::idle_detail(),
            &fixtures::KINDS_OPEN,
            cx,
        )
    };
    scene(SessionState::Idle, chrome, window, cx, make, as_made)
}

/// Shows T1's timeline in `main`'s open tab: the shell's scene of the
/// Workspace with the sidebar hidden.
pub(crate) fn open_kinds(main: &Entity<MainWindow>, window: &mut Window, cx: &mut App) {
    let make: MakeTimeline = Box::new(|_, cx| {
        timeline(
            fixtures::kinds(),
            Vec::new(),
            fixtures::idle_detail(),
            &fixtures::KINDS_OPEN,
            cx,
        )
    });
    open_tab(main, Some(make), window, cx, |_, _, _, _| {});
}

/// T2: a turn running, streaming.
fn streaming(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let make = |cx: &mut App| {
        let live = fixtures::live(cx);
        timeline(
            fixtures::streaming(),
            live,
            fixtures::idle_detail(),
            &[],
            cx,
        )
    };
    scene(SessionState::Running, chrome, window, cx, make, as_made)
}

/// A turn that runs before anything came back: the working row where the
/// reply will go, not an empty column.
fn working_empty(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let make = |cx: &mut App| {
        timeline(
            vec![Row::Live],
            Vec::new(),
            fixtures::idle_detail(),
            &[],
            cx,
        )
    };
    scene(SessionState::Running, chrome, window, cx, make, as_made)
}

/// T3: every failure.
fn failures(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let make = |cx: &mut App| {
        timeline(
            fixtures::failures(),
            Vec::new(),
            fixtures::read_only_detail(),
            &[],
            cx,
        )
    };
    // The last turn was stopped, which leaves the Session idle.
    scene(SessionState::Idle, chrome, window, cx, make, as_made)
}

/// T4: a new draft tab beside the Workspace's Sessions.
fn empty_tab(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let mut app = app(SessionState::Idle);
    let tabs = app
        .chat_mut()
        .workspaces
        .entry(workspace_id(app_fixtures::SELECTED))
        .or_default();
    tabs.drafts.push(1);
    tabs.active = Some(TabKey::Draft(1));
    timeline_window(app, None, chrome, window, cx, |_, _, _, _| {})
}

/// A Session branch just asked for: its tab in front, "Branching…" with
/// the spinner, no composer, until its summary lands.
fn branching(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let mut app = app(SessionState::Idle);
    let branch = ensemblr_core::SessionId::from_uuid(uuid::Uuid::from_u128(0xb1));
    app.chat_mut()
        .branching(workspace_id(app_fixtures::SELECTED), 1, branch);
    timeline_window(app, None, chrome, window, cx, |_, _, _, _| {})
}

/// Returns the long transcript's timeline, made through `cx`.
fn long_timeline(cx: &mut App) -> Entity<SessionTimeline> {
    timeline(
        fixtures::long(),
        Vec::new(),
        fixtures::idle_detail(),
        &[],
        cx,
    )
}

/// T5: far into a long session, scrolled to where older entries load,
/// Jump to latest showing.
/// In `chrome` and `window`, through `cx`.
/// It goes Home, as the user would, so the view stops following.
fn long(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    scene(
        SessionState::Idle,
        chrome,
        window,
        cx,
        long_timeline,
        |chat, _, cx| {
            let tabs = chat.read(cx).current().cloned();
            if let Some(timeline) = tabs.and_then(|tabs| tabs.read(cx).timeline().cloned()) {
                timeline.update(cx, SessionTimeline::scroll_to_top);
            }
        },
    )
}

/// Twelve turns at their end, the pointer on the rail's strip: its ticks
/// lift from their resting ink, the last prompt's longest.
/// In `chrome` and `window`, through `cx`.
fn rail_awake(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    scene(
        SessionState::Idle,
        chrome,
        window,
        cx,
        long_timeline,
        |chat, _, cx| {
            if let Some(view) = chat.read(cx).timeline_view().cloned() {
                let rail = view.read(cx).rail().clone();
                rail.update(cx, |rail, cx| rail.wake(true, cx));
            }
        },
    )
}

/// T6: after Collapse all, every tool call open.
fn expanded_all(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let make = |cx: &mut App| {
        let timeline = timeline(
            fixtures::kinds(),
            Vec::new(),
            fixtures::idle_detail(),
            &[],
            cx,
        );
        timeline.update(cx, SessionTimeline::collapse_all);
        timeline
    };
    scene(SessionState::Idle, chrome, window, cx, make, as_made)
}

/// T7: three Subagents started together, the first open.
fn subagents(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let make = |cx: &mut App| {
        timeline(
            fixtures::subagents(),
            Vec::new(),
            fixtures::idle_detail(),
            &[fixtures::OPEN_SUBAGENT],
            cx,
        )
    };
    scene(SessionState::Idle, chrome, window, cx, make, as_made)
}

/// The failed Subagent between two finished ones, with `open` toggled, in
/// `chrome` and `window`, through `cx`.
fn subagent_failed(
    open: &'static [TimelineSeq],
    chrome: Chrome,
    window: &mut Window,
    cx: &mut App,
) -> AnyView {
    let make = move |cx: &mut App| {
        timeline(
            fixtures::failed_subagent(),
            Vec::new(),
            fixtures::idle_detail(),
            open,
            cx,
        )
    };
    scene(SessionState::Idle, chrome, window, cx, make, as_made)
}

/// The failed Subagent's card shut.
fn subagent_failed_closed(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    subagent_failed(&[], chrome, window, cx)
}

/// The failed Subagent's card open, its Details shut.
fn subagent_failed_open(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    subagent_failed(&[fixtures::FAILED_SUBAGENT.0], chrome, window, cx)
}

/// The failed Subagent's card and its Details open.
fn subagent_failed_details(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    const OPEN: [TimelineSeq; 2] = [fixtures::FAILED_SUBAGENT.0, fixtures::FAILED_SUBAGENT.1];
    subagent_failed(&OPEN, chrome, window, cx)
}

/// T8: a long prompt cut short, with its attachments.
/// In `chrome` and `window`, through `cx`.
fn clamped(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    idle_with(fixtures::clamped(), chrome, window, cx)
}

/// T8b: the long prompt of T8 shown whole after Show more.
fn expanded(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let make = |cx: &mut App| {
        timeline(
            fixtures::clamped(),
            Vec::new(),
            fixtures::idle_detail(),
            &[TimelineSeq(1)],
            cx,
        )
    };
    scene(SessionState::Idle, chrome, window, cx, make, as_made)
}

/// A settled turn folded to its work line, its answer with Copy, its diff
/// summary and its Checkpoint.
/// In `chrome` and `window`, through `cx`.
fn settled(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    idle_with(fixtures::settled(), chrome, window, cx)
}

/// A turn that changed 13 files: its diff summary folded to chips, with
/// Restore on its head.
/// In `chrome` and `window`, through `cx`.
fn changes(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    idle_with(fixtures::changed(), chrome, window, cx)
}

/// The same turn with its files shown whole.
fn changes_open(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let make = |cx: &mut App| {
        let timeline = timeline(
            fixtures::changed(),
            Vec::new(),
            fixtures::idle_detail(),
            &[],
            cx,
        );
        timeline.update(cx, |timeline, cx| {
            timeline.toggle_changes(fixtures::TURN, cx);
        });
        timeline
    };
    scene(SessionState::Idle, chrome, window, cx, make, as_made)
}

/// The same turn with its ledger open, the failing test run opened to its
/// failures.
pub(in crate::ui::snapshots) fn ledger_open(
    chrome: Chrome,
    window: &mut Window,
    cx: &mut App,
) -> AnyView {
    let make = |cx: &mut App| {
        let timeline = timeline(
            fixtures::settled(),
            Vec::new(),
            fixtures::idle_detail(),
            &[TimelineSeq(fixtures::TEST_RUN)],
            cx,
        );
        timeline.update(cx, |timeline, cx| timeline.toggle_turn(fixtures::TURN, cx));
        timeline
    };
    scene(SessionState::Idle, chrome, window, cx, make, as_made)
}

/// A settled turn whose last call failed: the work line says why.
/// In `chrome` and `window`, through `cx`.
fn failed_call(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    idle_with(fixtures::failed_last(), chrome, window, cx)
}

/// An answer with a chart (ADR 0132).
/// In `chrome` and `window`, through `cx`.
fn chart(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    idle_with(fixtures::charted(), chrome, window, cx)
}

/// The answers with tables (ADR 0135): the owner's table with a sentence
/// in its middle column, a table of figures and a year of prices that
/// scrolls, every one inside the reading column.
fn tables(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    use ensemblr_ui::snapshots::tables::{BOARDS, FIGURES, MONTHS, QUESTION};
    let make = |cx: &mut App| {
        timeline(
            vec![
                fixtures::prompt(1, 1, QUESTION),
                fixtures::text(2, 1, BOARDS),
                fixtures::text(3, 1, FIGURES),
                fixtures::text(4, 1, MONTHS),
            ],
            Vec::new(),
            fixtures::idle_detail(),
            &[],
            cx,
        )
    };
    scene(SessionState::Idle, chrome, window, cx, make, as_made)
}

/// A card scene: `rows` waiting on `detail`, in `state`; `then` sets the
/// card up.
fn card_scene(
    (rows, detail): (Vec<Row>, SessionDetail),
    state: SessionState,
    chrome: Chrome,
    window: &mut Window,
    cx: &mut App,
    then: impl FnOnce(&Entity<QuestionCard>, &mut Window, &mut App),
) -> AnyView {
    let make = move |cx: &mut App| timeline(rows, Vec::new(), detail, &[], cx);
    scene(state, chrome, window, cx, make, |chat, window, cx| {
        if let Some(card) = chat.read(cx).questions().cloned() {
            then(&card, window, cx);
        }
    })
}

/// A1: the first of two permission requests.
fn approval(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    card_scene(
        fixtures::approvals(),
        SessionState::AwaitingApproval,
        chrome,
        window,
        cx,
        |_, _, _| {},
    )
}

/// A2: one Question, the keyboard on the card.
fn question_single(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    card_scene(
        fixtures::questions(false),
        SessionState::AwaitingAnswer,
        chrome,
        window,
        cx,
        |card, window, cx| card.update(cx, |card, cx| card.stage(&[], window, cx)),
    )
}

/// A3: the second of two Questions, two options picked, the keyboard on
/// the second, a note written.
fn question_multi(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    card_scene(
        fixtures::questions(true),
        SessionState::AwaitingAnswer,
        chrome,
        window,
        cx,
        |card, window, cx| {
            use Staged::{Press, Type};
            card.update(cx, |card, cx| {
                card.stage(
                    &[
                        Press("1"),
                        Press("1"),
                        Press("2"),
                        Press("n"),
                        Type("Keep In review expanded whatever the width."),
                    ],
                    window,
                    cx,
                );
            });
        },
    )
}
