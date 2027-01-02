//! The timeline entity fed by hand, as the pump would: what it folds, the
//! pages it asks for, the live tail sealing into the render cache, the
//! prompts it shows before the daemon records them, and what a hidden tab
//! keeps.

use std::cell::RefCell;
use std::rc::Rc;

use ensemblr_client::{
    Client, LiveBlock, LiveKind, QueuedMessage, SessionChange, SessionDetail, SessionState,
    SessionSummary, SessionView, TimelinePage,
};
use ensemblr_core::message::{Message, PromptId};
use ensemblr_core::timeline::{EntryKind, TimelineEntry, TimelineSeq};
use ensemblr_core::{HarnessId, SessionId, WorkspaceId};
use gpui::{AppContext as _, Entity, TestAppContext};

use super::{Asked, SessionTimeline, Settled, TimelineFeed};
use crate::model::chat::echo::{Echo, EchoState};
use crate::model::chat::timeline::Row;
use crate::model::chat::timeline::window::CAP;
use crate::runtime::Io;
use crate::state::fake_daemon::{FakeDaemon, Unadmitted, wait_until};
use serde_json::json;

pub(crate) fn session() -> SessionId {
    SessionId::from_uuid(uuid::Uuid::from_u128(0x8a))
}

pub(crate) fn text(seq: u64, words: &str) -> TimelineEntry {
    TimelineEntry {
        seq: TimelineSeq(seq),
        turn: 1,
        at: 1_000,
        parent_call: None,
        kind: EntryKind::Text {
            text: words.to_owned(),
            incomplete: false,
        },
    }
}

pub(crate) fn prompt(seq: u64, words: &str) -> TimelineEntry {
    TimelineEntry {
        kind: EntryKind::UserPrompt {
            text: words.to_owned(),
            steered: false,
            tokens: Vec::new(),
            tray: Vec::new(),
            linked: Vec::new(),
            checkpoint: None,
            prompt_id: None,
            continued_by: None,
        },
        ..text(seq, "")
    }
}

/// The feed's view holding `entries`, `earlier` saying older ones exist.
pub(crate) fn view(
    entries: Vec<TimelineEntry>,
    live: Vec<LiveBlock>,
    earlier: bool,
) -> TimelineFeed {
    let summary = SessionSummary::new(
        session(),
        WorkspaceId::from_uuid(uuid::Uuid::from_u128(0x8b)),
        HarnessId::ClaudeCode,
        None,
        SessionState::Idle,
    );
    TimelineFeed::View(Box::new(SessionView {
        summary,
        detail: SessionDetail::default(),
        entries,
        live,
        earlier,
    }))
}

/// A timeline that folds what it is fed.
pub(crate) fn timeline(cx: &mut TestAppContext) -> Entity<SessionTimeline> {
    cx.new(|cx| SessionTimeline::offline(session(), cx))
}

pub(crate) fn feed(
    timeline: &Entity<SessionTimeline>,
    feed: TimelineFeed,
    cx: &mut TestAppContext,
) {
    timeline.update(cx, |timeline, cx| timeline.receive(feed, cx));
}

fn kinds(rows: &[Row]) -> Vec<String> {
    rows.iter()
        .map(|row| match row {
            Row::LoadingOlder => "older".to_owned(),
            Row::Entry(entry) => entry.entry.seq.0.to_string(),
            Row::Pending { message, .. } => format!("pending {}", message.text),
            Row::Live => "live".to_owned(),
        })
        .collect()
}

fn rows(timeline: &Entity<SessionTimeline>, cx: &TestAppContext) -> Vec<String> {
    timeline.read_with(cx, |timeline, _| kinds(timeline.rows()))
}

