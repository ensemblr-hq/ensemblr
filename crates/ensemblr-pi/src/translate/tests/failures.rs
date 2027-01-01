//! Terminal failure and live status through Pi 1.5.2's documented RPC events.

use ensemblr_harness::{
    CompactionPhase, Event, FailureKind, HarnessFailure, HarnessWarning, HarnessWarningSource,
    LimitKind, Retry,
};
use serde_json::{Value, json};

use super::{events, translator};

/// Pi's retry delay is relative to the next attempt, and exhaustion is reported at settlement.
#[test]
fn retry_exhaustion_reports_the_final_provider_error_at_settlement() {
    let mut translator = translator();
    let run = events(
        &mut translator,
        &[
            json!({"type": "agent_start"}),
            json!({"type": "auto_retry_start", "attempt": 1, "maxAttempts": 3,
                   "delayMs": 2000, "errorMessage": "529 overloaded"}),
            json!({"type": "agent_end", "willRetry": true}),
            json!({"type": "auto_retry_end", "success": false, "attempt": 3,
                   "finalError": "Provider overloaded"}),
        ],
    );
    assert!(matches!(
        run.events.as_slice(),
        [Event::Init(_), Event::Retry(Retry {
            attempt: Some(1), max_attempts: Some(3), delay_ms: Some(2000),
            text: Some(error), http_status: None,
        })] if error == "529 overloaded"
    ));
    let settled = events(
        &mut translator,
        &[json!({"type": "agent_settled", "aborted": false})],
    );
    assert!(matches!(
        settled.events.as_slice(),
        [Event::Failure(HarnessFailure {
            kind: FailureKind::ProviderUnavailable, text: Some(error), http_status: None,
        }), Event::Result(result)] if error == "Provider overloaded" && result.is_error
    ));
}

/// Builds the documented assistant message end with a stop reason and optional detail.
fn answer(reason: &str, error: Option<&str>) -> Value {
    json!({"type": "message_end", "message": {"role": "assistant", "content": [],
           "stopReason": reason, "errorMessage": error}})
}

/// A successful continuation supersedes the retryable error and its compaction state.
#[test]
fn recovered_attempt_does_not_fail_the_turn() {
    let mut translator = translator();
    let run = events(
        &mut translator,
        &[
            json!({"type": "agent_start"}),
            answer("error", Some("429")),
            json!({"type": "auto_retry_start", "attempt": 1}),
            json!({"type": "auto_retry_end", "success": true, "attempt": 1}),
            answer("stop", None),
            json!({"type": "agent_settled", "aborted": false}),
        ],
    );
    assert!(matches!(
        run.events.as_slice(),
        [Event::Init(_), Event::Retry(_), Event::Result(result)] if !result.is_error
    ));
}

/// A terminal assistant record keeps its original text and the corresponding failure code.
#[test]
fn terminal_messages_classify_only_at_settlement() {
    for (reason, detail, kind) in [
        ("length", None, FailureKind::Limit(LimitKind::Output)),
        (
            "aborted",
            Some("Provider cancelled"),
            FailureKind::Cancelled { by_hook: false },
        ),
        ("error", Some("401 Unauthorized"), FailureKind::NotSignedIn),
        (
            "error",
            Some("prompt is too long: 240140 tokens"),
            FailureKind::Other,
        ),
        (
            "error",
            Some("429 insufficient_quota"),
            FailureKind::Billing,
        ),
        (
            "error",
            Some("429 Too Many Requests"),
            FailureKind::RateLimit,
        ),
        (
            "error",
            Some("Unrecognized provider failure"),
            FailureKind::Other,
        ),
        ("error", None, FailureKind::Other),
    ] {
        let mut translator = translator();
        let run = events(
            &mut translator,
            &[json!({"type": "agent_start"}), answer(reason, detail)],
        );
        assert!(matches!(run.events.as_slice(), [Event::Init(_)]));
        let settled = events(
            &mut translator,
            &[json!({"type": "agent_settled", "aborted": reason == "aborted"})],
        );
        assert!(matches!(
            settled.events.as_slice(),
            [.., Event::Failure(failure), Event::Result(result)]
                if failure.kind == kind && failure.text.as_deref() == detail && result.is_error
        ));
    }
}

