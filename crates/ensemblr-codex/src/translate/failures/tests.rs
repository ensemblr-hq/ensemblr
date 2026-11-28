//! The translator's phase 23 emissions from app-server JSON-RPC messages.

use ensemblr_harness::{Event, FailureKind, LimitKind, Turns};
use serde_json::{Value, json};

use crate::translate::{Output, Translator};
use crate::wire;

const THREAD: &str = "01a15d9d-9385-7c73-9d4b-e17628db38e0";

/// Opens a translator attached to the fixture's thread.
fn attached() -> Translator {
    let mut translator = Translator::new(None, json!({"type": "dangerFullAccess"}));
    translator.attach(THREAD.to_owned(), "gpt-sol".to_owned());
    translator
}

/// Feeds a JSON-RPC message to the translator and returns the emitted events.
fn feed(translator: &mut Translator, message: &Value) -> Vec<Event> {
    translator
        .incoming(wire::parse(&message.to_string()).unwrap())
        .into_iter()
        .filter_map(|output| match output {
            Output::Event(event) => Some(event),
            Output::Send(_) => None,
        })
        .collect()
}

/// Starts a fixture turn with `id` and returns what the daemon receives.
fn start(translator: &mut Translator, id: &str) -> Vec<Event> {
    translator.user_message("hello");
    feed(
        translator,
        &json!({"method": "turn/started", "params": {
            "threadId": THREAD, "turn": {"id": id, "status": "inProgress"},
        }}),
    )
}

/// Completes fixture turn `id` with the given status and error and returns its events.
fn end(translator: &mut Translator, id: &str, status: &str, error: &Value) -> Vec<Event> {
    feed(
        translator,
        &json!({"method": "turn/completed", "params": {"threadId": THREAD,
            "turn": {"id": id, "status": status, "error": error},
        }}),
    )
}

#[test]
fn generated_turn_error_tags_choose_recoveries() {
    use FailureKind::{
        Billing, Cancelled, ContextFull, Disconnected, InvalidRequest, Limit, ModelUnavailable,
        NotSignedIn, Other, ProviderUnavailable, RateLimit, Refusal,
    };

    let cases = [
        ("contextWindowExceeded", ContextFull),
        ("sessionBudgetExceeded", Billing),
        ("apiKeySpendLimitExceeded", Billing),
        ("projectSpendLimitExceeded", Billing),
        ("organizationSpendLimitExceeded", Billing),
        ("usageLimitExceeded", RateLimit),
        ("rateLimitExceeded", RateLimit),
        ("flexUnavailable", ProviderUnavailable),
        ("serverOverloaded", ProviderUnavailable),
        ("policyCapacityUnavailable", ProviderUnavailable),
        ("internalServerError", ProviderUnavailable),
        ("modelNotFound", ModelUnavailable),
        ("cyberPolicy", Refusal),
        ("bioPolicy", Refusal),
        ("misalignmentPolicyViolation", Refusal),
        ("tooManyDenials", Limit(LimitKind::Attempts)),
        ("unauthorized", NotSignedIn),
        ("badRequest", InvalidRequest),
        ("threadRollbackFailed", Other),
        ("sandboxError", Other),
        ("other", Other),
        ("futureError", Other),
        ("inferenceHookDenied", Cancelled { by_hook: true }),
        ("httpConnectionFailed", Disconnected),
        ("responseStreamConnectionFailed", Disconnected),
        ("responseStreamDisconnected", Disconnected),
        ("responseTooManyFailedAttempts", ProviderUnavailable),
        ("activeTurnNotSteerable", Other),
    ];
    for (tag, expected) in cases {
        let (info, status) = match tag {
            "activeTurnNotSteerable" => (json!({tag: {"turnKind": "review"}}), None),
            _ if tag.starts_with("response") || tag.starts_with("http") => {
                (json!({tag: {"httpStatusCode": 502}}), Some(502))
            }
            _ => (json!(tag), None),
        };
        let mut translator = attached();
        start(&mut translator, "t1");
        let events = end(
            &mut translator,
            "t1",
            "failed",
            &json!({"message": "message", "additionalDetails": "detail", "codexErrorInfo": info}),
        );
        assert!(
            matches!(events.first(), Some(Event::Failure(failure))
            if failure.kind == expected && failure.http_status == status
               && failure.text.as_deref() == Some("message\n\ndetail")),
            "{tag}: {events:?}"
        );
    }
}

