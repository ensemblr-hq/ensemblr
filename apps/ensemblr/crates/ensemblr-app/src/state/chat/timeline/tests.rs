//! The timeline entity fed by hand, as the pump would: what it folds, the
//! pages it asks for, the live tail sealing into the render cache, the
//! prompts it shows before the daemon records them, and what a hidden tab
//! keeps.

use ensemblr_client::{
    LiveBlock, LiveKind, SessionChange, SessionDetail, SessionState, SessionSummary, SessionView,
    TimelinePage,
};
use ensemblr_core::message::Message;
use ensemblr_core::timeline::{EntryKind, TimelineEntry, TimelineSeq};
use ensemblr_core::{HarnessId, SessionId, WorkspaceId};
use gpui::{AppContext as _, Entity, TestAppContext};

use std::cell::RefCell;
use std::rc::Rc;

use super::{Asked, Recorded, SessionTimeline, TimelineFeed};
use crate::model::chat::echo::{Echo, EchoState};
use crate::model::chat::timeline::Row;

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

fn prompt(seq: u64, words: &str) -> TimelineEntry {
    TimelineEntry {
        kind: EntryKind::UserPrompt {
            text: words.to_owned(),
            steered: false,
            tokens: Vec::new(),
            tray: Vec::new(),
            linked: Vec::new(),
            checkpoint: None,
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

#[gpui::test]
fn opening_on_the_tail_asks_for_the_page_above_and_takes_it(cx: &mut TestAppContext) {
    let timeline = timeline(cx);
    feed(
        &timeline,
        view(
            (90..=99).map(|seq| text(seq, "a")).collect(),
            Vec::new(),
            true,
        ),
        cx,
    );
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
    feed(
        &timeline,
        view(
            (90..=99).map(|seq| text(seq, "a")).collect(),
            Vec::new(),
            true,
        ),
        cx,
    );
    assert_eq!(
        timeline.read_with(cx, |timeline, _| timeline.asked),
        Some(Asked::Older)
    );
    feed(
        &timeline,
        TimelineFeed::Failed(ensemblr_client::ClientError::Unexpected),
        cx,
    );
    timeline.read_with(cx, |timeline, _| {
        assert_eq!(timeline.asked, None, "it waits for the view to move");
        assert!(timeline.stalled);
    });
}

/// Echo `id` of `text`, sent at `sent_at`.
fn echo(id: u64, text: &str, sent_at: i64) -> Echo {
    Echo {
        id,
        message: Message::text(text),
        sent_at,
        state: EchoState::Sending,
    }
}

#[gpui::test]
fn the_echoed_prompt_becomes_the_daemons_with_no_duplicate(cx: &mut TestAppContext) {
    let timeline = timeline(cx);
    let recorded: Rc<RefCell<Vec<u64>>> = Rc::default();
    let heard = Rc::clone(&recorded);
    cx.update(|cx| {
        cx.subscribe(&timeline, move |_, Recorded(ids), _| {
            heard.borrow_mut().extend(ids);
        })
        .detach();
    });
    feed(&timeline, view(vec![text(1, "hi")], Vec::new(), false), cx);
    // Sent after the entries' clock (1 000): an older "fix it" isn't it.
    let sent = [echo(7, "fix it", 900), echo(8, "fix it", 5_000)];
    timeline.update(cx, |timeline, cx| timeline.set_echoes(&sent, cx));
    assert_eq!(rows(&timeline, cx), ["1", "pending fix it", "pending fix it"]);
    let changes = vec![SessionChange::Entry {
        entry: prompt(2, "fix it"),
        completes: None,
    }];
    feed(&timeline, TimelineFeed::Changes(changes), cx);
    // One recorded prompt, one echo gone, in the same fold.
    assert_eq!(rows(&timeline, cx), ["1", "2", "pending fix it"]);
    assert_eq!(*recorded.borrow(), [7]);
    timeline.read_with(cx, |timeline, _| {
        assert_eq!(timeline.list().item_count(), 3);
    });
    // AppState lets it go: the same rows, no jump.
    timeline.update(cx, |timeline, cx| timeline.set_echoes(&sent[1..], cx));
    assert_eq!(rows(&timeline, cx), ["1", "2", "pending fix it"]);
}

#[gpui::test]
fn a_failed_echo_keeps_its_row_with_why(cx: &mut TestAppContext) {
    let timeline = timeline(cx);
    feed(&timeline, view(vec![text(1, "hi")], Vec::new(), false), cx);
    let failed = Echo {
        state: EchoState::Failed("Not connected.".to_owned()),
        ..echo(3, "fix it", 900)
    };
    timeline.update(cx, |timeline, cx| timeline.set_echoes(&[failed], cx));
    let changes = vec![SessionChange::Entry {
        entry: prompt(2, "fix it"),
        completes: None,
    }];
    feed(&timeline, TimelineFeed::Changes(changes), cx);
    let last = timeline.read_with(cx, |timeline, _| timeline.rows().last().cloned());
    assert!(matches!(
        last,
        Some(Row::Pending { state: EchoState::Failed(why), .. }) if why == "Not connected."
    ));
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
    let from_cache = timeline.update(cx, |timeline, cx| {
        timeline.text(TimelineSeq(2), 0, "Hello, world", cx)
    });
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
    timeline.update(cx, |timeline, cx| {
        for seq in 1..=5 {
            timeline.text(TimelineSeq(seq), 0, "a", cx);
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
    timeline.update(cx, |timeline, cx| {
        timeline.text(TimelineSeq(1), 0, &long, cx);
        assert!(timeline.is_parsing(TimelineSeq(1), 0));
        assert!(!timeline.shows_content());
    });
    cx.run_until_parked();
    timeline.read_with(cx, |timeline, _| {
        assert!(!timeline.is_parsing(TimelineSeq(1), 0));
    });
}
