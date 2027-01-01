//! The failure row's lines: its Details, its first recovery, the Continue at
//! reset switch and the Sign-in row of a signed-out failure (phase 23).

use std::collections::HashSet;
use std::path::PathBuf;

use ensemblr_client::ContinueAt;
use ensemblr_core::HarnessId;
use ensemblr_core::failure::{ContinueBy, DetailSource, FailureDetail};
use ensemblr_core::modes::SessionModes;
use ensemblr_core::permission::RefuseReason;
use ensemblr_core::timeline::{
    EntryKind, SessionNotice, SubagentOutcome, TimelineSeq, TurnFailure,
};
use ensemblr_ui::timeline::{ChoiceStyle, Entry, Failure, InCard, SLOT_ID, SubAgentResult};

use super::tests::{facts, row};
use super::{Built, Facts, ResetFacts, Row, SignInFacts, build};
use crate::ui::snapshots::chat::fixtures::{entry, idle_detail};

const RESET: TurnFailure = TurnFailure::RateLimit {
    resets_at: Some(1_792_000_100_000),
};

fn failure_row(seq: u64, failure: TurnFailure, detail: Option<FailureDetail>) -> Row {
    row(
        entry(seq, 1, EntryKind::Failure { failure, detail }),
        Vec::new(),
    )
}

fn detail() -> FailureDetail {
    FailureDetail {
        source: DetailSource::Provider,
        text: "first line\nsecond line".to_owned(),
        http_status: Some(429),
        cut: false,
    }
}

fn lines(rows: &[Row], resets: ResetFacts<'_>, open: &[u64]) -> Built {
    let detail = idle_detail();
    let ignored: HashSet<PathBuf> = HashSet::new();
    let flipped: HashSet<TimelineSeq> = open.iter().copied().map(TimelineSeq).collect();
    build(
        rows,
        &Facts {
            resets,
            flipped: &flipped,
            agent: Some(HarnessId::ClaudeCode),
            ..facts(&detail, &ignored)
        },
    )
}

fn failure_of(built: &Built, index: usize) -> Failure {
    let Entry::Failure(failure) = &built.lines[index].entry else {
        panic!("line {index} isn't a failure");
    };
    failure.clone()
}

#[test]
fn a_failure_with_a_detail_offers_it_closed_and_open_on_demand() {
    let rows = [failure_row(2, RESET, Some(detail()))];
    let closed = failure_of(&lines(&rows, ResetFacts::default(), &[]), 0);
    let shut = closed.detail.expect("a detail");
    assert!(!shut.open);
    assert_eq!(shut.text, ["first line", "second line"]);
    assert_eq!(shut.status.as_deref(), Some("HTTP 429"));
    let opened = failure_of(&lines(&rows, ResetFacts::default(), &[2]), 0);
    assert!(opened.detail.expect("a detail").open);
}

/// A Subagent's card at `seq`, which ended as `outcome` saying `said`.
fn subagent_row(seq: u64, outcome: SubagentOutcome, said: &str) -> Row {
    let call = format!("call-{seq}");
    row(
        entry(
            seq,
            1,
            EntryKind::SubagentStarted {
                call: call.clone(),
                description: "Check the totals".to_owned(),
            },
        ),
        vec![entry(
            seq + 1,
            1,
            EntryKind::SubagentEnded {
                call,
                outcome,
                summary: said.to_owned(),
            },
        )],
    )
}

#[test]
fn an_opened_failed_subagent_shows_the_failure_row_in_the_block_of_its_neighbours() {
    let rows = [
        subagent_row(2, SubagentOutcome::Completed, "Fine."),
        subagent_row(4, SubagentOutcome::Failed, "API Error: 500"),
        subagent_row(6, SubagentOutcome::Completed, "Fine."),
    ];
    let failure = |open: &[u64]| {
        let built = lines(&rows, ResetFacts::default(), open);
        assert_eq!(built.lines.len(), 4);
        let line = built.lines[2].clone();
        assert_eq!(line.in_card, InCard::Last { stacked: true });
        let Entry::SubAgentResult(SubAgentResult::Failed(failure)) = line.entry else {
            panic!("{line:?}");
        };
        *failure
    };

    let closed = failure(&[4]);
    assert_eq!(closed.title, "Claude Code stopped with an error.");
    assert!(closed.next.is_some());
    assert_eq!(closed.recoveries, []);
    let detail = closed.detail.unwrap();
    assert_eq!(detail.text, ["API Error: 500"]);
    assert!(!detail.open);
    // Its Details fold by the entry that ended it, so the card stays open.
    assert!(failure(&[4, 5]).detail.unwrap().open);
}