#[test]
fn retries_are_live_and_the_first_final_error_survives_an_empty_completion() {
    let mut translator = attached();
    start(&mut translator, "t1");
    let notice = |thread, turn, retry| {
        json!({"method": "error", "params": {
            "threadId": thread, "turnId": turn, "willRetry": retry, "error": {
                "message": "connection problem",
                "codexErrorInfo": {"responseTooManyFailedAttempts": {"httpStatusCode": 401}},
            },
        }})
    };
    assert_eq!(feed(&mut translator, &notice("child", "t1", true)), []);
    assert_eq!(feed(&mut translator, &notice(THREAD, "old", false)), []);
    let retry = feed(&mut translator, &notice(THREAD, "t1", true));
    assert!(
        matches!(&retry[..], [Event::Retry(retry)] if retry.attempt.is_none()
        && retry.max_attempts.is_none() && retry.delay_ms.is_none()
        && retry.http_status == Some(401) && retry.text.as_deref() == Some("connection problem"))
    );
    assert_eq!(feed(&mut translator, &notice(THREAD, "t1", false)), []);

    let events = end(&mut translator, "t1", "failed", &Value::Null);
    assert!(
        matches!(&events[..], [Event::Failure(failure), Event::Assistant(_), Event::Result(_)]
        if failure.kind == FailureKind::NotSignedIn && failure.http_status == Some(401)
        && failure.text.as_deref() == Some("connection problem"))
    );

    start(&mut translator, "t2");
    let events = end(&mut translator, "t2", "failed", &Value::Null);
    assert!(
        matches!(&events[..], [Event::Failure(failure), Event::Result(_)]
        if failure.kind == FailureKind::Other)
    );
}

#[test]
fn completion_adds_detail_to_the_first_error_without_repeating_the_message() {
    let mut translator = attached();
    start(&mut translator, "t1");
    assert_eq!(
        feed(
            &mut translator,
            &json!({"method": "error", "params": {
                "threadId": THREAD, "turnId": "t1", "willRetry": false,
                "error": {"message": "request failed", "codexErrorInfo": "badRequest"},
            }})
        ),
        []
    );
    let events = end(
        &mut translator,
        "t1",
        "failed",
        &json!({
            "message": "request failed", "additionalDetails": "provider explanation",
        }),
    );
    assert!(
        matches!(&events[..], [Event::Failure(failure), Event::Result(_)]
        if failure.kind == FailureKind::InvalidRequest
        && failure.text.as_deref() == Some("request failed\n\nprovider explanation"))
    );
}

/// Checks that EOF delivers the pending failure and result once while leaving the queued prompt unsent.
#[test]
fn eof_completes_a_final_error_once_without_sending_the_queued_prompt() {
    let mut translator = attached();
    start(&mut translator, "t1");
    translator.user_message("queued");
    feed(
        &mut translator,
        &json!({"method": "error", "params": {
            "threadId": THREAD, "turnId": "t1", "willRetry": false,
            "error": {"message": "request failed", "codexErrorInfo": "badRequest"},
        }}),
    );
    let outputs = translator.ended();
    assert!(
        matches!(&outputs[..], [Output::Event(Event::Failure(failure)), Output::Event(Event::Result(result))]
        if failure.kind == FailureKind::InvalidRequest
        && failure.text.as_deref() == Some("request failed") && result.is_error),
        "{outputs:?}"
    );
    assert_eq!(translator.ended(), []);
}

/// Checks that a repeated completion is ignored while idle, starting, and running the next turn.
#[test]
fn duplicate_completion_cannot_finish_the_next_prompt() {
    let mut translator = attached();
    start(&mut translator, "t1");
    end(&mut translator, "t1", "completed", &Value::Null);
    assert_eq!(end(&mut translator, "t1", "failed", &Value::Null), []);
    translator.user_message("next");
    assert_eq!(end(&mut translator, "t1", "failed", &Value::Null), []);
    feed(
        &mut translator,
        &json!({"method": "turn/started", "params": {
            "threadId": THREAD, "turn": {"id": "t2", "status": "inProgress"},
        }}),
    );
    assert_eq!(end(&mut translator, "t1", "failed", &Value::Null), []);
    assert!(matches!(
        &end(&mut translator, "t2", "completed", &Value::Null)[..],
        [Event::Result(result)] if !result.is_error
    ));
}

