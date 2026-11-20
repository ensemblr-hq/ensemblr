use ensemblr_client::TimelinePage;
use ensemblr_core::permission::ApprovalAnswer;
use ensemblr_core::timeline::{EntryKind, SubagentOutcome, TimelineEntry, TimelineSeq};
use serde_json::json;

use super::{CAP, Edge, NEAR, RowOp, Window};

fn entry(seq: u64, turn: u32, kind: EntryKind) -> TimelineEntry {
    TimelineEntry {
        seq: TimelineSeq(seq),
        turn,
        at: i64::try_from(seq).unwrap_or_default() * 1000,
        parent_call: None,
        kind,
    }
}

fn text(seq: u64) -> TimelineEntry {
    entry(
        seq,
        1,
        EntryKind::Text {
            text: format!("text {seq}"),
            incomplete: false,
        },
    )
}

fn call(seq: u64, id: &str, tool: &str) -> TimelineEntry {
    entry(
        seq,
        1,
        EntryKind::ToolCall {
            call: id.to_owned(),
            tool: tool.to_owned(),
            input: json!({}),
        },
    )
}

fn result(seq: u64, id: &str) -> TimelineEntry {
    entry(
        seq,
        1,
        EntryKind::ToolResult {
            call: id.to_owned(),
            output: "ok".to_owned(),
            is_error: false,
            truncated: false,
        },
    )
}

fn tasks(seq: u64, turn: u32) -> TimelineEntry {
    entry(seq, turn, EntryKind::TaskList { items: Vec::new() })
}

fn page(entries: Vec<TimelineEntry>, more: bool, more_after: bool) -> TimelinePage {
    TimelinePage {
        entries,
        more,
        more_after,
    }
}

fn seqs(window: &Window) -> Vec<u64> {
    window.rows().iter().map(|row| row.entry.seq.0).collect()
}

fn followers(window: &Window, row: usize) -> Vec<u64> {
    window.rows()[row]
        .followers
        .iter()
        .map(|entry| entry.seq.0)
        .collect()
}

#[test]
fn opening_shows_the_newest_page_paired() {
    let (window, op) = Window::open(
        vec![text(10), call(11, "a", "Read"), result(12, "a"), text(13)],
        true,
        false,
    );
    assert_eq!(op, RowOp::Reset(3));
    assert_eq!(seqs(&window), [10, 11, 13]);
    assert_eq!(followers(&window, 1), [12]);
    assert!(window.more_before() && window.attached());
    assert_eq!(
        (window.start(), window.end()),
        (Some(TimelineSeq(10)), Some(TimelineSeq(13)))
    );
}

#[test]
fn an_older_page_splices_in_at_the_top_and_completes_what_waited() {
    let (mut window, _) = Window::open(vec![result(12, "a"), text(13)], true, false);
    assert_eq!(seqs(&window), [13], "the result waits for its call");
    let ops = window.prepend(page(vec![text(9), call(11, "a", "Bash")], false, true));
    assert_eq!(
        ops,
        [RowOp::Splice {
            range: 0..0,
            count: 2
        }]
    );
    assert_eq!(seqs(&window), [9, 11, 13]);
    assert_eq!(
        followers(&window, 1),
        [12],
        "the call takes its waiting result"
    );
    assert!(!window.more_before());
}

#[test]
fn live_entries_append_and_complete_rows_in_place() {
    let (mut window, _) = Window::open(vec![text(1), call(2, "a", "Read")], false, false);
    let ops = window.live(vec![result(3, "a"), text(4), text(5)]);
    assert_eq!(
        ops,
        [
            RowOp::Remeasure(1..2),
            RowOp::Splice {
                range: 2..2,
                count: 2
            }
        ]
    );
    assert_eq!(followers(&window, 1), [3]);
    assert_eq!(
        window.live(vec![text(4)]),
        [],
        "an entry read twice is placed once"
    );
}

#[test]
fn past_the_cap_the_far_side_goes() {
    let entries: Vec<_> = (1..=u64::try_from(CAP).unwrap() + 10).map(text).collect();
    let (mut window, _) = Window::open(entries, false, false);
    let ops = window.evict(&(CAP..CAP + 10), CAP, None);
    assert_eq!(
        ops,
        [RowOp::Splice {
            range: 0..10,
            count: 0
        }]
    );
    assert_eq!(window.rows().len(), CAP);
    assert_eq!(window.start(), Some(TimelineSeq(11)));
    assert!(window.more_before() && window.attached());

    let ops = window.evict(&(0..5), CAP - 100, None);
    assert_eq!(
        ops,
        [RowOp::Splice {
            range: CAP - 100..CAP,
            count: 0
        }]
    );
    assert!(
        !window.attached(),
        "the bottom went: it no longer holds the newest"
    );
    assert_eq!(
        window.end(),
        Some(TimelineSeq(u64::try_from(CAP).unwrap() - 90))
    );
}