#[gpui::test]
fn a_running_session_shows_its_working_row_before_the_feed_opens(cx: &mut TestAppContext) {
    let running =
        cx.new(|cx| SessionTimeline::offline_known(session(), Some(SessionState::Running), cx));
    assert_eq!(rows(&running, cx), ["live"], "the working row, at once");
    let idle = cx.new(|cx| SessionTimeline::offline_known(session(), Some(SessionState::Idle), cx));
    assert_eq!(
        rows(&idle, cx),
        Vec::<String>::new(),
        "an idle Session waits"
    );
    // The feed's own summary wins once it comes: this one is idle.
    feed(&running, view(Vec::new(), Vec::new(), false), cx);
    assert_eq!(rows(&running, cx), Vec::<String>::new());
}

/// Feeds `timeline` through `cx` the tail of a longer Session: entries 90 to
/// 99, with older ones above.
fn feed_tail(timeline: &Entity<SessionTimeline>, cx: &mut TestAppContext) {
    let entries = (90..=99).map(|seq| text(seq, "a")).collect();
    feed(timeline, view(entries, Vec::new(), true), cx);
}

/// A timeline fed by hand whose requests go to `fake` on `runtime`, its
/// client named `label`, made in `cx`.
pub(crate) fn connected(
    fake: &FakeDaemon,
    runtime: &tokio::runtime::Runtime,
    label: &str,
    cx: &mut TestAppContext,
) -> Entity<SessionTimeline> {
    FakeDaemon::allow(cx);
    let client = runtime
        .block_on(Client::connect(fake.socket(), label))
        .unwrap();
    let timeline = timeline(cx);
    timeline.update(cx, |timeline, _| {
        timeline.client = Some(client);
        timeline.io = Some(Io::new(runtime.handle().clone()));
    });
    timeline
}

#[gpui::test]
fn opening_on_the_tail_asks_for_the_page_above_and_takes_it(cx: &mut TestAppContext) {
    let timeline = timeline(cx);
    feed_tail(&timeline, cx);
    assert_eq!(rows(&timeline, cx)[..2], ["older", "90"]);
    let asked = timeline.read_with(cx, |timeline, _| timeline.asked);
    assert_eq!(asked, Some(Asked::Older), "a short window fills itself");

    let page = TimelinePage {
        entries: (1..=89).map(|seq| text(seq, "a")).collect(),
        more: false,
        more_after: true,
    };
    feed(&timeline, TimelineFeed::Page(page), cx);
    let shown = rows(&timeline, cx);
    assert_eq!(
        (shown.len(), shown[0].as_str()),
        (99, "1"),
        "the first entry: no more above"
    );
    timeline.read_with(cx, |timeline, _| {
        assert_eq!(timeline.list().item_count(), 99);
        assert_eq!(timeline.asked, None);
    });
}

#[gpui::test]
fn a_page_that_couldnt_be_read_isnt_asked_for_again_at_once(cx: &mut TestAppContext) {
    let timeline = timeline(cx);
    feed_tail(&timeline, cx);
    assert_eq!(
        timeline.read_with(cx, |timeline, _| timeline.asked),
        Some(Asked::Older)
    );
    feed(
        &timeline,
        TimelineFeed::PageFailed(ensemblr_client::ClientError::Unexpected),
        cx,
    );
    timeline.read_with(cx, |timeline, _| {
        assert_eq!(timeline.asked, None, "it waits for the view to move");
        assert!(timeline.stalled);
    });
}

#[gpui::test]
fn a_fresh_view_asks_again_for_a_page_that_couldnt_be_read(cx: &mut TestAppContext) {
    let timeline = timeline(cx);
    feed_tail(&timeline, cx);
    feed(
        &timeline,
        TimelineFeed::PageFailed(ensemblr_client::ClientError::Disconnected),
        cx,
    );

    feed_tail(&timeline, cx);

    timeline.read_with(cx, |timeline, _| {
        assert!(!timeline.stalled);
        assert_eq!(timeline.asked, Some(Asked::Older), "a short view fills");
    });
}

