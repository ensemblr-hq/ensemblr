//! The ledger on a fake clock (phase 12's §8 test 3, the daemon's half):
//! the lifetime and per-minute counts, the minute rolling over, a refund,
//! two reservations racing for the last slot, the slots held, and a
//! restart keeping the lifetime count.

use std::sync::{Arc, Barrier};

use ensemblr_control::envelope::Code;
use ensemblr_control::guardrails::{Spend, WINDOW_MS};
use ensemblr_core::config::control::ControlConfig;
use ensemblr_policy::Spelling;

use super::{Ask, refund, reserve, reset_lifetime_at, settle, settle_with};
use crate::control::ops::workspace::tests::open_harnessless as open;
use crate::shared::Shared;
use crate::state::lock;

const T0: i64 = 1_800_000_000_000;

/// What the services see a tree hold.
const NONE: &dyn Fn() -> usize = &|| 0;
const ONE: &dyn Fn() -> usize = &|| 1;
const SIX: &dyn Fn() -> usize = &|| 6;

/// `app.agentControl` with 0.2's lifetime cap of 20 spawns a tree, which
/// a user sets in config.json; the default has none (ADR 0157).
fn capped() -> ControlConfig {
    ControlConfig {
        spawns_per_tree: 20,
        ..ControlConfig::default()
    }
}

fn ask(spend: Spend, key: &str) -> Ask<'_> {
    Ask {
        spend,
        key,
        depth: 0,
        observed: NONE,
        spelling: Spelling::Mcp,
    }
}

fn code(shared: &Shared, ask: Ask<'_>, now: i64) -> Result<super::Reservation, Option<Code>> {
    reserve(shared, ask, &capped(), now).map_err(|envelope| Some(envelope.code))
}

#[tokio::test]
async fn spawns_count_for_good_and_per_minute_and_the_minute_rolls_over() {
    let temp = tempfile::tempdir().unwrap();
    let shared = open(temp.path());
    let tree = ask(Spend::Spawn, "root-a");
    for n in 0..10 {
        settle(&shared, code(&shared, tree, T0 + n).unwrap());
    }
    assert_eq!(
        code(&shared, tree, T0 + 10).err(),
        Some(Some(Code::DeniedRate))
    );
    let later = T0 + WINDOW_MS + 10;
    for n in 0..10 {
        settle(&shared, code(&shared, tree, later + n).unwrap());
    }
    let much_later = later + 2 * WINDOW_MS;
    assert_eq!(
        code(&shared, tree, much_later).err(),
        Some(Some(Code::DeniedQuota)),
        "the 21st in the tree's lifetime"
    );
    assert!(code(&shared, ask(Spend::Spawn, "root-b"), much_later).is_ok());
    shared.close();
}

#[tokio::test]
async fn a_failed_creation_refunds_and_a_settled_one_stays_spent() {
    let temp = tempfile::tempdir().unwrap();
    let shared = open(temp.path());
    let tree = ask(Spend::Spawn, "root");
    for n in 0..19 {
        settle(&shared, code(&shared, tree, T0 + n * WINDOW_MS).unwrap());
    }
    let last = code(&shared, tree, T0 + 40 * WINDOW_MS).unwrap();
    assert!(code(&shared, tree, T0 + 41 * WINDOW_MS).is_err());
    refund(&shared, last);
    let again = code(&shared, tree, T0 + 42 * WINDOW_MS).unwrap();
    settle(&shared, again);
    assert_eq!(
        code(&shared, tree, T0 + 43 * WINDOW_MS).err(),
        Some(Some(Code::DeniedQuota)),
        "closing a child gives nothing back: only a refund does"
    );
    shared.close();
}

#[tokio::test]
async fn two_reservations_racing_for_the_last_slot_take_it_once() {
    let temp = tempfile::tempdir().unwrap();
    let shared = open(temp.path());
    for n in 0..19 {
        settle(
            &shared,
            code(&shared, ask(Spend::Spawn, "root"), T0 + n * WINDOW_MS).unwrap(),
        );
    }
    let start = Arc::new(Barrier::new(2));
    let racers: Vec<_> = (0..2)
        .map(|_| {
            let (shared, start) = (Arc::clone(&shared), Arc::clone(&start));
            std::thread::spawn(move || {
                start.wait();
                code(&shared, ask(Spend::Spawn, "root"), T0 + 30 * WINDOW_MS).is_ok()
            })
        })
        .collect();
    let won: Vec<bool> = racers
        .into_iter()
        .map(|racer| racer.join().unwrap())
        .collect();
    assert_eq!(won.iter().filter(|won| **won).count(), 1, "{won:?}");
    shared.close();
}