#[test]
fn an_older_page_past_the_cap_drops_the_bottom_but_never_the_rows_in_view() {
    let cap = u64::try_from(CAP).unwrap();
    let (mut window, _) = Window::open((101..=100 + cap).map(text).collect(), true, false);
    window.prepend(page((1..=100).map(text).collect(), true, false));

    // The view spans every row, as when most are folded into work lines.
    assert_eq!(window.evict(&(100..100 + CAP), CAP, Some(Edge::Top)), []);
    assert_eq!(window.rows().len(), CAP + 100, "past the cap, for now");

    // Near the top, the bottom goes, and never the page just read.
    let ops = window.evict(&(100..120), CAP, Some(Edge::Top));
    assert_eq!(
        ops,
        [RowOp::Splice {
            range: CAP..CAP + 100,
            count: 0
        }]
    );
    assert_eq!(window.start(), Some(TimelineSeq(1)));
    assert!(!window.attached());
}

#[test]
fn a_newer_page_past_the_cap_drops_the_top_but_never_the_rows_in_view() {
    let cap = u64::try_from(CAP).unwrap();
    let (mut window, _) = Window::open((1..=cap).map(text).collect(), false, true);
    window.append(page((cap + 1..=cap + 100).map(text).collect(), false, true));

    assert_eq!(window.evict(&(0..CAP), CAP, Some(Edge::Bottom)), []);
    assert_eq!(window.end(), Some(TimelineSeq(cap + 100)));

    let ops = window.evict(&(CAP + 50..CAP + 60), CAP, Some(Edge::Bottom));
    assert_eq!(
        ops,
        [RowOp::Splice {
            range: 0..100,
            count: 0
        }]
    );
    assert_eq!(window.start(), Some(TimelineSeq(101)));
    assert!(
        !window.wants_older(&(CAP - 50..CAP - 40)),
        "what went isn't asked for again at once"
    );
}

#[test]
fn a_window_coming_back_down_counts_live_entries_then_attaches() {
    let (mut window, _) = Window::open((1..=10).map(text).collect(), false, true);
    assert_eq!(window.live(vec![text(30), result(31, "x")]), []);
    assert_eq!(window.unseen(), 1, "only rows of their own count");
    assert_eq!(window.wants_newer(&(0..10)), Some(TimelineSeq(10)));
    let ops = window.append(page((11..=31).map(text).collect(), true, false));
    assert_eq!(
        ops,
        [RowOp::Splice {
            range: 10..10,
            count: 21
        }]
    );
    assert!(window.attached());
    assert_eq!(window.unseen(), 0);
    assert_eq!(window.wants_newer(&(0..31)), None);
}

#[test]
fn a_page_read_before_the_feed_s_last_entry_asks_again() {
    let (mut window, _) = Window::open((1..=10).map(text).collect(), false, true);
    window.live(vec![text(40)]);
    window.append(page((11..=30).map(text).collect(), true, false));
    assert!(!window.attached(), "entry 40 isn't held yet");
    assert_eq!(window.wants_newer(&(0..30)), Some(TimelineSeq(30)));
    window.append(page((31..=40).map(text).collect(), true, false));
    assert!(window.attached());
}

#[test]
fn a_window_asks_for_older_pages_near_the_top_and_while_short() {
    let (window, _) = Window::open((500..=520).map(text).collect(), true, false);
    assert!(window.wants_older(&(15..21)));
    assert_eq!(window.start(), Some(TimelineSeq(500)));
    let (long, _) = Window::open((1..=400).map(text).collect(), true, false);
    assert!(!long.wants_older(&(NEAR + 1..NEAR + 30)));
    assert!(long.wants_older(&(NEAR..NEAR + 30)));
    let (empty, _) = Window::open(Vec::new(), true, false);
    assert!(empty.wants_older(&(0..0)));
    assert_eq!(empty.start(), None, "nothing held: the latest page");
}