#[test]
fn a_signed_out_pi_gets_its_command() {
    let rows = [failure_row(2, TurnFailure::NotSignedIn, None)];
    let detail = idle_detail();
    let ignored: HashSet<PathBuf> = HashSet::new();
    let built = build(
        &rows,
        &Facts {
            agent: Some(HarnessId::Pi),
            ..facts(&detail, &ignored)
        },
    );

    assert_eq!(failure_of(&built, 0).command.as_deref(), Some("pi"));
}

#[test]
fn a_failure_without_a_detail_has_no_disclosure() {
    let rows = [failure_row(2, TurnFailure::Other, None)];
    assert!(
        failure_of(&lines(&rows, ResetFacts::default(), &[]), 0)
            .detail
            .is_none()
    );
}

#[test]
fn the_first_recovery_is_primary_and_the_rest_outline() {
    let rows = [failure_row(2, TurnFailure::Crash { exit: Some(1) }, None)];
    let resets = latest(2);
    let failure = failure_of(&lines(&rows, resets, &[]), 0);
    let styles: Vec<ChoiceStyle> = failure.recoveries.iter().map(|r| r.style).collect();
    assert_eq!(styles, [ChoiceStyle::Primary, ChoiceStyle::Outline]);
}

#[test]
fn only_the_newest_rate_limit_with_a_known_reset_has_the_switch() {
    let rows = [failure_row(2, RESET, None), failure_row(4, RESET, None)];
    let resets = latest(4);
    let built = lines(&rows, resets, &[]);
    assert!(failure_of(&built, 0).switch.is_none());
    let newest = failure_of(&built, 1);
    let switch = newest.switch.expect("a switch");
    assert!(!switch.on);
    assert_eq!(newest.armed, None);
}

#[test]
fn the_newest_rate_limit_whose_reset_passed_says_so_and_keeps_its_switch() {
    let rows = [failure_row(
        4,
        TurnFailure::RateLimit { resets_at: Some(1) },
        None,
    )];
    let detail = idle_detail();
    let ignored: HashSet<PathBuf> = HashSet::new();
    let flipped: HashSet<TimelineSeq> = HashSet::new();
    let built = build(
        &rows,
        &Facts {
            now: 1_000,
            resets: latest(4),
            flipped: &flipped,
            agent: Some(HarnessId::ClaudeCode),
            ..facts(&detail, &ignored)
        },
    );
    let newest = failure_of(&built, 0);
    assert!(newest.next.is_some_and(|next| next.contains("reset at")));
    assert_eq!(newest.resets_at, None);
    assert!(newest.switch.is_some());
}

#[test]
fn an_armed_continue_turns_the_switch_on_and_says_who_armed_it() {
    let rows = [failure_row(2, RESET, None)];
    for (by, prefix) in [
        (ContinueBy::User, "continues at "),
        (ContinueBy::Afk, "AFK continues at "),
    ] {
        let resets = ResetFacts {
            armed: Some(ContinueAt {
                at: 1_792_000_130_000,
                by,
            }),
            refused: Some("Nothing waits for a reset."),
            ..latest(2)
        };
        let failure = failure_of(&lines(&rows, resets, &[]), 0);
        let switch = failure.switch.expect("a switch");
        assert!(switch.on);
        assert_eq!(
            switch.refused.as_deref(),
            Some("Nothing waits for a reset.")
        );
        assert!(failure.armed.expect("a line").starts_with(prefix));
    }
}

#[test]
fn a_rate_limit_without_a_reset_has_no_switch() {
    let rows = [failure_row(
        2,
        TurnFailure::RateLimit { resets_at: None },
        None,
    )];
    let resets = latest(2);
    assert!(failure_of(&lines(&rows, resets, &[]), 0).switch.is_none());
}

/// Facts whose newest failure is the row `seq`.
fn latest(seq: u64) -> ResetFacts<'static> {
    ResetFacts {
        latest_failure: Some(TimelineSeq(seq)),
        ..ResetFacts::default()
    }
}

#[test]
fn only_the_newest_failure_has_a_primary_button() {
    let rows = [
        failure_row(2, TurnFailure::Other, None),
        failure_row(4, TurnFailure::Other, None),
    ];
    let built = lines(&rows, latest(4), &[]);
    assert_eq!(
        failure_of(&built, 0).recoveries[0].style,
        ChoiceStyle::Outline
    );
    assert_eq!(
        failure_of(&built, 1).recoveries[0].style,
        ChoiceStyle::Primary
    );
}

#[test]
fn an_older_rate_limit_drops_its_countdown_and_an_armed_continue_is_secondary() {
    let rows = [failure_row(2, RESET, None), failure_row(4, RESET, None)];
    let resets = ResetFacts {
        armed: Some(ContinueAt {
            at: 1_792_000_130_000,
            by: ContinueBy::User,
        }),
        ..latest(4)
    };
    let built = lines(&rows, resets, &[]);
    assert_eq!(failure_of(&built, 0).resets_at, None);
    let newest = failure_of(&built, 1);
    assert!(newest.resets_at.is_some());
    assert_eq!(newest.recoveries[0].label, "Continue now");
    assert_eq!(newest.recoveries[0].style, ChoiceStyle::Outline);
}