#[test]
fn an_error_for_an_earlier_turn_cannot_follow_the_next_prompt() {
    let mut translator = attached();
    start(&mut translator, "t1");
    end(&mut translator, "t1", "completed", &Value::Null);
    translator.user_message("again");
    assert_eq!(
        feed(
            &mut translator,
            &json!({"method": "error", "params": {
                "threadId": THREAD, "turnId": "t1", "willRetry": false,
                "error": {"message": "old error", "codexErrorInfo": "badRequest"},
            }})
        ),
        []
    );
    feed(
        &mut translator,
        &json!({"method": "turn/started", "params": {
            "threadId": THREAD, "turn": {"id": "t2", "status": "inProgress"},
        }}),
    );
    let events = end(&mut translator, "t2", "failed", &Value::Null);
    assert!(
        matches!(&events[..], [Event::Failure(failure), Event::Result(_)]
        if failure.kind == FailureKind::Other && failure.text.is_none())
    );
}

#[test]
fn provider_errors_from_turn_start_preserve_the_untaken_prompt() {
    let cases = [
        json!({"type":"modelProviderMismatch","modelProvider":"new","currentModelProvider":"old"}),
        json!({"type":"modelProviderNotConfigured","modelProvider":"missing"}),
        json!({"type":"modelProviderPolicyConflict","modelProvider":"other","requiredModelProvider":"allowed"}),
    ];
    for data in cases {
        let mut translator = attached();
        let sent = translator.user_message("draft");
        let [Output::Send(request)] = &sent[..] else {
            panic!("{sent:?}");
        };
        let events = feed(
            &mut translator,
            &json!({"id": request["id"], "error": {
                "code": -32600, "message": "provider unavailable for this thread", "data": data,
            }}),
        );
        assert!(
            matches!(&events[..], [Event::User(replay), Event::Failure(failure), Event::Result(result)]
            if replay.is_replay() && !replay.was_kept() && result.is_error
            && failure.kind == FailureKind::ModelUnavailable
            && failure.text.as_deref() == Some("provider unavailable for this thread")),
            "{events:?}"
        );
    }
}

#[test]
fn only_an_unrequested_interruption_is_a_cancelled_failure() {
    let mut translator = attached();
    start(&mut translator, "t1");
    let events = end(&mut translator, "t1", "interrupted", &Value::Null);
    assert!(
        matches!(&events[..], [Event::Failure(failure), Event::Result(_)]
        if failure.kind == (FailureKind::Cancelled { by_hook: false }))
    );
    start(&mut translator, "t2");
    assert!(translator.interrupt().is_some());
    let events = end(&mut translator, "t2", "interrupted", &Value::Null);
    assert!(matches!(&events[..], [Event::Result(_)]));
}

#[test]
fn diagnostic_notifications_preserve_the_warning_source_and_text() {
    use ensemblr_harness::HarnessWarningSource::{Config, Harness, Hook};
    let mut translator = attached();
    for (method, params, expected, name, detail) in [
        (
            "configWarning",
            &json!({"summary": "Invalid config", "details": "Invalid value",
            "path": "/w/config.toml"}),
            Config,
            "/w/config.toml",
            "Invalid config\n\nInvalid value",
        ),
        (
            "deprecationNotice",
            &json!({"summary": "Deprecated", "details": "Use new setting"}),
            Harness,
            "Deprecated",
            "Deprecated\n\nUse new setting",
        ),
        (
            "hook/completed",
            &json!({"threadId": THREAD, "turnId": "t1", "run": {
                "id": "h1", "eventName": "preToolUse", "status": "failed", "statusMessage": "exit 1",
                "entries": [{"kind": "error", "text": "missing command"}],
            }}),
            Hook,
            "preToolUse",
            "exit 1\n\nmissing command",
        ),
        (
            "hook/completed",
            &json!({"threadId": THREAD, "turnId": "t1", "run": {
                "id": "h2", "eventName": "stop", "status": "blocked",
                "entries": [{"kind": "stop", "text": "keep working"}],
            }}),
            Hook,
            "stop",
            "keep working",
        ),
    ] {
        let events = feed(
            &mut translator,
            &json!({"method": method, "params": params}),
        );
        assert!(
            matches!(&events[..], [Event::Warning(warning)] if warning.source == expected
            && warning.name.as_deref() == Some(name) && warning.text == detail),
            "{events:?}"
        );
    }
    assert_eq!(
        feed(
            &mut translator,
            &json!({"method": "hook/completed", "params": {
                "threadId": "child", "run": {"status": "failed"},
            }})
        ),
        []
    );
    assert_eq!(
        feed(
            &mut translator,
            &json!({"method": "hook/completed", "params": {
                "threadId": THREAD, "run": {"status": "completed"},
            }})
        ),
        []
    );
}

