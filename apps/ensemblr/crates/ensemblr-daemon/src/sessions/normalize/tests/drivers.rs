//! The normalizer on what each Harness's driver makes of its recordings:
//! the events in the order, and with the numbers, that `ensemblr-claude`,
//! `ensemblr-codex` and `ensemblr-pi` read from their `tests/fixtures/`
//! (their own translator tests check the shapes; this rebuilds them with
//! the same `build` helpers, never parsing a Harness's protocol here).

use ensemblr_core::timeline::{EntryKind, SessionNotice, TurnFailure};
use ensemblr_harness::build::{self, Ending};
use ensemblr_harness::{
    ContentBlock, Delta, Event, Init, McpServer, RateLimit, SystemMessage, UserContent, UserMessage,
};
use ensemblr_protocol::{ContextUsage, LiveKind, McpServerInfo, SessionState};
use serde_json::{Map, Value, json};

use super::{
    SESSION, assistant, block_start, delta, message_start, run, text_delta, tool_result, tool_use,
};
use crate::sessions::normalize::{Change, Normalizer};

const HAIKU: &str = "claude-haiku-4-5-20251001";

/// An answer of `content` on `model` that read `used` tokens.
fn answer(model: &str, content: Vec<ContentBlock>, used: u64) -> Event {
    let Event::Assistant(mut message) = assistant(content, None) else {
        unreachable!()
    };
    message.message.model = model.to_owned();
    message
        .message
        .extra
        .insert("usage".to_owned(), json!({"input_tokens": used}));
    Event::Assistant(message)
}

fn init(model: &str, tools: &[&str], servers: &[(&str, &str)]) -> Event {
    Event::Init(Init {
        session_id: SESSION.to_owned(),
        cwd: "/home/user/tasks/fixture".to_owned(),
        model: model.to_owned(),
        permission_mode: "default".to_owned(),
        claude_code_version: String::new(),
        tools: tools.iter().map(|tool| (*tool).to_owned()).collect(),
        mcp_servers: servers
            .iter()
            .map(|(name, status)| McpServer {
                name: (*name).to_owned(),
                status: (*status).to_owned(),
                extra: Map::new(),
            })
            .collect(),
        slash_commands: Vec::new(),
        extra: Map::new(),
    })
}

fn ended(completed: bool, model: &str, window: Option<u64>, cost: f64) -> Event {
    let mut ended = build::result(
        SESSION,
        Ending {
            completed,
            error: None,
            text: None,
            duration_ms: 0,
            model,
            window,
        },
    );
    if let Event::Result(result) = &mut ended {
        result.total_cost_usd = cost;
    }
    ended
}

/// The entries' kinds, in order.
fn kinds(changes: &[Change]) -> Vec<&EntryKind> {
    changes
        .iter()
        .filter_map(|change| match change {
            Change::Entry { kind, .. } => Some(kind),
            _ => None,
        })
        .collect()
}

fn states(changes: &[Change]) -> Vec<SessionState> {
    changes
        .iter()
        .filter_map(|change| match change {
            Change::State(state) => Some(*state),
            _ => None,
        })
        .collect()
}

fn usages(changes: &[Change]) -> Vec<&Change> {
    changes
        .iter()
        .filter(|change| matches!(change, Change::Usage(_)))
        .collect()
}

