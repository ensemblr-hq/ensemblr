//! The guardrails' pure core (phase 12's §8 test 3): each budget's limit
//! from `app.agentControl`'s defaults, the depth for every spawn op, and
//! which code a refusal carries. The ledger's own half (the minute rolling
//! over, a refund, two reservations racing, a restart) is the daemon's,
//! in `control::ledger`'s tests.

use ensemblr_control::Op;
use ensemblr_control::envelope::Code;
use ensemblr_control::guardrails::{Counts, Spend, check};
use ensemblr_core::config::control::ControlConfig;
use ensemblr_policy::Spelling;

fn code(spend: Spend, counts: Counts, depth: u8) -> Option<Code> {
    check(
        spend,
        &counts,
        depth,
        &ControlConfig::default(),
        Spelling::Mcp,
    )
    .err()
    .map(|envelope| envelope.code)
}

const fn spent(lifetime: u32, last_minute: u32, held: u32) -> Counts {
    Counts {
        lifetime,
        last_minute,
        held,
    }
}

#[test]
fn a_tree_spawns_without_a_lifetime_cap_but_the_eleventh_in_a_minute_is_refused() {
    assert_eq!(code(Spend::Spawn, spent(19, 9, 0), 0), None);
    assert_eq!(code(Spend::Spawn, spent(1_000, 0, 0), 0), None);
    assert_eq!(
        code(Spend::Spawn, spent(10, 10, 0), 0),
        Some(Code::DeniedRate)
    );
}

#[test]
fn a_lifetime_cap_set_in_config_refuses_the_spawn_past_it() {
    let capped = ControlConfig {
        spawns_per_tree: 20,
        ..ControlConfig::default()
    };
    let refused = |lifetime| {
        check(
            Spend::Spawn,
            &spent(lifetime, 0, 0),
            0,
            &capped,
            Spelling::Mcp,
        )
        .err()
        .map(|envelope| envelope.code)
    };
    assert_eq!(refused(19), None);
    assert_eq!(refused(20), Some(Code::DeniedQuota));
}

#[test]
fn a_spawn_at_the_deepest_level_is_refused_by_every_spawn_op() {
    let spawns: Vec<_> = Op::ALL
        .into_iter()
        .filter(|op| Spend::of(*op) == Some(Spend::Spawn))
        .collect();
    assert_eq!(spawns.len(), 5);
    for op in spawns {
        let Some(spend) = Spend::of(op) else {
            panic!("{op:?} spends");
        };
        assert_eq!(
            code(spend, Counts::default(), 2),
            Some(Code::DeniedQuota),
            "{op:?}"
        );
        assert_eq!(code(spend, Counts::default(), 1), None, "{op:?}");
    }
    let shallow = ControlConfig {
        max_depth: 1,
        ..ControlConfig::default()
    };
    let refused = check(
        Spend::Spawn,
        &Counts::default(),
        1,
        &shallow,
        Spelling::Bare,
    );
    assert!(
        refused.is_err_and(|envelope| envelope.code == Code::DeniedQuota),
        "a manager can't spawn when the tree is one level deep"
    );
}

#[test]
fn the_ninth_open_terminal_and_the_eleventh_start_in_a_minute_are_refused() {
    assert_eq!(code(Spend::Terminal, spent(0, 9, 7), 1), None);
    assert_eq!(
        code(Spend::Terminal, spent(0, 0, 8), 0),
        Some(Code::DeniedQuota)
    );
    assert_eq!(
        code(Spend::Terminal, spent(0, 10, 0), 0),
        Some(Code::DeniedRate)
    );
    assert_eq!(
        code(Spend::Terminal, spent(500, 0, 0), 0),
        None,
        "terminals have no lifetime count"
    );
}

#[test]
fn the_seventh_unfinished_job_and_the_twenty_first_enqueue_are_refused() {
    assert_eq!(
        code(Spend::Queue, spent(0, 19, 5), 2),
        None,
        "open at every depth"
    );
    assert_eq!(
        code(Spend::Queue, spent(0, 0, 6), 0),
        Some(Code::DeniedQuota)
    );
    assert_eq!(
        code(Spend::Queue, spent(0, 20, 0), 0),
        Some(Code::DeniedRate)
    );
}

#[test]
fn the_eleventh_message_to_the_concierge_and_the_fourth_in_a_minute_are_refused() {
    assert_eq!(code(Spend::ConciergeMessage, spent(9, 2, 0), 1), None);
    assert_eq!(
        code(Spend::ConciergeMessage, spent(10, 0, 0), 0),
        Some(Code::DeniedQuota)
    );
    assert_eq!(
        code(Spend::ConciergeMessage, spent(3, 3, 0), 0),
        Some(Code::DeniedRate)
    );
}

#[test]
fn a_refusal_names_the_way_out_as_the_caller_spells_it() {
    let refused = check(
        Spend::Terminal,
        &spent(0, 0, 8),
        0,
        &ControlConfig::default(),
        Spelling::Bare,
    );
    let Err(envelope) = refused else {
        panic!("refused");
    };
    assert!(
        envelope.error.contains("`ensemblr_stop_terminal`"),
        "{}",
        envelope.error
    );
}

#[test]
fn each_budget_is_spent_by_its_ops_and_counted_its_way() {
    assert_eq!(Spend::of(Op::StartTerminal), Some(Spend::Terminal));
    assert_eq!(Spend::of(Op::RunQueued), Some(Spend::Queue));
    assert_eq!(
        Spend::of(Op::MessageConcierge),
        Some(Spend::ConciergeMessage)
    );
    assert_eq!(Spend::of(Op::GetWorkspaceStatus), None);
    assert!(Spend::Spawn.lifetime() && Spend::ConciergeMessage.lifetime());
    assert!(!Spend::Terminal.lifetime() && !Spend::Queue.lifetime());
    assert!(Spend::Terminal.holds() && Spend::Queue.holds() && !Spend::Spawn.holds());
}