#[gpui::test]
fn a_feed_turned_away_at_the_route_is_followed_again_once_the_client_connects_again(
    cx: &mut TestAppContext,
) {
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let fake = FakeDaemon::concurrent(|_| json!({"err": {"code": "internal"}}));
    FakeDaemon::allow(cx);
    let route = Unadmitted::new(fake.socket());
    let client = runtime
        .block_on(Client::dial(route.clone(), "timeline lost"))
        .unwrap();
    let timeline = timeline(cx);
    route.turn_away_once();
    fake.drop_connections();
    timeline.update(cx, |timeline, cx| {
        timeline.resume(client.clone(), &Io::new(runtime.handle().clone()), cx);
    });
    wait_until(cx, |_| route.turned_away());
    let before = fake.requests("subscribe_session").len();

    let _answer = runtime.block_on(client.status());

    wait_until(cx, |cx| {
        fake.requests("subscribe_session").len() > before
            && timeline.read_with(cx, |timeline, _| timeline.follow.is_none())
    });
}

#[gpui::test]
fn a_subscription_that_dies_leaves_the_page_asked_for(cx: &mut TestAppContext) {
    let timeline = timeline(cx);
    feed_tail(&timeline, cx);
    feed(
        &timeline,
        TimelineFeed::Failed(ensemblr_client::ClientError::Unexpected),
        cx,
    );
    timeline.read_with(cx, |timeline, _| {
        assert_eq!(timeline.asked, Some(Asked::Older), "the page is still due");
        assert!(!timeline.stalled);
    });
}

/// Prompt id `n`.
fn prompt_id(n: u128) -> PromptId {
    PromptId::from_uuid(uuid::Uuid::from_u128(n))
}

/// Echo `id` of `text`, sent as prompt id `id`.
fn echo(id: u64, text: &str) -> Echo {
    Echo {
        id,
        prompt_id: prompt_id(u128::from(id)),
        message: Message::text(text),
        state: EchoState::Sending,
    }
}

/// The prompt `words` the daemon recorded as entry `seq`, sent as prompt
/// id `id`.
fn stored_prompt(seq: u64, words: &str, id: Option<u128>) -> SessionChange {
    let mut entry = prompt(seq, words);
    if let EntryKind::UserPrompt {
        prompt_id: sent, ..
    } = &mut entry.kind
    {
        *sent = id.map(prompt_id);
    }
    SessionChange::Entry {
        entry,
        completes: None,
    }
}

/// The ids of the echoes `timeline` let go of, gathered as it says so.
fn heard(timeline: &Entity<SessionTimeline>, cx: &mut TestAppContext) -> Rc<RefCell<Vec<u64>>> {
    let recorded: Rc<RefCell<Vec<u64>>> = Rc::default();
    let kept = Rc::clone(&recorded);
    cx.update(|cx| {
        cx.subscribe(timeline, move |_, settled: &Settled, _| {
            kept.borrow_mut().extend(&settled.gone);
        })
        .detach();
    });
    recorded
}

#[gpui::test]
fn the_echoed_prompt_becomes_the_daemons_by_its_id_with_no_duplicate(cx: &mut TestAppContext) {
    let timeline = timeline(cx);
    let recorded = heard(&timeline, cx);
    feed(&timeline, view(vec![text(1, "hi")], Vec::new(), false), cx);
    let sent = [echo(7, "fix it")];
    timeline.update(cx, |timeline, cx| timeline.set_echoes(&sent, cx));
    assert_eq!(rows(&timeline, cx), ["1", "pending fix it"]);
    // A prompt with the same words but no id (the CLI's) retires nothing.
    let changes = vec![stored_prompt(2, "fix it", None)];
    feed(&timeline, TimelineFeed::Changes(changes), cx);
    assert_eq!(rows(&timeline, cx), ["1", "2", "pending fix it"]);
    let changes = vec![stored_prompt(3, "fix it", Some(7))];
    feed(&timeline, TimelineFeed::Changes(changes), cx);
    // Recorded and gone in the same fold.
    assert_eq!(rows(&timeline, cx), ["1", "2", "3"]);
    assert_eq!(*recorded.borrow(), [7]);
    timeline.read_with(cx, |timeline, _| {
        assert_eq!(timeline.list().item_count(), 3);
    });
    // AppState lets it go: the same rows, no jump.
    timeline.update(cx, |timeline, cx| timeline.set_echoes(&[], cx));
    assert_eq!(rows(&timeline, cx), ["1", "2", "3"]);
}