/// The first turn of `ensemblr-claude`'s `session.jsonl`: one that writes
/// a file, with the account's plan reported before it.
fn claude_codes_first_turn(normalizer: &mut Normalizer) -> Vec<Change> {
    let report = RateLimit {
        status: "allowed_warning".to_owned(),
        resets_at: Some(1_791_594_000_000),
        window: Some("seven_day".to_owned()),
        utilization: Some(0.88),
        extra: Map::new(),
    };
    let thinking = || ContentBlock::Thinking {
        thinking: String::new(),
        extra: Map::new(),
    };
    let write = json!({"file_path": "/home/user/tasks/fixture/note.txt",
                       "content": "hello from concierge"});

    run(
        normalizer,
        vec![
            Event::RateLimit(report),
            init(HAIKU, &["Read", "Write"], &[("example", "connected")]),
            message_start(),
            block_start(0, thinking()),
            answer(HAIKU, vec![thinking()], 53_652),
            block_start(1, tool_use("toolu_01", "Write", json!({}))),
            delta(
                1,
                Delta::InputJson {
                    partial_json: "{\"file_path\":".to_owned(),
                    extra: Map::new(),
                },
            ),
            answer(HAIKU, vec![tool_use("toolu_01", "Write", write)], 53_652),
            tool_result("toolu_01", json!("File created"), None, None),
            message_start(),
            block_start(0, ContentBlock::text("")),
            text_delta(0, "done"),
            answer(HAIKU, vec![ContentBlock::text("done")], 55_678),
            ended(true, HAIKU, Some(200_000), 0.083_351_2),
        ],
    )
}

#[test]
fn claude_codes_recorded_turn_reads_with_its_offers_and_usage() {
    let first = claude_codes_first_turn(&mut Normalizer::default());

    assert_eq!(
        first[1],
        Change::Offered {
            model: Some(HAIKU.to_owned()),
            tools: Some(vec!["Read".to_owned(), "Write".to_owned()]),
            mcp_servers: Some(vec![McpServerInfo::named("example", "connected")]),
        }
    );
    let codes: Vec<_> = kinds(&first).into_iter().map(EntryKind::code).collect();
    assert_eq!(
        codes,
        ["thinking", "tool_call", "tool_result", "text"],
        "{first:?}"
    );
    // The plan's report changes nothing, and the result names the window
    // the name guessed: the answers' readings are all.
    assert_eq!(
        usages(&first),
        [
            &Change::Usage(ContextUsage {
                used: 53_652,
                window: 200_000
            }),
            &Change::Usage(ContextUsage {
                used: 55_678,
                window: 200_000
            }),
        ]
    );
    assert_eq!(states(&first), [SessionState::Running, SessionState::Idle]);
}

/// The second turn of the same recording: interrupted after "…3,688"
/// streamed; Claude Code then sends the part it kept, and its note that
/// the user interrupted.
#[test]
fn claude_codes_interrupted_turn_leaves_its_cut_answer() {
    let mut normalizer = Normalizer::default();
    claude_codes_first_turn(&mut normalizer);
    let thinking = || ContentBlock::Thinking {
        thinking: String::new(),
        extra: Map::new(),
    };

    let second = run(
        &mut normalizer,
        vec![
            init(HAIKU, &["Read", "Write"], &[("example", "connected")]),
            message_start(),
            block_start(0, thinking()),
            answer(HAIKU, vec![thinking()], 55_924),
            block_start(1, ContentBlock::text("")),
            text_delta(1, "1. Ocean covers 71% of Earth's surface.\n2."),
            text_delta(1, " Average ocean depth is 3,688"),
        ],
    );
    // Blocks are numbered across the Session: 0 to 2 were the first turn's.
    assert!(second.contains(&Change::Begin {
        block: 4,
        kind: LiveKind::Text
    }));
    normalizer.interrupting();
    let interrupted = run(
        &mut normalizer,
        vec![
            answer(
                HAIKU,
                vec![ContentBlock::text(
                    "1. Ocean covers 71% of Earth's surface.\n",
                )],
                55_924,
            ),
            interrupted_note(),
            ended(false, HAIKU, Some(200_000), 0.083_351_2),
        ],
    );

    let cut = EntryKind::Text {
        text: "1. Ocean covers 71% of Earth's surface.\n".to_owned(),
        incomplete: true,
    };
    let failure = TurnFailure::Interrupted;
    assert_eq!(
        kinds(&interrupted),
        [
            &cut,
            &EntryKind::Failure {
                failure,
                detail: None,
            }
        ]
    );
    // Nothing more cost anything.
    assert_eq!(usages(&interrupted), Vec::<&Change>::new());
    assert_eq!(states(&interrupted), [SessionState::Idle]);
}