#[test]
fn connector_startup_detail_is_retained_until_the_server_recovers() {
    let mut translator = attached();
    let notice = |status, error, reason| {
        json!({"method": "mcpServer/startupStatus/updated",
            "params": {"threadId": null, "name": "linear", "status": status,
                "error": error, "failureReason": reason},
        })
    };
    feed(
        &mut translator,
        &notice(
            "failed",
            Some("login expired"),
            Some("reauthenticationRequired"),
        ),
    );
    let events = start(&mut translator, "t1");
    assert!(matches!(events.first(), Some(Event::Init(init))
        if matches!(&init.mcp_servers[..], [server] if server.status == "needs-auth"
            && server.extra.get("error") == Some(&json!("login expired")))));
    end(&mut translator, "t1", "completed", &Value::Null);
    feed(&mut translator, &notice("ready", None, None));
    let events = start(&mut translator, "t2");
    assert!(matches!(events.first(), Some(Event::Init(init))
        if matches!(&init.mcp_servers[..], [server] if server.status == "connected" && server.extra.is_empty())));
}

#[test]
fn credit_and_spend_exhaustion_classify_a_failed_turn_without_a_quota_window() {
    let cases = [
        json!({"rateLimitReachedType": "workspace_owner_credits_depleted"}),
        json!({"rateLimitReachedType": "workspace_member_credits_depleted"}),
        json!({"rateLimitReachedType": "workspace_owner_usage_limit_reached"}),
        json!({"rateLimitReachedType": "workspace_member_usage_limit_reached"}),
        json!({"spendControlReached": true}),
    ];
    for snapshot in cases {
        let mut translator = attached();
        start(&mut translator, "t1");
        let events = feed(
            &mut translator,
            &json!({"method": "account/rateLimits/updated",
                "params": {"rateLimits": snapshot},
            }),
        );
        assert!(events.is_empty(), "{events:?}");
        let events = end(
            &mut translator,
            "t1",
            "failed",
            &json!({
                "message": "billing limit", "codexErrorInfo": "usageLimitExceeded",
            }),
        );
        assert!(matches!(events.first(), Some(Event::Failure(failure))
            if failure.kind == FailureKind::Billing));
    }
}

/// Checks that a grace result holds all prompts until the matching app-server completion.
#[test]
fn grace_settlement_holds_prompts_until_the_matching_completion() {
    for completion_status in [Some("failed"), Some("interrupted"), None] {
        let mut translator = attached();
        start(&mut translator, "t1");
        assert_eq!(translator.user_message("queued before grace"), []);
        feed(
            &mut translator,
            &json!({"method": "error", "params": {
                "threadId": THREAD, "turnId": "t1", "willRetry": false,
                "error": {"message": "request failed", "codexErrorInfo": "badRequest"},
            }}),
        );
        if completion_status == Some("interrupted") {
            assert!(translator.interrupt().is_some());
        }
        let outputs = translator.finish_final_error();
        assert!(
            matches!(&outputs[..], [Output::Event(Event::Failure(_)), Output::Event(Event::Result(result))]
            if result.is_error),
            "{outputs:?}"
        );
        assert_eq!(translator.user_message("queued after grace"), []);
        let Some(status) = completion_status else {
            assert_eq!(translator.ended(), []);
            continue;
        };

        let completion = |id: &str| {
            let frame = json!({"method":"turn/completed","params":{"threadId":THREAD,
                "turn":{"id":id,"status":status}}});
            wire::parse(&frame.to_string()).unwrap()
        };
        assert_eq!(translator.incoming(completion("other")), []);
        let outputs = translator.incoming(completion("t1"));
        assert!(
            matches!(&outputs[..], [Output::Send(frame)] if frame["method"] == "turn/start"
            && frame["params"]["input"][0]["text"] == "queued before grace\nqueued after grace"),
            "{outputs:?}"
        );
        assert_eq!(translator.incoming(completion("t1")), []);
    }
}
