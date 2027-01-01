//! Claude Code frames and their companion diagnostic events.

use ensemblr_harness::{
    CompactionPhase, Event, FailureKind, HarnessFailure, HarnessWarning, HarnessWarningSource,
    LimitKind, Retry,
};
use serde_json::{Value, json};

use crate::incoming::tests::parse_event as event;

/// Decodes a Claude Code frame and returns its diagnostic, if one accompanies it.
fn diagnostic(frame: &Value) -> Option<Event> {
    super::diagnostic(&event(frame))
}

/// Keeps a generic invalid request when Claude gives no more specific context failure.
#[test]
fn an_invalid_request_keeps_precedence_over_an_unrelated_failure() {
    let invalid = event(&json!({"type":"assistant","error":"invalid_request","message":{}}));
    let expected = Event::Failure(HarnessFailure {
        kind: FailureKind::InvalidRequest,
        text: None,
        http_status: None,
    });
    let mut diagnostics = super::Diagnostics::default();
    assert_eq!(diagnostics.before(&invalid).next(), None);
    let other = event(&json!({"type":"assistant","error":"overloaded","message":{}}));
    assert_eq!(
        diagnostics.before(&other).collect::<Vec<_>>(),
        [
            expected.clone(),
            Event::Failure(HarnessFailure {
                kind: FailureKind::ProviderUnavailable,
                text: None,
                http_status: None,
            }),
        ]
    );

    assert_eq!(diagnostics.before(&invalid).next(), None);
    let result = event(&json!({"type":"result","subtype":"success"}));
    assert_eq!(diagnostics.before(&result).collect::<Vec<_>>(), [expected]);
    assert_eq!(diagnostics.before(&result).next(), None);
}

/// An answer after an invalid request or an account limit shows that Claude Code got past it.
#[test]
fn an_answer_ends_what_an_earlier_error_explains() {
    let answer = event(&json!({"type":"assistant","message":{"content":[
        {"type":"text","text":"Here it is."}
    ]}}));
    let done = event(&json!({"type":"result","subtype":"success"}));
    let failed = event(&json!({"type":"result","subtype":"error_during_execution",
        "is_error":true,"errors":["it broke"],"api_error_status":500}));
    for error in ["invalid_request", "rate_limit"] {
        let error = event(&json!({"type":"assistant","error":error,"message":{}}));
        let mut diagnostics = super::Diagnostics::default();

        diagnostics.before(&error).for_each(drop);
        assert_eq!(diagnostics.before(&answer).next(), None);
        assert_eq!(diagnostics.before(&done).next(), None);

        diagnostics.before(&error).for_each(drop);
        diagnostics.before(&answer).for_each(drop);
        assert!(matches!(
            diagnostics.before(&failed).collect::<Vec<_>>().as_slice(),
            [Event::Failure(failure)] if failure.kind == FailureKind::Other
        ));
    }
}

/// Checks the classification and detail of assistant error names independently of stop reasons.
#[test]
fn assistant_errors_report_their_recovery_and_text() {
    for (name, kind) in [
        ("authentication_failed", FailureKind::NotSignedIn),
        ("oauth_org_not_allowed", FailureKind::AccountBlocked),
        ("account_on_hold", FailureKind::AccountBlocked),
        ("verification_required", FailureKind::AccountBlocked),
        ("cloud_credential_error", FailureKind::AccountBlocked),
        ("billing_error", FailureKind::Billing),
        ("rate_limit", FailureKind::RateLimit),
        ("overloaded", FailureKind::ProviderUnavailable),
        ("server_error", FailureKind::ProviderUnavailable),
        ("invalid_request", FailureKind::InvalidRequest),
        ("model_not_found", FailureKind::ModelUnavailable),
        ("max_output_tokens", FailureKind::Limit(LimitKind::Output)),
        ("unknown", FailureKind::Other),
        ("future_error", FailureKind::Other),
    ] {
        assert_eq!(
            diagnostic(&json!({
                "type": "assistant", "error": name, "parent_tool_use_id": null,
                "api_error_status": 400,
                "message": {"model":"<synthetic>", "stop_reason":"refusal",
                            "content":[{"type":"text", "text":"Provider detail"}]}
            })),
            Some(Event::Failure(HarnessFailure {
                kind,
                text: Some("Provider detail".into()),
                http_status: Some(400),
            })),
            "{name}",
        );
    }
}