#[gpui::test]
fn a_prompt_recorded_in_a_page_takes_its_echos_place(cx: &mut TestAppContext) {
    let timeline = timeline(cx);
    let recorded = heard(&timeline, cx);
    feed(&timeline, view(vec![text(5, "hi")], Vec::new(), true), cx);
    let sent = [echo(7, "fix it")];
    timeline.update(cx, |timeline, cx| timeline.set_echoes(&sent, cx));
    // Recorded before the view's first entry, so only a page brings it.
    let SessionChange::Entry { entry, .. } = stored_prompt(2, "fix it", Some(7)) else {
        unreachable!("stored_prompt is an entry");
    };
    let page = TimelinePage {
        entries: vec![entry],
        more: false,
        more_after: true,
    };
    feed(&timeline, TimelineFeed::Page(page), cx);
    assert_eq!(*recorded.borrow(), [7]);
}

#[gpui::test]
fn a_prompt_stored_with_other_text_still_takes_its_echos_place(cx: &mut TestAppContext) {
    let timeline = timeline(cx);
    let recorded = heard(&timeline, cx);
    feed(&timeline, view(vec![text(1, "hi")], Vec::new(), false), cx);
    // Typed with a trailing space and a slash command the daemon expands.
    let sent = [echo(4, "/review  the dock ")];
    timeline.update(cx, |timeline, cx| timeline.set_echoes(&sent, cx));
    let changes = vec![stored_prompt(2, "Review the dock's last change.", Some(4))];
    feed(&timeline, TimelineFeed::Changes(changes), cx);
    assert_eq!(rows(&timeline, cx), ["1", "2"]);
    assert_eq!(*recorded.borrow(), [4]);
}

#[gpui::test]
fn the_same_words_sent_twice_pair_by_id_not_by_order(cx: &mut TestAppContext) {
    let timeline = timeline(cx);
    let recorded = heard(&timeline, cx);
    feed(&timeline, view(vec![text(1, "hi")], Vec::new(), false), cx);
    let sent = [echo(5, "again"), echo(6, "again")];
    timeline.update(cx, |timeline, cx| timeline.set_echoes(&sent, cx));
    assert_eq!(rows(&timeline, cx), ["1", "pending again", "pending again"]);
    // The second one lands first: it retires the second echo, not the
    // oldest.
    let changes = vec![stored_prompt(2, "again", Some(6))];
    feed(&timeline, TimelineFeed::Changes(changes), cx);
    assert_eq!(*recorded.borrow(), [6]);
    let left = timeline.read_with(cx, |timeline, _| match timeline.rows().last() {
        Some(Row::Pending { id, .. }) => Some(*id),
        _ => None,
    });
    assert_eq!(left, Some(5));
}

#[gpui::test]
fn a_failed_echo_keeps_its_row_with_why(cx: &mut TestAppContext) {
    let timeline = timeline(cx);
    feed(&timeline, view(vec![text(1, "hi")], Vec::new(), false), cx);
    let failed = Echo {
        state: EchoState::Failed("Not connected.".to_owned()),
        ..echo(3, "fix it")
    };
    timeline.update(cx, |timeline, cx| timeline.set_echoes(&[failed], cx));
    let changes = vec![stored_prompt(2, "fix it", None)];
    feed(&timeline, TimelineFeed::Changes(changes), cx);
    let last = timeline.read_with(cx, |timeline, _| timeline.rows().last().cloned());
    assert!(matches!(
        last,
        Some(Row::Pending { state: EchoState::Failed(why), .. }) if why == "Not connected."
    ));
}