/// The note Claude Code adds when the user interrupts a turn.
fn interrupted_note() -> Event {
    Event::User(UserMessage {
        message: UserContent {
            content: vec![ContentBlock::text("[Request interrupted by user]")],
            extra: Map::new(),
        },
        parent_tool_use_id: None,
        session_id: SESSION.to_owned(),
        tool_use_result: None,
        extra: Map::new(),
    })
}

/// `ensemblr-codex`'s `interrupt.jsonl` and `failed.jsonl`: a command the
/// user stopped while Codex waited for its approval, and a turn Codex's
/// provider turned away for a missing sign-in.
#[test]
fn codexs_recordings_end_interrupted_and_signed_out() {
    let mut normalizer = Normalizer::default();
    let call = "exec-7d977e56-9254-43fc-b2e4-3aa01565e0a4";
    let mut stopped = run(
        &mut normalizer,
        vec![
            init("gpt-5.5", &[], &[]),
            build::replay(
                SESSION,
                "Run the shell command `sleep 30` and then say done.",
            ),
            assistant(
                vec![tool_use(call, "Bash", json!({"command": "sleep 30"}))],
                None,
            ),
        ],
    );
    normalizer.interrupting();
    stopped.extend(run(
        &mut normalizer,
        vec![
            failed_result(call, "Codex stopped before this call finished."),
            ended(false, "gpt-5.5", Some(258_400), 0.0),
        ],
    ));

    let codes: Vec<_> = kinds(&stopped).into_iter().map(EntryKind::code).collect();
    assert_eq!(codes, ["tool_call", "tool_result", "failure"]);
    assert!(stopped.contains(&Change::Kept { branch_point: None }));
    assert!(stopped.contains(&Change::Offered {
        model: Some("gpt-5.5".to_owned()),
        tools: None,
        mcp_servers: None,
    }));
    assert_eq!(states(&stopped).last(), Some(&SessionState::Idle));

    let signed_out = run(
        &mut normalizer,
        vec![
            init("gpt-5.5", &[], &[]),
            build::replay(SESSION, "Reply with the single word: hi"),
            build::not_signed_in(SESSION, "gpt-5.5", "unexpected status 401 Unauthorized"),
            ended(false, "gpt-5.5", Some(258_400), 0.0),
        ],
    );

    let failure = TurnFailure::NotSignedIn;
    assert_eq!(
        kinds(&signed_out),
        [&EntryKind::Failure {
            failure,
            detail: ensemblr_core::FailureDetail::new(
                ensemblr_core::DetailSource::Provider,
                "unexpected status 401 Unauthorized",
                None,
            ),
        }]
    );
    assert_eq!(
        states(&signed_out).last(),
        Some(&SessionState::Failed { failure })
    );
}

/// A tool result that failed with `output`.
fn failed_result(call: &str, output: &str) -> Event {
    let Event::User(mut message) = tool_result(call, Value::String(output.to_owned()), None, None)
    else {
        unreachable!()
    };
    if let Some(ContentBlock::ToolResult { is_error, .. }) = message.message.content.first_mut() {
        *is_error = true;
    }
    Event::User(message)
}