#[tokio::test]
async fn a_slot_is_held_until_it_settles_and_the_ninth_terminal_is_refused() {
    let temp = tempfile::tempdir().unwrap();
    let shared = open(temp.path());
    let terminals = |observed: &'static dyn Fn() -> usize| Ask {
        observed,
        ..ask(Spend::Terminal, "ws:x:run")
    };
    // Eight starts in flight, minutes apart so the rate never bites.
    let mut flying: Vec<_> = (0..8)
        .map(|n| code(&shared, terminals(NONE), T0 + n * WINDOW_MS).unwrap())
        .collect();
    assert_eq!(
        code(&shared, terminals(NONE), T0 + 9 * WINDOW_MS).err(),
        Some(Some(Code::DeniedQuota))
    );
    // One lands: the service sees it open now instead.
    settle(&shared, flying.remove(0));
    assert_eq!(
        code(&shared, terminals(ONE), T0 + 10 * WINDOW_MS).err(),
        Some(Some(Code::DeniedQuota))
    );
    // The user closes it: the slot is free again.
    assert!(code(&shared, terminals(NONE), T0 + 11 * WINDOW_MS).is_ok());
    for reservation in flying {
        refund(&shared, reservation);
    }
    let queue = Ask {
        observed: SIX,
        ..ask(Spend::Queue, "root")
    };
    assert_eq!(
        code(&shared, queue, T0).err(),
        Some(Some(Code::DeniedQuota))
    );
    let messages = ask(Spend::ConciergeMessage, "session");
    for n in 0..3 {
        settle(&shared, code(&shared, messages, T0 + n).unwrap());
    }
    assert_eq!(
        code(&shared, messages, T0 + 3).err(),
        Some(Some(Code::DeniedRate))
    );
    shared.close();
}

#[tokio::test]
async fn a_restart_keeps_the_lifetime_count_and_forgets_the_minute() {
    let temp = tempfile::tempdir().unwrap();
    let shared = open(temp.path());
    for n in 0..20 {
        settle(
            &shared,
            code(&shared, ask(Spend::Spawn, "root"), T0 + n * WINDOW_MS).unwrap(),
        );
    }
    for n in 0..10 {
        settle(
            &shared,
            code(&shared, ask(Spend::Terminal, "ws:x:run"), T0 + n).unwrap(),
        );
    }
    shared.close();
    drop(shared);

    let shared = open(temp.path());
    assert_eq!(
        code(&shared, ask(Spend::Spawn, "root"), T0 + 99 * WINDOW_MS).err(),
        Some(Some(Code::DeniedQuota))
    );
    assert!(
        code(
            &shared,
            ask(Spend::Terminal, "ws:x:run"),
            T0 + 2 * WINDOW_MS
        )
        .is_ok()
    );
    shared.close();
}

#[tokio::test]
async fn what_the_services_hold_is_counted_under_the_ledgers_lock() {
    let temp = tempfile::tempdir().unwrap();
    let shared = open(temp.path());
    let ledger = &shared.control.policy.ledger;
    // A reservation that settles while the count is taken would be missed
    // by both: the count waits for the lock instead.
    let observe = || {
        assert!(ledger.held.try_lock().is_err(), "counted outside the lock");
        0
    };
    let queue = Ask {
        observed: &observe,
        ..ask(Spend::Queue, "root")
    };

    let reservation = code(&shared, queue, T0).unwrap();

    refund(&shared, reservation);
    shared.close();
}