/// Ensures a subagent's error and successful synthetic output leave the main turn alone.
#[test]
fn assistant_errors_only_apply_to_the_main_turn() {
    for frame in [
        json!({"type":"assistant","error":"rate_limit","parent_tool_use_id":"toolu_1","message":{}}),
        json!({"type":"assistant","message":{"model":"<synthetic>","stop_reason":"max_tokens"}}),
    ] {
        assert_eq!(diagnostic(&frame), None);
    }
}

/// Checks result classifications, including structured reasons on success-shaped frames.
#[test]
fn results_report_specific_terminal_failures_and_limits() {
    for (subtype, reason, kind) in [
        ("success", "prompt_too_long", FailureKind::ContextFull),
        ("success", "image_error", FailureKind::InvalidRequest),
        (
            "success",
            "hook_stopped",
            FailureKind::Cancelled { by_hook: true },
        ),
        (
            "success",
            "stop_hook_prevented",
            FailureKind::Cancelled { by_hook: true },
        ),
        (
            "success",
            "malformed_tool_use_exhausted",
            FailureKind::Limit(LimitKind::Attempts),
        ),
        ("error_max_turns", "", FailureKind::Limit(LimitKind::Turns)),
        (
            "error_max_budget_usd",
            "",
            FailureKind::Limit(LimitKind::Spend),
        ),
        (
            "error_max_structured_output_retries",
            "",
            FailureKind::Limit(LimitKind::Attempts),
        ),
        ("error_during_execution", "", FailureKind::Other),
    ] {
        assert_eq!(
            diagnostic(&json!({
                "type":"result","subtype":subtype,"terminal_reason":reason,
                "api_error_status":null, "errors":null
            })),
            Some(Event::Failure(HarnessFailure {
                kind,
                text: None,
                http_status: None
            })),
            "{subtype} {reason}",
        );
    }
}

/// Keeps generic result details when a Boolean error flag is the only indicator.
#[test]
fn an_error_flag_reports_failure_without_guessing_its_cause() {
    assert_eq!(
        diagnostic(&json!({"type":"result","subtype":"success","is_error":true,
                           "errors":["provider failed"],"api_error_status":70000})),
        Some(Event::Failure(HarnessFailure {
            kind: FailureKind::Other,
            text: Some("provider failed".into()),
            http_status: None,
        })),
    );
    assert_eq!(
        diagnostic(&json!({"type":"result","subtype":"future","terminal_reason":"future"})),
        None,
    );
}

/// Checks the three refusal frames Claude Code can send and their reported explanations.
#[test]
fn a_refusal_can_come_from_the_assistant_result_or_system() {
    for frame in [
        json!({"type":"system","subtype":"model_refusal_no_fallback",
               "api_refusal_explanation":"refused","content":"fallback prose"}),
        json!({"type":"assistant","message":{"stop_reason":"refusal",
               "content":[{"type":"text","text":"refused"}]}}),
        json!({"type":"result","subtype":"success","stop_reason":"refusal","result":"refused"}),
    ] {
        assert_eq!(
            diagnostic(&frame),
            Some(Event::Failure(HarnessFailure {
                kind: FailureKind::Refusal,
                text: Some("refused".into()),
                http_status: None,
            })),
        );
    }
}