#[test]
fn a_signed_out_row_signs_in_in_place_and_retry_waits_for_the_run() {
    let rows = [failure_row(2, TurnFailure::NotSignedIn, None)];
    let running = ResetFacts {
        sign_in: Some(SignInFacts {
            running: true,
            signed_in: false,
        }),
        ..latest(2)
    };
    let failure = failure_of(&lines(&rows, running, &[]), 0);
    assert!(failure.command.is_none());
    assert_eq!(failure.next.as_deref(), Some("Sign in, then retry."));
    assert_eq!(failure.recoveries[0].id, SLOT_ID);
    let retry = &failure.recoveries[1];
    assert!(retry.disabled);
    assert_eq!(retry.style, ChoiceStyle::Outline);

    let done = ResetFacts {
        sign_in: Some(SignInFacts {
            running: false,
            signed_in: true,
        }),
        ..latest(2)
    };
    let failure = failure_of(&lines(&rows, done, &[]), 0);
    assert!(!failure.recoveries[1].disabled);
    assert_eq!(failure.recoveries[1].style, ChoiceStyle::Primary);
}

/// The refused-action row a test reads: the entry at `seq` the daemon
/// refused for `reason`, as the timeline folds it.
fn refused_row(seq: u64, reason: RefuseReason) -> Row {
    row(
        entry(
            seq,
            1,
            EntryKind::ToolRefused {
                request: "r1".to_owned(),
                tool: "Bash".to_owned(),
                reason,
            },
        ),
        Vec::new(),
    )
}

#[test]
fn a_refused_tool_names_its_rule_and_offers_turn_off_only_while_the_mode_is_on() {
    let rows = [refused_row(2, RefuseReason::PlanMode)];
    let on = ResetFacts {
        modes: Some(SessionModes {
            plan: true,
            afk: false,
        }),
        ..ResetFacts::default()
    };
    let failure = failure_of(&lines(&rows, on, &[]), 0);
    assert_eq!(
        failure.detail.expect("a rule").text,
        ["Rule: Plan Mode was on for this Session"]
    );
    assert_eq!(failure.recoveries[0].id, "turn-off-plan-mode");
    let off = ResetFacts {
        modes: Some(SessionModes::default()),
        ..ResetFacts::default()
    };
    assert_eq!(failure_of(&lines(&rows, off, &[]), 0).recoveries, []);
}

#[test]
fn a_notice_carries_its_detail_and_a_down_connector_offers_its_panel() {
    let notice = |seq, notice| {
        row(
            entry(
                seq,
                1,
                EntryKind::Notice {
                    notice,
                    detail: Some(detail()),
                },
            ),
            Vec::new(),
        )
    };
    let rows = [
        notice(2, SessionNotice::CompactionFailed),
        notice(
            4,
            SessionNotice::ConnectorDown {
                name: "linear".to_owned(),
                trouble: ensemblr_core::failure::ConnectorTrouble::Failed,
            },
        ),
    ];
    let built = lines(&rows, ResetFacts::default(), &[]);
    let [Entry::Notice(compaction), Entry::Notice(connector)] =
        [&built.lines[0].entry, &built.lines[1].entry]
    else {
        panic!("two notices");
    };
    assert!(compaction.detail.is_some());
    assert_eq!(compaction.action, None);
    assert_eq!(connector.action.as_deref(), Some("Open Connectors"));
}

/// A failed echo of `id` with `reason`.
fn failed_echo(id: u64, reason: &str) -> Row {
    Row::Pending {
        id,
        message: ensemblr_core::message::Message {
            text: "again".to_owned(),
            tokens: Vec::new(),
            tray: Vec::new(),
        },
        state: crate::model::chat::echo::EchoState::Failed(reason.to_owned()),
    }
}

#[test]
fn a_start_block_marks_only_the_newest_failed_echo_not_sent_yet() {
    use ensemblr_ui::timeline::PromptState;
    let rows = [failed_echo(1, "Plan Mode"), failed_echo(2, "no start")];
    let built = lines(
        &rows,
        ResetFacts {
            start_blocked: true,
            ..ResetFacts::default()
        },
        &[],
    );
    let states: Vec<PromptState> = built
        .lines
        .iter()
        .map(|line| match &line.entry {
            Entry::Prompt(prompt) => prompt.state.clone(),
            _ => unreachable!(),
        })
        .collect();
    assert!(matches!(states[0], PromptState::Refused { .. }));
    assert!(matches!(states[1], PromptState::Unsent { .. }));
}