#[tokio::test]
async fn a_settle_publishes_what_replaces_the_reservation_under_the_ledgers_lock() {
    let temp = tempfile::tempdir().unwrap();
    let shared = open(temp.path());
    let ledger = &shared.control.policy.ledger;
    let queue = ask(Spend::Queue, "root");
    let reservation = code(&shared, queue, T0).unwrap();

    // A reserve between the job's publishing and the settle would count it
    // twice: the publish runs while the ledger is locked.
    let locked = settle_with(&shared, reservation, || {
        Ok::<_, ()>(ledger.held.try_lock().is_err())
    });

    assert_eq!(locked.ok(), Some(true), "published outside the lock");
    assert!(
        lock(&ledger.held).is_empty(),
        "the reservation is still held"
    );
    // One that fails to publish settles nothing: the call refunds it.
    let reservation = code(&shared, queue, T0 + 1).unwrap();
    let failed = settle_with(&shared, reservation, || Err::<(), _>(()));
    let Err(((), kept)) = failed else {
        panic!("a failed publish settled");
    };
    assert!(!lock(&ledger.held).is_empty(), "a failed publish unheld");
    refund(&shared, kept);
    shared.close();
}

#[tokio::test]
async fn a_reset_gives_a_session_its_message_budget_back_and_keeps_the_minutes_rows() {
    let temp = tempfile::tempdir().unwrap();
    let shared = open(temp.path());
    let messages = ask(Spend::ConciergeMessage, "session");
    for round in 0..4 {
        for n in 0..3 {
            let at = T0 + round * 2 * WINDOW_MS + n;
            if round * 3 + n >= 10 {
                break;
            }
            settle(&shared, code(&shared, messages, at).unwrap());
        }
    }
    let spent = T0 + 8 * WINDOW_MS;
    assert_eq!(
        code(&shared, messages, spent).err(),
        Some(Some(Code::DeniedQuota))
    );
    reset_lifetime_at(&shared, Spend::ConciergeMessage, "session", spent);
    let reservation = code(&shared, messages, spent).unwrap();
    settle(&shared, reservation);
    shared.close();
}

#[tokio::test]
async fn a_reset_ignores_the_rows_before_it_even_when_they_are_recent() {
    let temp = tempfile::tempdir().unwrap();
    let shared = open(temp.path());
    let limits = ControlConfig {
        concierge_messages_per_session: 1,
        ..capped()
    };
    let messages = ask(Spend::ConciergeMessage, "session");
    settle(&shared, reserve(&shared, messages, &limits, T0).unwrap());
    assert_eq!(
        reserve(&shared, messages, &limits, T0 + 5_000)
            .err()
            .map(|envelope| envelope.code),
        Some(Code::DeniedQuota)
    );
    reset_lifetime_at(&shared, Spend::ConciergeMessage, "session", T0 + 10_000);
    let after_window = T0 + WINDOW_MS + 15_000;
    let reply = reserve(&shared, messages, &limits, after_window).unwrap();
    settle(&shared, reply);
    assert_eq!(
        reserve(&shared, messages, &limits, after_window + 1)
            .err()
            .map(|envelope| envelope.code),
        Some(Code::DeniedQuota),
        "the reply spent the new budget"
    );
    shared.close();
}

#[tokio::test]
async fn a_late_refund_cannot_erase_a_reset_marker_that_took_its_row_id() {
    let temp = tempfile::tempdir().unwrap();
    let shared = open(temp.path());
    let limits = ControlConfig {
        concierge_messages_per_session: 1,
        ..capped()
    };
    let queue = ask(Spend::Queue, "root");
    let first = code(&shared, queue, T0).unwrap();
    let second = code(&shared, queue, T0 + 1).unwrap();
    let messages = ask(Spend::ConciergeMessage, "session");
    let later = T0 + 2 * WINDOW_MS;
    settle(&shared, reserve(&shared, messages, &limits, later).unwrap());
    reset_lifetime_at(&shared, Spend::ConciergeMessage, "session", later + 1);

    settle(&shared, first);
    refund(&shared, second);

    let capped = ControlConfig {
        concierge_messages_per_session: 3,
        ..capped()
    };
    let rows = |at: i64| reserve(&shared, messages, &capped, at).map_err(|envelope| envelope.code);
    settle(
        &shared,
        rows(later + 2).expect("the reset kept the budget open"),
    );
    settle(
        &shared,
        rows(later + 3).expect("the second row of the minute"),
    );
    assert_eq!(
        rows(later + 4).err(),
        Some(Code::DeniedRate),
        "the minute's rows survive the reset: the message, then two more"
    );
    shared.close();
}