/// Exhausted rate-limit retries retain the rate-limit recovery and final provider wording.
#[test]
fn retry_exhaustion_preserves_rate_limit_classification() {
    let mut translator = translator();
    let run = events(
        &mut translator,
        &[
            json!({"type": "agent_start"}),
            json!({"type": "auto_retry_end", "success": false, "finalError": "429 rate_limit"}),
            json!({"type": "agent_settled", "aborted": false}),
        ],
    );
    assert!(matches!(
        run.events.as_slice(),
        [Event::Init(_), Event::Failure(failure), Event::Result(result)]
            if failure.kind == FailureKind::RateLimit && failure.text.as_deref() == Some("429 rate_limit")
                && failure.http_status.is_none() && result.is_error
    ));
}

/// Ends a turn with Pi's `error`, at once or, when `retried`, after its own
/// retries gave up. Returns the kind the driver gave the failure.
fn kind_of(error: &str, retried: bool) -> Option<FailureKind> {
    let gave_up = json!({"type": "auto_retry_end", "success": false, "finalError": error});
    let records: Vec<Value> = [json!({"type": "agent_start"}), answer("error", Some(error))]
        .into_iter()
        .chain(retried.then_some(gave_up))
        .chain([json!({"type": "agent_settled", "aborted": false})])
        .collect();
    events(&mut translator(), &records)
        .events
        .iter()
        .find_map(|event| match event {
            Event::Failure(failure) => Some(failure.kind),
            _ => None,
        })
}

/// A provider that won't renew a sign-in answers 400, not 401 (PS-532).
#[test]
fn an_expired_sign_in_is_not_signed_in_with_and_without_retries() {
    let error = "OAuth refresh failed for openai: OpenAI OAuth token request failed (400): \
                 { \"error\": \"invalid_grant\" }";

    for retried in [false, true] {
        assert_eq!(kind_of(error, retried), Some(FailureKind::NotSignedIn));
    }
}

#[test]
fn an_unrelated_400_and_a_renewal_without_a_network_are_not_sign_in_problems() {
    for error in [
        "400 Bad Request: { \"error\": \"unsupported parameter: top_k\" }",
        "OAuth refresh failed for openai: fetch failed",
    ] {
        assert_eq!(kind_of(error, false), Some(FailureKind::Other));
        assert_eq!(kind_of(error, true), Some(FailureKind::ProviderUnavailable));
    }
}

/// An earlier context error still classifies when overflow compaction fails without a new answer.
#[test]
fn overflow_compaction_failure_reports_progress_and_context_full() {
    let mut translator = translator();
    let run = events(
        &mut translator,
        &[
            json!({"type": "agent_start"}),
            answer("error", Some("The input exceeds the context window")),
            json!({"type": "compaction_start", "reason": "overflow"}),
            json!({"type": "summarization_retry_scheduled", "attempt": 1, "maxAttempts": 3,
                   "delayMs": 2000, "errorMessage": "terminated"}),
            json!({"type": "compaction_end", "reason": "overflow", "aborted": false,
                   "errorMessage": "Summary failed"}),
            json!({"type": "agent_settled", "aborted": false}),
            json!({"type": "agent_start"}),
            answer("error", Some("Other provider error")),
            json!({"type": "agent_settled", "aborted": false}),
        ],
    );
    assert!(matches!(
        run.events.as_slice(),
        [
            Event::Init(_),
            Event::Compaction(CompactionPhase::Started),
            Event::Compaction(CompactionPhase::Started),
            Event::Compaction(CompactionPhase::Failed { text: Some(error) }),
            Event::Failure(context),
            Event::Result(result),
            Event::Init(_),
            Event::Failure(next),
            Event::Result(_),
        ] if error == "Summary failed" && context.kind == FailureKind::ContextFull
            && context.text.as_deref() == Some("The input exceeds the context window")
            && result.is_error && next.kind == FailureKind::Other
    ));
}