/// The Session's queue, holding the prompts sent as `ids`.
fn queue_of(ids: &[u128]) -> TimelineFeed {
    let queue = ids
        .iter()
        .map(|id| QueuedMessage {
            message: Message::text("then this"),
            prompt_id: Some(prompt_id(*id)),
            parked: false,
        })
        .collect();
    let detail = SessionDetail {
        queue,
        ..SessionDetail::default()
    };
    TimelineFeed::Changes(vec![SessionChange::Detail {
        detail: Box::new(detail),
    }])
}

#[gpui::test]
fn a_prompt_sent_while_a_turn_runs_never_shows_before_its_queue_lets_it_go(
    cx: &mut TestAppContext,
) {
    let timeline =
        cx.new(|cx| SessionTimeline::offline_known(session(), Some(SessionState::Running), cx));
    let sent = |state| {
        [Echo {
            state,
            ..echo(8, "then this")
        }]
    };
    timeline.update(cx, |timeline, cx| {
        timeline.set_echoes(&sent(EchoState::Deciding), cx);
    });
    assert_eq!(rows(&timeline, cx), ["live"], "the daemon decides: nowhere");
    timeline.update(cx, |timeline, cx| {
        timeline.set_echoes(&sent(EchoState::Queued), cx);
    });
    assert_eq!(
        rows(&timeline, cx),
        ["live"],
        "queued, before the strip shows it"
    );
    feed(&timeline, queue_of(&[8]), cx);
    assert_eq!(rows(&timeline, cx), ["live"], "the strip shows it");
    feed(&timeline, queue_of(&[]), cx);
    assert_eq!(
        rows(&timeline, cx),
        ["pending then this", "live"],
        "it left the queue: on its way"
    );
}

#[gpui::test]
fn the_live_tail_grows_and_its_text_moves_into_the_cache_when_it_seals(cx: &mut TestAppContext) {
    let timeline = timeline(cx);
    let live = vec![LiveBlock {
        block: 7,
        kind: LiveKind::Text,
        text: "Hello".to_owned(),
    }];
    feed(&timeline, view(vec![text(1, "a")], live, false), cx);
    assert_eq!(rows(&timeline, cx), ["1", "live"]);
    let changes = vec![
        SessionChange::Append {
            block: 7,
            text: ", world".to_owned(),
        },
        SessionChange::Begin {
            block: 8,
            kind: LiveKind::ToolInput {
                call: "c".to_owned(),
                tool: "Read".to_owned(),
            },
        },
    ];
    feed(&timeline, TimelineFeed::Changes(changes), cx);
    timeline.read_with(cx, |timeline, _| {
        assert_eq!(timeline.live().len(), 2);
        assert_eq!(timeline.live()[0].text.as_ref(), "Hello, world");
        assert!(
            timeline.live()[1].view.is_none(),
            "a tool's input isn't parsed"
        );
    });
    let sealed = text(2, "Hello, world");
    let view_before = timeline.read_with(cx, |timeline, _| timeline.live()[0].view.clone());
    let changes = vec![
        SessionChange::Entry {
            entry: sealed,
            completes: Some(7),
        },
        SessionChange::Entry {
            entry: text(3, "{}"),
            completes: Some(8),
        },
    ];
    feed(&timeline, TimelineFeed::Changes(changes), cx);
    assert_eq!(rows(&timeline, cx), ["1", "2", "3"]);
    let from_cache =
        cx.update(|cx| SessionTimeline::text(&timeline, TimelineSeq(2), 0, "Hello, world", cx));
    assert_eq!(
        Some(from_cache),
        view_before,
        "the answer isn't parsed twice"
    );
}

