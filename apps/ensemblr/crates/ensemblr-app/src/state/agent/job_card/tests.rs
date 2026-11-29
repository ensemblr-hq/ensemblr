use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use ensemblr_core::queue::JobId;
use gpui::{Entity, TestAppContext};

use super::{CardEvent, JobCard};
use crate::model::agent::job_card::{
    CLOSE_GRACE, Detail, Fetch, History, OPEN_DELAY, PENDING_FOR, Target,
};
use crate::model::workspaces::testing::workspace_id;

/// A little under and a little over a delay, to land on either side of it.
const NUDGE: Duration = Duration::from_millis(2);

/// The target of job `n`.
fn target(n: u128) -> Target {
    Target {
        job: JobId::from_uuid(uuid::Uuid::from_u128(n)),
        workspace: workspace_id(1),
    }
}

/// A detail that says the command usually takes `typical_ms`.
fn detail(typical_ms: i64) -> Detail {
    Detail {
        history: History {
            typical_ms: Some(typical_ms),
            ..History::default()
        },
        ..Detail::default()
    }
}

/// The app's job card, and the events it emits from now on.
fn card_with_events(cx: &mut TestAppContext) -> (Entity<JobCard>, Rc<RefCell<Vec<CardEvent>>>) {
    let card = cx.update(JobCard::of);
    let events = Rc::new(RefCell::new(Vec::new()));
    let seen = Rc::clone(&events);
    cx.update(|cx| {
        cx.subscribe(&card, move |_, event: &CardEvent, _| {
            seen.borrow_mut().push(*event);
        })
        .detach();
    });
    (card, events)
}

/// Lets `by` pass on the simulated clock and the work it woke run.
fn pass(cx: &mut TestAppContext, by: Duration) {
    cx.executor().advance_clock(by);
    cx.run_until_parked();
}

/// The open card's job, if any.
fn open(card: &Entity<JobCard>, cx: &mut TestAppContext) -> Option<Target> {
    card.read_with(cx, |card, _| card.open())
}

#[gpui::test]
fn a_card_opens_when_the_pointer_has_rested_on_a_row(cx: &mut TestAppContext) {
    let (card, events) = card_with_events(cx);

    card.update(cx, |card, cx| card.row_hover(target(1), true, cx));
    pass(cx, OPEN_DELAY.saturating_sub(NUDGE));
    assert_eq!(open(&card, cx), None, "not yet");

    pass(cx, NUDGE * 2);
    assert_eq!(open(&card, cx), Some(target(1)));
    assert_eq!(*events.borrow(), [CardEvent::Opened(target(1))]);
}

#[gpui::test]
fn a_pointer_that_leaves_before_the_delay_opens_nothing(cx: &mut TestAppContext) {
    let (card, events) = card_with_events(cx);
    card.update(cx, |card, cx| card.row_hover(target(1), true, cx));
    pass(cx, OPEN_DELAY / 2);

    card.update(cx, |card, cx| card.row_hover(target(1), false, cx));
    pass(cx, OPEN_DELAY * 2);

    assert_eq!(open(&card, cx), None);
    assert!(events.borrow().is_empty());
}

#[gpui::test]
fn the_card_stays_while_the_pointer_crosses_to_it(cx: &mut TestAppContext) {
    let (card, _) = card_with_events(cx);
    card.update(cx, |card, cx| card.row_hover(target(1), true, cx));
    pass(cx, OPEN_DELAY + NUDGE);

    card.update(cx, |card, cx| card.row_hover(target(1), false, cx));
    pass(cx, CLOSE_GRACE.saturating_sub(NUDGE));
    card.update(cx, |card, cx| card.card_hover(true, cx));
    pass(cx, CLOSE_GRACE * 4);

    assert_eq!(open(&card, cx), Some(target(1)), "the pointer is on it");
}

#[gpui::test]
fn the_card_closes_shortly_after_the_pointer_left_both(cx: &mut TestAppContext) {
    let (card, events) = card_with_events(cx);
    card.update(cx, |card, cx| card.row_hover(target(1), true, cx));
    pass(cx, OPEN_DELAY + NUDGE);
    card.update(cx, |card, cx| card.row_hover(target(1), false, cx));
    card.update(cx, |card, cx| card.card_hover(true, cx));
    card.update(cx, |card, cx| card.card_hover(false, cx));

    pass(cx, CLOSE_GRACE.saturating_sub(NUDGE));
    assert_eq!(open(&card, cx), Some(target(1)), "the grace isn't over");
    pass(cx, NUDGE * 2);

    assert_eq!(open(&card, cx), None);
    assert_eq!(
        *events.borrow(),
        [CardEvent::Opened(target(1)), CardEvent::Closed(target(1))]
    );
}