/// `ensemblr-pi`'s `aborted.jsonl`, then a compaction as Pi's driver
/// reports one: the window Pi's catalogue names comes with the result.
#[test]
fn pis_recording_ends_interrupted_and_its_compaction_is_a_notice() {
    let mut normalizer = Normalizer::default();
    let call = "call_5c1cc21d5dc84931adf90f853e6a964c|fc_00c4f5c772e7050b016ad8bae80d208191aaf6091d5234ce73";
    let mut aborted = run(
        &mut normalizer,
        vec![
            build::replay(
                SESSION,
                "Run the shell command 'sleep 30' with the bash tool, then reply: slept",
            ),
            init("gpt-5.4-mini", &[], &[]),
            answer(
                "gpt-5.4-mini",
                vec![tool_use(call, "Bash", json!({"command": "sleep 30"}))],
                2_412,
            ),
        ],
    );
    normalizer.interrupting();
    aborted.extend(run(
        &mut normalizer,
        vec![
            failed_result(call, "Command aborted"),
            message_start(),
            ended(false, "gpt-5.4-mini", Some(400_000), 0.0),
        ],
    ));

    let failure = TurnFailure::Interrupted;
    assert_eq!(
        kinds(&aborted).last(),
        Some(&&EntryKind::Failure {
            failure,
            detail: None
        })
    );
    assert_eq!(
        usages(&aborted).last(),
        Some(&&Change::Usage(ContextUsage {
            used: 2_412,
            window: 400_000
        }))
    );

    let mut extra = Map::new();
    extra.insert(
        "compact_metadata".to_owned(),
        json!({"pre_tokens": 2_412, "post_tokens": 800}),
    );
    let compacted = run(
        &mut normalizer,
        vec![Event::System(SystemMessage {
            subtype: "compact_boundary".to_owned(),
            extra,
        })],
    );

    let notice = SessionNotice::Compacted;
    assert_eq!(
        kinds(&compacted),
        [&EntryKind::Notice {
            notice,
            detail: None,
        }]
    );
    assert_eq!(
        usages(&compacted),
        [&Change::Usage(ContextUsage {
            used: 800,
            window: 400_000
        })]
    );
}

/// Folds a real Claude driver stream with a late account limit and an optional specific result.
async fn claude_limit_ending(limit: &str, terminal_reason: &str) -> Vec<Change> {
    use ensemblr_claude::{Cli, CliBackend};
    use ensemblr_harness::{Backend, Session, SessionStart, SpawnSettings};

    let directory = tempfile::tempdir().unwrap();
    let scenario = directory.path().join("scenario");
    std::fs::write(&scenario, format!(r#"<
> {{"type":"control_response","response":{{"subtype":"success","request_id":"{{{{request_id}}}}","response":{{}}}}}}
<
> {{"type":"assistant","message":{{"model":"{HAIKU}","content":[{{"type":"tool_use","id":"toolu_1","name":"Read","input":{{}}}}]}}}}
> {{"type":"assistant","error":"{limit}","message":{{"model":"<synthetic>","content":[{{"type":"text","text":"Account limit"}}]}}}}
> {{"type":"result","subtype":"error_during_execution","is_error":true,"errors":["Account limit"],"terminal_reason":"{terminal_reason}"}}
"#)).unwrap();
    let fixture = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../../crates/ensemblr-claude/tests/support/fake-claude"
    );
    let backend = CliBackend::new(Cli::at(fixture));
    let settings = SpawnSettings {
        environment: vec![("FAKE_CLAUDE_SCENARIO".into(), Some(scenario.into()))],
        ..SpawnSettings::new(directory.path())
    };
    let mut session = backend
        .start(&settings, SessionStart::new_session())
        .await
        .unwrap();
    session.send_user_message("read the file").await.unwrap();
    let mut normalizer = Normalizer::default();
    let mut changes = Vec::new();
    loop {
        let event = tokio::time::timeout(std::time::Duration::from_secs(10), session.next_event())
            .await
            .unwrap()
            .unwrap();
        let done = matches!(event, Event::Result(_));
        normalizer.normalize(event, &mut changes);
        if done {
            break;
        }
    }
    session.stop().await.unwrap();
    changes
}

/// Checks that a generic result preserves work after a limit and a specific result still fails.
#[tokio::test]
async fn claude_late_limit_result_uses_only_a_specific_failure() {
    for limit in ["rate_limit", "billing_error"] {
        let changes = claude_limit_ending(limit, "").await;
        assert!(
            kinds(&changes).iter().any(|kind| matches!(kind,
            EntryKind::Text { text, .. } if text == "Account limit")),
            "{changes:?}"
        );
        assert_eq!(
            changes.last(),
            Some(&Change::State(SessionState::Idle)),
            "{changes:?}"
        );

        let changes = claude_limit_ending(limit, "prompt_too_long").await;
        assert_eq!(
            changes.last(),
            Some(&Change::State(SessionState::Failed {
                failure: TurnFailure::ContextFull,
            })),
            "{changes:?}"
        );
    }
}