/// A provider error on the retry after an overflow keeps its own classification and detail.
#[test]
fn provider_errors_after_overflow_keep_their_recovery() {
    for (detail, kind) in [
        ("401 Unauthorized", FailureKind::NotSignedIn),
        ("429 Too Many Requests", FailureKind::RateLimit),
    ] {
        let mut translator = translator();
        let run = events(
            &mut translator,
            &[
                json!({"type": "agent_start"}),
                answer("error", Some("The input exceeds the context window")),
                json!({"type": "compaction_start", "reason": "overflow"}),
                json!({"type": "compaction_end", "reason": "overflow", "aborted": false,
                       "willRetry": true, "result": {"tokensBefore": 150_000}}),
                json!({"type": "agent_start"}),
                answer("error", Some(detail)),
                json!({"type": "agent_settled", "aborted": false}),
            ],
        );
        assert!(
            matches!(
                run.events.as_slice(),
                [.., Event::Failure(failure), Event::Result(result)]
                    if failure.kind == kind && failure.text.as_deref() == Some(detail)
                        && result.is_error
            ),
            "{detail}: {:?}",
            run.events
        );
    }
}

/// An extension handler error supplies the path and error without failing the turn.
#[test]
fn extension_error_is_a_warning() {
    let mut translator = translator();
    let run = events(
        &mut translator,
        &[
            json!({"type": "agent_start"}),
            json!({"type": "extension_error", "extensionPath": "/path/to/extension.ts",
                   "event": "tool_call", "error": "Handler threw"}),
            json!({"type": "agent_settled", "aborted": false}),
        ],
    );
    assert!(matches!(
        run.events.as_slice(),
        [Event::Init(_), Event::Warning(HarnessWarning {
            source: HarnessWarningSource::Extension, name: Some(path), text,
        }), Event::Result(result)] if path == "/path/to/extension.ts" && text == "Handler threw"
            && !result.is_error
    ));
}

/// A successful assistant response clears overflow before a later error in the same turn.
#[test]
fn recovered_overflow_does_not_reclassify_a_later_credentials_failure() {
    let mut translator = translator();
    let run = events(
        &mut translator,
        &[
            json!({"type": "agent_start"}),
            answer("error", Some("The input exceeds the context window")),
            json!({"type": "compaction_start", "reason": "overflow"}),
            json!({"type": "compaction_end", "reason": "overflow", "aborted": false,
                   "willRetry": true, "result": {"tokensBefore": 150_000}}),
            json!({"type": "agent_start"}),
            answer("toolUse", None),
            answer("error", Some("401 Unauthorized")),
            json!({"type": "agent_settled", "aborted": false}),
        ],
    );
    assert!(matches!(
        run.events.as_slice(),
        [.., Event::Failure(failure), Event::Result(result)]
            if failure.kind == FailureKind::NotSignedIn && result.is_error
    ));
}

/// Billing describes quota errors that Pi has not retried.
#[test]
fn exhausted_quota_retry_is_a_provider_failure() {
    let mut translator = translator();
    let run = events(
        &mut translator,
        &[
            json!({"type": "agent_start"}),
            json!({"type": "auto_retry_end", "success": false, "finalError": "insufficient_quota"}),
            json!({"type": "agent_settled", "aborted": false}),
        ],
    );
    assert!(matches!(
        run.events.as_slice(),
        [Event::Init(_), Event::Failure(failure), Event::Result(result)]
            if failure.kind == FailureKind::ProviderUnavailable
                && failure.text.as_deref() == Some("insufficient_quota") && result.is_error
    ));
}