#[test]
fn children_are_routed_into_their_card() {
    let started = entry(
        5,
        1,
        EntryKind::SubagentStarted {
            call: "agent".to_owned(),
            description: "Find the callers".to_owned(),
        },
    );
    let mut step = text(6);
    step.parent_call = Some("agent".to_owned());
    let mut step_call = call(7, "inner", "Grep");
    step_call.parent_call = Some("agent".to_owned());
    let ended = entry(
        8,
        1,
        EntryKind::SubagentEnded {
            call: "agent".to_owned(),
            outcome: SubagentOutcome::Completed,
            summary: "One caller.".to_owned(),
        },
    );
    let (window, _) = Window::open(
        vec![
            call(4, "agent", "Agent"),
            started,
            step,
            step_call,
            ended,
            result(9, "agent"),
            text(10),
        ],
        false,
        false,
    );
    assert_eq!(seqs(&window), [5, 10], "the Agent call is the card's");
    assert_eq!(followers(&window, 0), [4, 8, 9]);
    let steps: Vec<u64> = window.rows()[0]
        .steps
        .iter()
        .map(|entry| entry.seq.0)
        .collect();
    assert_eq!(steps, [6, 7]);
}

#[test]
fn todo_write_shows_as_its_task_list_and_a_turns_lists_share_a_row() {
    let (mut window, _) = Window::open(
        vec![
            tasks(20, 2),
            call(21, "t2", "TodoWrite"),
            tasks(22, 2),
            result(23, "t2"),
        ],
        true,
        false,
    );
    assert_eq!(seqs(&window), [20]);
    assert_eq!(followers(&window, 0), [22]);
    // The turn's first list was on an older page: it takes the row.
    let ops = window.prepend(page(
        vec![call(18, "t1", "TodoWrite"), tasks(19, 2), result(24, "t1")],
        false,
        true,
    ));
    assert_eq!(seqs(&window), [19]);
    assert_eq!(followers(&window, 0), [20, 22]);
    assert_eq!(
        ops,
        [
            RowOp::Splice {
                range: 0..1,
                count: 0
            },
            RowOp::Splice {
                range: 0..0,
                count: 1
            }
        ]
    );
}

#[test]
fn answers_follow_their_requests() {
    let (mut window, _) = Window::open(
        vec![entry(
            3,
            1,
            EntryKind::ApprovalRequested {
                request: "r".to_owned(),
                tool: "Bash".to_owned(),
                input: json!({}),
                reason: ensemblr_core::permission::AskReason::default(),
            },
        )],
        false,
        false,
    );
    let ops = window.live(vec![entry(
        4,
        1,
        EntryKind::ApprovalAnswered {
            request: "r".to_owned(),
            answer: ApprovalAnswer::Allow,
        },
    )]);
    assert_eq!(ops, [RowOp::Remeasure(0..1)]);
    assert_eq!(followers(&window, 0), [4]);
}

#[test]
fn a_row_evicted_from_the_top_finds_its_later_followers_when_it_comes_back() {
    // A hundred rows: eviction keeps the rows in view and `KEEP` past them.
    let mut entries = vec![call(1, "slow", "Bash")];
    entries.extend((2..=100).map(text));
    entries.push(result(101, "slow"));
    let (mut window, _) = Window::open(entries, false, false);
    assert_eq!(followers(&window, 0), [101]);
    window.evict(&(95..100), 50, None);
    assert_eq!(seqs(&window), (51..=100).collect::<Vec<_>>());
    window.prepend(page(
        (1..=50)
            .map(|seq| {
                if seq == 1 {
                    call(1, "slow", "Bash")
                } else {
                    text(seq)
                }
            })
            .collect(),
        false,
        true,
    ));
    assert_eq!(seqs(&window)[0], 1);
    assert_eq!(followers(&window, 0), [101], "the result came back with it");
}

#[test]
fn a_feed_view_continues_the_window_or_not() {
    let (window, _) = Window::open((1..=10).map(text).collect(), false, false);
    assert!(window.continues(&[text(9), text(11)], true));
    assert!(window.continues(&[text(11)], true));
    assert!(!window.continues(&[text(13)], true));
    let (empty, _) = Window::open(Vec::new(), false, false);
    assert!(empty.continues(&[text(1)], false));
    assert!(!empty.continues(&[text(70)], true));
}

#[test]
fn a_page_told_of_a_newer_entry_than_it_holds_asks_for_it() {
    let (mut window, _) = Window::of_page(page((1..=10).map(text).collect(), false, false));
    window.catch_up(Some(TimelineSeq(11)));
    assert!(
        !window.attached(),
        "entry 11 came while the page was on its way"
    );
    assert_eq!(window.wants_newer(&(0..10)), Some(TimelineSeq(10)));

    let (mut window, _) = Window::of_page(page((1..=10).map(text).collect(), false, false));
    window.catch_up(Some(TimelineSeq(10)));
    assert!(window.attached(), "the page holds the newest entry");
}