#[gpui::test]
fn a_hidden_tab_holds_no_rendered_rows(cx: &mut TestAppContext) {
    let timeline = timeline(cx);
    let live = vec![LiveBlock {
        block: 1,
        kind: LiveKind::Thinking,
        text: "Hm".to_owned(),
    }];
    feed(
        &timeline,
        view((1..=5).map(|seq| text(seq, "a")).collect(), live, false),
        cx,
    );
    cx.update(|cx| {
        for seq in 1..=5 {
            SessionTimeline::text(&timeline, TimelineSeq(seq), 0, "a", cx);
        }
    });
    assert_eq!(
        timeline.read_with(cx, |timeline, _| timeline.held()),
        (5, 1)
    );
    timeline.update(cx, SessionTimeline::suspend);
    timeline.read_with(cx, |timeline, _| {
        assert_eq!(timeline.held(), (0, 0));
        assert_eq!(
            kinds(timeline.rows()),
            ["1", "2", "3", "4", "5"],
            "the window stays"
        );
    });
}

#[gpui::test]
fn a_view_that_doesnt_continue_the_window_starts_it_over(cx: &mut TestAppContext) {
    let timeline = timeline(cx);
    feed(
        &timeline,
        view(
            (1..=5).map(|seq| text(seq, "a")).collect(),
            Vec::new(),
            false,
        ),
        cx,
    );
    feed(
        &timeline,
        view(
            (5..=7).map(|seq| text(seq, "a")).collect(),
            Vec::new(),
            true,
        ),
        cx,
    );
    assert_eq!(rows(&timeline, cx), ["1", "2", "3", "4", "5", "6", "7"]);
    feed(
        &timeline,
        view(
            (40..=41).map(|seq| text(seq, "a")).collect(),
            Vec::new(),
            true,
        ),
        cx,
    );
    assert_eq!(rows(&timeline, cx), ["older", "40", "41"]);
}

#[gpui::test]
fn long_text_parses_in_the_background_and_says_when_it_landed(cx: &mut TestAppContext) {
    let timeline = timeline(cx);
    feed(&timeline, view(vec![text(1, "a")], Vec::new(), false), cx);
    let long = "word ".repeat(2_000);
    cx.update(|cx| SessionTimeline::text(&timeline, TimelineSeq(1), 0, &long, cx));
    timeline.read_with(cx, |timeline, _| {
        assert!(timeline.is_parsing(TimelineSeq(1), 0));
        assert!(!timeline.shows_content());
    });
    cx.run_until_parked();
    timeline.read_with(cx, |timeline, _| {
        assert!(!timeline.is_parsing(TimelineSeq(1), 0));
    });
}

#[gpui::test]
fn a_jump_to_a_prompt_past_the_window_opens_it_there_at_the_top(cx: &mut TestAppContext) {
    let timeline = timeline(cx);
    feed(
        &timeline,
        view(
            (200..=299).map(|seq| text(seq, "a")).collect(),
            Vec::new(),
            true,
        ),
        cx,
    );
    timeline.update(cx, |timeline, cx| {
        timeline.take_prompts(vec![ensemblr_client::TimelinePrompt {
            seq: TimelineSeq(5),
            text: "Fix the bar".to_owned(),
            reply: String::new(),
        }]);
        timeline.open_at(TimelineSeq(5), cx);
        assert_eq!(timeline.asked, Some(Asked::At(TimelineSeq(5))));
    });

    let page = TimelinePage {
        entries: std::iter::once(prompt(5, "Fix the bar"))
            .chain((6..=104).map(|seq| text(seq, "a")))
            .collect(),
        more: true,
        more_after: true,
    };
    feed(&timeline, TimelineFeed::Page(page), cx);

    timeline.read_with(cx, |timeline, _| {
        assert_eq!(kinds(&timeline.rows()[..2]), ["older", "5"]);
        assert_eq!(timeline.list().logical_scroll_top().item_ix, 1);
        assert!(!timeline.following(), "the newest entries are past it");
        assert_eq!(timeline.asked, Some(Asked::Older), "the page above follows");
    });
}

