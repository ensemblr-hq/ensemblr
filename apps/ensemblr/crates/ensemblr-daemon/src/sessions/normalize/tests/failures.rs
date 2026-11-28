//! How a turn ends: each failure's code, the cut an interrupt leaves, a
//! limit that reads as an answer, and the usage and offers along the way.

use ensemblr_core::timeline::{EntryKind, SessionNotice, TurnFailure};
use ensemblr_harness::build::{self, Ending};
use ensemblr_harness::{AssistantError, ContentBlock, Event, Init, McpServer, SystemMessage};
use ensemblr_protocol::{ContextUsage, McpServerInfo, SessionState};
use serde_json::{Map, json};

use super::{
    SESSION, assistant, block_start, entry, failing, message_start, result, run, text_delta,
    tool_result, tool_use,
};
use crate::sessions::normalize::{Change, Normalizer};

/// The changes a turn that writes nothing but `events` ends with.
fn ending(events: Vec<Event>) -> Vec<Change> {
    run(&mut Normalizer::default(), events)
}

fn failed(failure: TurnFailure) -> [Change; 2] {
    [
        entry(
            EntryKind::Failure {
                failure,
                detail: None,
            },
            None,
            None,
        ),
        Change::State(SessionState::Failed { failure }),
    ]
}

#[test]
fn each_answer_a_harness_writes_in_place_of_the_models_fails_with_its_code() {
    let cases = [
        (
            AssistantError::AuthenticationFailed,
            TurnFailure::NotSignedIn,
        ),
        (AssistantError::BillingError, TurnFailure::Billing),
        (AssistantError::Disconnected, TurnFailure::Disconnected),
        (AssistantError::Overloaded, TurnFailure::Other),
        (
            AssistantError::Other("something_new".to_owned()),
            TurnFailure::Other,
        ),
    ];

    for (error, failure) in cases {
        let changes = ending(vec![failing(error, "API Error: no"), result(false)]);
        assert_eq!(changes, failed(failure), "{failure:?}");
    }
}

#[test]
fn a_refusal_fails_the_turn_and_keeps_what_the_model_said() {
    let Event::Assistant(mut refused) = assistant(vec![ContentBlock::text("I can't.")], None)
    else {
        unreachable!()
    };
    refused.message.stop_reason = Some("refusal".to_owned());

    let changes = ending(vec![Event::Assistant(refused), result(true)]);

    let said = EntryKind::Text {
        text: "I can't.".to_owned(),
        incomplete: false,
    };
    assert_eq!(changes[0], entry(said, None, None));
    assert_eq!(changes[1..], failed(TurnFailure::Refusal));
}

#[test]
fn a_result_that_ends_in_an_error_and_says_no_more_fails_as_other() {
    // Pi's refused prompt: an untaken replay, then a failed result.
    let changes = ending(vec![
        build::untaken_replay(SESSION, "hi"),
        build::result(
            SESSION,
            Ending {
                completed: false,
                error: Some("Pi couldn't start the turn: No API key found".to_owned()),
                text: None,
                duration_ms: 0,
                model: "mistral-large",
                window: None,
            },
        ),
    ]);

    assert_eq!(changes, failed(TurnFailure::Other));
}

#[test]
fn a_limit_after_the_main_thread_worked_reads_as_an_answer() {
    let limit = "You've hit your limit · resets 5pm";

    let changes = ending(vec![
        assistant(vec![tool_use("call-1", "Read", json!({}))], None),
        tool_result("call-1", json!("pub fn parse() {}"), None, None),
        failing(AssistantError::RateLimit, limit),
        result(false),
    ]);

    let answer = EntryKind::Text {
        text: limit.to_owned(),
        incomplete: false,
    };
    assert_eq!(changes[2], entry(answer, None, None));
    assert_eq!(changes[3..], [Change::State(SessionState::Idle)]);
}

#[test]
fn a_subagents_limit_stays_in_its_own_entries() {
    let Event::Assistant(mut limited) = assistant(
        vec![ContentBlock::text("Rate limit reached")],
        Some("call-3"),
    ) else {
        unreachable!()
    };
    limited.error = Some(AssistantError::RateLimit);

    let changes = ending(vec![Event::Assistant(limited), result(true)]);

    let text = EntryKind::Text {
        text: "Rate limit reached".to_owned(),
        incomplete: false,
    };
    assert_eq!(
        changes,
        [
            entry(text, Some("call-3"), None),
            Change::State(SessionState::Idle)
        ]
    );
}

#[test]
fn an_interrupt_seals_the_text_being_written_as_cut_off() {
    let mut normalizer = Normalizer::default();
    run(
        &mut normalizer,
        vec![
            message_start(),
            block_start(0, ContentBlock::text("")),
            text_delta(0, "Half of "),
            text_delta(0, "it"),
        ],
    );
    normalizer.interrupting();

    let changes = run(&mut normalizer, vec![result(false)]);

    let cut = EntryKind::Text {
        text: "Half of it".to_owned(),
        incomplete: true,
    };
    let failure = TurnFailure::Interrupted;
    assert_eq!(
        changes,
        [
            entry(cut, None, Some(0)),
            entry(
                EntryKind::Failure {
                    failure,
                    detail: None,
                },
                None,
                None
            ),
            Change::State(SessionState::Idle),
        ]
    );
}