#[gpui::test]
fn the_pointer_going_to_another_row_moves_the_card_at_once(cx: &mut TestAppContext) {
    let (card, events) = card_with_events(cx);
    card.update(cx, |card, cx| card.row_hover(target(1), true, cx));
    pass(cx, OPEN_DELAY + NUDGE);

    card.update(cx, |card, cx| card.row_hover(target(1), false, cx));
    card.update(cx, |card, cx| card.row_hover(target(2), true, cx));

    assert_eq!(open(&card, cx), Some(target(2)));
    assert_eq!(
        *events.borrow(),
        [
            CardEvent::Opened(target(1)),
            CardEvent::Closed(target(1)),
            CardEvent::Opened(target(2))
        ]
    );
}

#[gpui::test]
fn a_job_that_leaves_the_queue_closes_its_card(cx: &mut TestAppContext) {
    let (card, events) = card_with_events(cx);
    card.update(cx, |card, cx| card.row_hover(target(1), true, cx));
    pass(cx, OPEN_DELAY + NUDGE);

    card.update(cx, |card, cx| card.retain(|job| job != target(1).job, cx));

    assert_eq!(open(&card, cx), None);
    assert_eq!(events.borrow().last(), Some(&CardEvent::Closed(target(1))));
}

#[gpui::test]
fn a_job_still_in_the_queue_keeps_its_card(cx: &mut TestAppContext) {
    let (card, _) = card_with_events(cx);
    card.update(cx, |card, cx| card.row_hover(target(1), true, cx));
    pass(cx, OPEN_DELAY + NUDGE);

    card.update(cx, |card, cx| card.retain(|_| true, cx));

    assert_eq!(open(&card, cx), Some(target(1)));
}

#[gpui::test]
fn the_detail_lands_on_the_open_card_and_on_no_other(cx: &mut TestAppContext) {
    let (card, _) = card_with_events(cx);
    card.update(cx, |card, cx| card.row_hover(target(1), true, cx));
    pass(cx, OPEN_DELAY + NUDGE);

    card.update(cx, |card, cx| card.set_detail(target(2).job, detail(5), cx));
    assert_eq!(
        card.read_with(cx, |card, _| card.fetch().clone()),
        Fetch::Pending
    );

    card.update(cx, |card, cx| card.set_detail(target(1).job, detail(7), cx));
    assert_eq!(
        card.read_with(cx, |card, _| card.fetch().clone()),
        Fetch::Ready(detail(7))
    );
    card.update(cx, |card, cx| card.set_detail(target(1).job, detail(9), cx));
    assert_eq!(
        card.read_with(cx, |card, _| card.fetch().clone()),
        Fetch::Ready(detail(9)),
        "the next poll replaces it"
    );
}

#[gpui::test]
fn a_late_answer_after_the_card_closed_is_dropped(cx: &mut TestAppContext) {
    let (card, _) = card_with_events(cx);
    card.update(cx, |card, cx| card.row_hover(target(1), true, cx));
    pass(cx, OPEN_DELAY + NUDGE);
    card.update(cx, |card, cx| card.row_hover(target(1), false, cx));
    pass(cx, CLOSE_GRACE + NUDGE);

    card.update(cx, |card, cx| card.set_detail(target(1).job, detail(7), cx));

    assert_eq!(
        card.read_with(cx, |card, _| card.fetch().clone()),
        Fetch::Pending
    );
}

#[gpui::test]
fn a_card_stops_holding_room_when_no_detail_comes(cx: &mut TestAppContext) {
    let (card, _) = card_with_events(cx);
    card.update(cx, |card, cx| card.row_hover(target(1), true, cx));
    pass(cx, OPEN_DELAY + NUDGE);
    assert_eq!(
        card.read_with(cx, |card, _| card.fetch().clone()),
        Fetch::Pending
    );

    pass(cx, PENDING_FOR + NUDGE);

    assert_eq!(
        card.read_with(cx, |card, _| card.fetch().clone()),
        Fetch::Missing
    );
}

#[gpui::test]
fn a_refusal_keeps_the_last_answer_and_ends_the_wait(cx: &mut TestAppContext) {
    let (card, _) = card_with_events(cx);
    card.update(cx, |card, cx| card.row_hover(target(1), true, cx));
    pass(cx, OPEN_DELAY + NUDGE);

    card.update(cx, |card, cx| card.detail_failed(target(1).job, cx));
    assert_eq!(
        card.read_with(cx, |card, _| card.fetch().clone()),
        Fetch::Missing
    );

    card.update(cx, |card, cx| card.set_detail(target(1).job, detail(7), cx));
    card.update(cx, |card, cx| card.detail_failed(target(1).job, cx));
    assert_eq!(
        card.read_with(cx, |card, _| card.fetch().clone()),
        Fetch::Ready(detail(7))
    );
}