/// Rows folded into a turn's work line draw nothing, so one view can span
/// every row the window holds. The page read above it must stay: evicted, it
/// would be read again, and again.
#[gpui::test]
fn an_older_page_stays_when_the_view_spans_the_whole_window(cx: &mut TestAppContext) {
    let timeline = timeline(cx);
    let cap = u64::try_from(CAP).expect("a small cap");
    let held = (101..=100 + cap).map(|seq| text(seq, "a")).collect();
    feed(&timeline, view(held, Vec::new(), true), cx);
    timeline.update(cx, |timeline, cx| {
        *timeline.visible.get_mut() = Some(0..CAP);
        timeline.ask_for_pages(cx);
        assert_eq!(timeline.asked, Some(Asked::Older));
    });

    let page = TimelinePage {
        entries: (1..=100).map(|seq| text(seq, "a")).collect(),
        more: false,
        more_after: true,
    };
    feed(&timeline, TimelineFeed::Page(page), cx);

    assert_eq!(rows(&timeline, cx)[0], "1", "the page it read stays");
    timeline.read_with(cx, |timeline, _| {
        assert_eq!(
            timeline.window.rows().len(),
            CAP + 100,
            "every row is in view, so it holds them past the cap"
        );
        assert_eq!(timeline.asked, None, "nothing is read again");
    });
}

#[gpui::test]
fn a_view_that_starts_over_drops_the_page_asked_next_to_the_old_window(cx: &mut TestAppContext) {
    let timeline = timeline(cx);
    let entries = |seqs: std::ops::RangeInclusive<u64>| seqs.map(|seq| text(seq, "a")).collect();
    feed(&timeline, view(entries(90..=99), Vec::new(), true), cx);
    assert_eq!(
        timeline.read_with(cx, |timeline, _| timeline.asked),
        Some(Asked::Older)
    );

    // A resync that doesn't continue the window: the page above 90 would
    // land above 121.
    feed(&timeline, view(entries(121..=184), Vec::new(), false), cx);

    timeline.read_with(cx, |timeline, _| assert_eq!(timeline.asked, None));
    assert_eq!(rows(&timeline, cx)[0], "121");
}

#[gpui::test]
fn a_steered_message_never_stands_in_for_the_prompt_that_started_its_turn(cx: &mut TestAppContext) {
    let timeline = timeline(cx);
    let steer = TimelineEntry {
        kind: EntryKind::UserPrompt {
            text: "and the tests".to_owned(),
            steered: true,
            tokens: Vec::new(),
            tray: Vec::new(),
            linked: Vec::new(),
            checkpoint: None,
            prompt_id: None,
            continued_by: None,
        },
        ..text(40, "")
    };
    feed(
        &timeline,
        view(vec![steer, text(41, "a")], Vec::new(), true),
        cx,
    );

    let found = timeline.read_with(cx, |timeline, _| timeline.prompt(1));
    assert!(found.is_none(), "the turn's own prompt is on an older page");
}

#[gpui::test]
fn a_call_finds_the_card_it_launched_and_a_missing_one_finds_none(cx: &mut TestAppContext) {
    let launch =
        crate::ui::snapshots::chat::fixtures::tool_call(3, 1, "Agent", serde_json::json!({}), &[]);
    let timeline =
        cx.new(|_| SessionTimeline::with_rows(session(), vec![launch], Vec::new(), None));
    timeline.read_with(cx, |timeline, _| {
        assert_eq!(timeline.row_of_call("call-3"), Some(0));
        assert_eq!(timeline.row_of_call("call-4"), None);
    });
}

/// Toggling a Turn's changes revises the timeline and preserves other Turns' folds.
#[gpui::test]
fn changes_expand_per_turn_and_fold_again(cx: &mut TestAppContext) {
    let timeline = timeline(cx);
    timeline.update(cx, |timeline, cx| {
        let initial = timeline.revision();
        assert!(timeline.shown_changes().is_empty());
        timeline.toggle_changes(1, cx);
        timeline.toggle_changes(2, cx);
        assert!(timeline.shown_changes().contains(&1));
        assert!(timeline.shown_changes().contains(&2));
        timeline.toggle_changes(1, cx);
        assert!(!timeline.shown_changes().contains(&1));
        assert!(timeline.shown_changes().contains(&2));
        assert_eq!(timeline.revision(), initial + 3);
    });
}