/// Retains the retry timing and failure information, allowing a missing HTTP response.
#[test]
fn a_retry_reports_its_attempt_limit_delay_and_error() {
    for status in [None, Some(529)] {
        assert_eq!(
            diagnostic(
                &json!({"type":"system","subtype":"api_retry","attempt":2,"max_retries":8,
                "retry_delay_ms":1234,"error_status":status,"error":"overloaded"})
            ),
            Some(Event::Retry(Retry {
                attempt: Some(2),
                max_attempts: Some(8),
                delay_ms: Some(1234),
                text: Some("overloaded".into()),
                http_status: status,
            })),
        );
    }
}

/// Checks compaction status frames, including a failure without a boundary.
#[test]
fn compaction_status_reports_its_start_or_failure() {
    assert_eq!(
        diagnostic(&json!({"type":"system","subtype":"status","status":"compacting"})),
        Some(Event::Compaction(CompactionPhase::Started)),
    );
    assert_eq!(
        diagnostic(&json!({"type":"system","subtype":"status","status":null,
            "compact_result":"failed","compact_error":"summary failed"})),
        Some(Event::Compaction(CompactionPhase::Failed {
            text: Some("summary failed".into())
        })),
    );
    assert_eq!(
        diagnostic(
            &json!({"type":"system","subtype":"status","status":null,"compact_result":"success"})
        ),
        None,
    );
}

/// Checks warnings from hook failure and blocking exit codes.
#[test]
fn failed_and_blocking_hooks_report_their_name_and_stderr() {
    for (outcome, exit_code, warns) in [
        ("error", 1, true),
        ("success", 2, true),
        ("success", 0, false),
        ("cancelled", 1, false),
    ] {
        assert_eq!(
            diagnostic(
                &json!({"type":"system","subtype":"hook_response","outcome":outcome,
                 "exit_code":exit_code,"hook_name":"Stop","stderr":"hook detail","stdout":"ignored"})
            ),
            warns.then(|| Event::Warning(HarnessWarning {
                source: HarnessWarningSource::Hook,
                name: Some("Stop".into()),
                text: "hook detail".into(),
            })),
        );
    }
}

/// Checks the diagnostics Claude emits after a tool call and a synthetic account-limit answer.
#[test]
fn a_result_after_an_account_limit_keeps_its_status_and_specific_failures() {
    for (limit, expected) in [
        ("rate_limit", FailureKind::RateLimit),
        ("billing_error", FailureKind::Billing),
    ] {
        for (reason, status, final_kind) in [
            ("", None, None),
            ("", Some(429), Some(expected)),
            ("prompt_too_long", Some(400), Some(FailureKind::ContextFull)),
        ] {
            let mut diagnostics = super::Diagnostics::default();
            let tool = event(&json!({"type":"assistant","message":{"content":[
                {"type":"tool_use","id":"toolu_1","name":"Read","input":{}}
            ]}}));
            assert_eq!(diagnostics.before(&tool).next(), None);
            let assistant = event(&json!({"type":"assistant","error":limit,"message":{
                "model":"<synthetic>","content":[{"type":"text","text":"Account limit"}]
            }}));
            assert!(matches!(diagnostics.before(&assistant).next(),
                Some(Event::Failure(failure)) if failure.kind == expected));
            let result = event(&json!({"type":"result","subtype":"error_during_execution",
                "is_error":true,"errors":["Account limit"],"terminal_reason":reason,"api_error_status":status}));
            let kinds = diagnostics.before(&result).map(|event| match event {
                Event::Failure(failure) => {
                    assert_eq!(failure.http_status, status);
                    failure.kind
                }
                other => panic!("unexpected diagnostic: {other:?}"),
            });
            assert_eq!(
                kinds.collect::<Vec<_>>(),
                final_kind.into_iter().collect::<Vec<_>>()
            );
            assert!(matches!(diagnostics.before(&result).next(),
                Some(Event::Failure(failure)) if failure.kind == if reason.is_empty() { FailureKind::Other } else { FailureKind::ContextFull }));
        }
    }
}