#[test]
fn a_block_a_harness_seals_after_the_interrupt_is_cut_off_too() {
    let mut normalizer = Normalizer::default();
    run(
        &mut normalizer,
        vec![
            message_start(),
            block_start(0, ContentBlock::text("")),
            text_delta(0, "Half"),
        ],
    );
    normalizer.interrupting();

    let changes = run(
        &mut normalizer,
        vec![
            assistant(vec![ContentBlock::text("Half")], None),
            result(false),
        ],
    );

    let cut = EntryKind::Text {
        text: "Half".to_owned(),
        incomplete: true,
    };
    assert_eq!(changes[0], entry(cut, None, Some(0)));
    assert_eq!(changes.len(), 3, "{changes:?}");
}

#[test]
fn a_finished_turn_leaves_nothing_cut() {
    let mut normalizer = Normalizer::default();

    let changes = run(
        &mut normalizer,
        vec![
            message_start(),
            block_start(0, ContentBlock::text("")),
            text_delta(0, "Never sealed"),
            result(true),
        ],
    );

    assert_eq!(changes.last(), Some(&Change::State(SessionState::Idle)));
    assert!(
        !changes
            .iter()
            .any(|change| matches!(change, Change::Entry { .. })),
        "{changes:?}"
    );
}

#[test]
fn the_context_reads_against_the_window_the_result_names() {
    let mut normalizer = Normalizer::default();
    let Event::Assistant(mut answer) = assistant(vec![ContentBlock::text("Done.")], None) else {
        unreachable!()
    };
    answer.message.model = "claude-haiku-4-5-20251001".to_owned();
    answer.message.extra.insert(
        "usage".to_owned(),
        json!({"input_tokens": 8, "cache_read_input_tokens": 38_738,
               "cache_creation_input_tokens": 13_998}),
    );
    let mut ended = build::result(
        SESSION,
        Ending {
            completed: true,
            error: None,
            text: None,
            duration_ms: 0,
            model: "claude-haiku-4-5-20251001",
            window: Some(180_000),
        },
    );
    if let Event::Result(result) = &mut ended {
        result.total_cost_usd = 0.083_351_2;
    }

    let changes = run(&mut normalizer, vec![Event::Assistant(answer), ended]);

    assert_eq!(
        changes[0],
        Change::Usage(ContextUsage {
            used: 52_744,
            window: 200_000
        })
    );
    assert_eq!(
        changes[2],
        Change::Usage(ContextUsage {
            used: 52_744,
            window: 180_000
        })
    );
}

#[test]
fn a_compaction_is_a_notice_and_a_new_reading() {
    let mut normalizer = Normalizer::default();
    let Event::Assistant(mut answer) = assistant(Vec::new(), None) else {
        unreachable!()
    };
    answer
        .message
        .extra
        .insert("usage".to_owned(), json!({"input_tokens": 48_396}));
    let mut extra = Map::new();
    extra.insert(
        "compact_metadata".to_owned(),
        json!({"pre_tokens": 48_396, "post_tokens": 19_848}),
    );
    let boundary = Event::System(SystemMessage {
        subtype: "compact_boundary".to_owned(),
        extra,
    });

    let changes = run(&mut normalizer, vec![Event::Assistant(answer), boundary]);

    let notice = SessionNotice::Compacted;
    assert_eq!(
        changes[1],
        entry(
            EntryKind::Notice {
                notice,
                detail: None,
            },
            None,
            None
        )
    );
    assert!(
        matches!(&changes[2], Change::Usage(context) if context.used == 19_848),
        "{changes:?}"
    );
}

#[test]
fn a_turns_init_says_what_the_harness_runs_and_loaded() {
    let init = |tools: Vec<String>, servers: Vec<McpServer>| {
        Event::Init(Init {
            session_id: SESSION.to_owned(),
            cwd: String::new(),
            model: "gpt-5.5".to_owned(),
            permission_mode: String::new(),
            claude_code_version: String::new(),
            tools,
            mcp_servers: servers,
            slash_commands: Vec::new(),
            extra: Map::new(),
        })
    };
    let linear = McpServer {
        name: "linear".to_owned(),
        status: "connected".to_owned(),
        extra: Map::new(),
    };

    let changes = ending(vec![
        // Claude Code lists its tools, so its servers too, none included.
        init(vec!["Read".to_owned()], Vec::new()),
        // Codex lists only the servers it started.
        init(Vec::new(), vec![linear]),
        // Pi says neither.
        init(Vec::new(), Vec::new()),
    ]);

    let offers: Vec<_> = changes
        .into_iter()
        .filter(|change| matches!(change, Change::Offered { .. }))
        .collect();
    let model = Some("gpt-5.5".to_owned());
    assert_eq!(
        offers,
        [
            Change::Offered {
                model: model.clone(),
                tools: Some(vec!["Read".to_owned()]),
                mcp_servers: Some(Vec::new()),
            },
            Change::Offered {
                model: model.clone(),
                tools: None,
                mcp_servers: Some(vec![McpServerInfo::named("linear", "connected")]),
            },
            Change::Offered {
                model,
                tools: None,
                mcp_servers: None,
            },
        ]
    );
}

/// Phase 11: the gate stopped the turn its plan was submitted in, which
/// ends with a notice and idles, whatever the result says.
#[test]
fn a_submitted_plans_turn_ends_with_its_notice_not_a_failure() {
    for completed in [true, false] {
        let mut normalizer = Normalizer::default();
        normalizer.plan_submitted();

        let changes = run(&mut normalizer, vec![result(completed)]);

        let notice = SessionNotice::PlanSubmitted;
        assert_eq!(
            changes,
            [
                entry(
                    EntryKind::Notice {
                        notice,
                        detail: None,
                    },
                    None,
                    None
                ),
                Change::State(SessionState::Idle),
            ],
            "{completed}"
        );
    }
}