#[tokio::test]
async fn late_refund_preserves_same_key_terminal_and_queue_spends() {
    for spend in [Spend::Terminal, Spend::Queue] {
        let temp = tempfile::tempdir().unwrap();
        let shared = open(temp.path());
        let budget = ask(spend, "same-key");
        let old = code(&shared, budget, T0).unwrap();
        let later = T0 + WINDOW_MS;
        let replacement = code(&shared, budget, later).unwrap();
        settle(&shared, replacement);
        refund(&shared, old);
        let counts = shared
            .state
            .store()
            .read(|sql| super::counts(sql, spend, "same-key", later))
            .unwrap();
        assert_eq!(counts, (1, 1), "late refund erased {spend:?}");
        assert!(lock(&shared.control.policy.ledger.held).is_empty());
        shared.close();
    }
}

#[tokio::test]
async fn ids_increase_across_reset_refund_and_reopen() {
    let temp = tempfile::tempdir().unwrap();
    let shared = open(temp.path());
    let budget = ask(Spend::Terminal, "root");
    let first = code(&shared, budget, T0).unwrap();
    let first_id = first.row;
    refund(&shared, first);
    reset_lifetime_at(&shared, Spend::Terminal, "root", T0);
    reset_lifetime_at(&shared, Spend::Terminal, "root", T0 + WINDOW_MS);
    let marker: i64 = shared
        .state
        .store()
        .read(|sql| Ok(sql.query_row("SELECT MAX(id) FROM control_ledger", [], |row| row.get(0))?))
        .unwrap();
    assert!(marker > first_id + 1);
    let second = code(&shared, budget, T0 + WINDOW_MS).unwrap();
    assert!(second.row > marker);
    let second_id = second.row;
    refund(&shared, second);
    shared.close();
    drop(shared);
    let shared = open(temp.path());
    let third = code(&shared, budget, T0 + 2 * WINDOW_MS).unwrap();
    assert!(third.row > second_id);
    refund(&shared, third);
    shared.close();
}

#[tokio::test]
async fn failed_allocation_rolls_back() {
    for saved in ["malformed", "9223372036854775807"] {
        let temp = tempfile::tempdir().unwrap();
        let shared = open(temp.path());
        let budget = ask(Spend::Queue, "root");
        settle(&shared, code(&shared, budget, T0).unwrap());
        shared
            .state
            .store()
            .local(|sql| crate::store::put_local_setting(sql, super::LAST_ID, Some(saved)))
            .unwrap();
        assert_eq!(
            code(&shared, budget, T0 + WINDOW_MS).err(),
            Some(Some(Code::Internal))
        );
        let counts = shared
            .state
            .store()
            .read(|sql| super::counts(sql, Spend::Queue, "root", T0))
            .unwrap();
        assert_eq!(counts, (1, 1));
        assert!(lock(&shared.control.policy.ledger.held).is_empty());
        let setting = shared
            .state
            .store()
            .read(|sql| crate::store::local_setting(sql, super::LAST_ID))
            .unwrap();
        assert_eq!(setting.as_deref(), Some(saved));
        shared.close();
    }
}

#[tokio::test]
async fn table_maximum_and_insert_failure_preserve_high_water() {
    let temp = tempfile::tempdir().unwrap();
    let shared = open(temp.path());
    shared
        .state
        .store()
        .local(|sql| {
            sql.execute(
                "INSERT INTO control_ledger VALUES (500, 'terminal', 'old', ?1)",
                [T0],
            )?;
            Ok(())
        })
        .unwrap();
    let budget = ask(Spend::Terminal, "root");
    let reservation = code(&shared, budget, T0 + WINDOW_MS).unwrap();
    assert_eq!(reservation.row, 501);
    refund(&shared, reservation);
    let failed = shared.state.store().local(|sql| {
        let row = super::allocate(sql)?;
        super::insert(sql, row, "terminal", "root", T0)?;
        super::insert(sql, row, "terminal", "root", T0)
    });
    assert!(failed.is_err());
    let reservation = code(&shared, budget, T0 + WINDOW_MS).unwrap();
    assert_eq!(reservation.row, 502);
    refund(&shared, reservation);
    shared.close();
}
