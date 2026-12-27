//! The translator's phase 6 mechanisms: Steers, branch points on replays,
//! rate limits and the kind of a failed turn. `usage_limit.jsonl` was
//! written from codex-cli 0.163.0's JSON schema, not recorded.

use ensemblr_harness::{AssistantError, ContentBlock, Event, FailureKind, SessionError, Turns};
use serde_json::{Value, json};

use super::{Output, Translator};
use crate::wire;

pub(super) const THREAD: &str = "01a15d9d-9385-7c73-9d4b-e17628db38e0";

/// Returns a translator attached to [`THREAD`] with full access.
pub(super) fn translator() -> Translator {
    let mut translator = Translator::new(None, json!({"type": "dangerFullAccess"}));
    translator.attach(THREAD.to_owned(), "gpt-sol".to_owned());
    translator
}

fn turn(translator: &mut Translator, method: &str, id: &str, status: &str) -> Vec<Event> {
    let line = json!({"method": method, "params": {
        "threadId": THREAD,
        "turn": {"id": id, "status": status},
    }});
    events(translator.incoming(wire::parse(&line.to_string()).unwrap()))
}

fn events(outputs: Vec<Output>) -> Vec<Event> {
    outputs
        .into_iter()
        .filter_map(|output| match output {
            Output::Event(event) => Some(event),
            Output::Send(_) => None,
        })
        .collect()
}

/// The branch point of the one replay among `events`.
fn branch_point(events: &[Event]) -> Option<String> {
    let mut replays = events.iter().filter_map(|event| match event {
        Event::User(message) if message.is_replay() => Some(message),
        _ => None,
    });
    let replay = replays.next().expect("no replay");
    assert!(replays.next().is_none());
    replay.branch_point().map(str::to_owned)
}

#[test]
fn a_replay_names_the_turn_before_it_as_where_a_branch_forks() {
    let mut translator = translator();

    translator.user_message("one");
    let first = turn(&mut translator, "turn/started", "t1", "inProgress");
    turn(&mut translator, "turn/completed", "t1", "completed");
    translator.user_message("two");
    let second = turn(&mut translator, "turn/started", "t2", "inProgress");

    assert_eq!(branch_point(&first), None);
    assert_eq!(branch_point(&second).as_deref(), Some("t1"));
}

#[test]
fn a_resumed_thread_branches_after_its_last_turn() {
    let mut translator = translator();
    translator.set_previous_turn(Some("t9".to_owned()));

    translator.user_message("again");
    let started = turn(&mut translator, "turn/started", "t10", "inProgress");

    assert_eq!(branch_point(&started).as_deref(), Some("t9"));
}

#[test]
fn only_a_running_turn_takes_a_steer() {
    let mut translator = translator();

    assert!(translator.steer("idle").unwrap().is_none());
    translator.user_message("one");
    assert!(matches!(
        translator.steer("too soon"),
        Err(SessionError::Refused(_))
    ));
    turn(&mut translator, "turn/started", "t1", "inProgress");
    let (_, request) = translator.steer("more").unwrap().unwrap();
    let steered = translator.replay("more");

    assert_eq!(request["method"], "turn/steer");
    assert_eq!(
        request["params"],
        json!({
            "threadId": THREAD,
            "expectedTurnId": "t1",
            "input": [{"type": "text", "text": "more", "text_elements": []}],
        })
    );
    let Event::User(replay) = steered else {
        panic!("{steered:?}")
    };
    assert!(replay.is_replay() && replay.was_kept());
}

#[test]
fn a_turn_over_the_usage_limit_reports_the_limits_and_fails_as_rate_limited() {
    let fixture = include_str!("../../tests/fixtures/usage_limit.jsonl");
    let lines: Vec<&str> = fixture.lines().filter(|line| !line.is_empty()).collect();
    let first: Value = serde_json::from_str(lines[0]).unwrap();
    let mut translator = Translator::new(None, json!({"type": "dangerFullAccess"}));
    translator.attach(
        first["params"]["threadId"].as_str().unwrap().to_owned(),
        "gpt-sol".to_owned(),
    );
    translator.user_message("hi");

    let events: Vec<Event> = lines
        .into_iter()
        .flat_map(|line| events(translator.incoming(wire::parse(line).unwrap())))
        .collect();

    let limits: Vec<_> = events
        .iter()
        .filter_map(|event| match event {
            Event::RateLimit(limit) => Some((limit.window.as_deref(), limit.status.as_str())),
            _ => None,
        })
        .collect();
    assert_eq!(
        limits,
        [
            (Some("five_hour"), "rejected"),
            (Some("seven_day"), "allowed")
        ]
    );
    let [
        ..,
        Event::Failure(failure),
        Event::Assistant(answer),
        Event::Result(result),
    ] = &events[..]
    else {
        panic!("{events:?}")
    };
    assert_eq!(failure.kind, FailureKind::RateLimit);
    assert_eq!(answer.error, Some(AssistantError::RateLimit));
    assert!(
        !answer
            .message
            .content
            .iter()
            .any(|block| matches!(block, ContentBlock::Text { .. }))
    );
    assert!(result.is_error);
    assert!(
        result.errors[0].contains("usage limit"),
        "{:?}",
        result.errors
    );
}

#[test]
fn a_turn_signed_out_of_codex_still_says_so_and_nothing_else() {
    let mut translator = translator();
    translator.user_message("hi");
    turn(&mut translator, "turn/started", "t1", "inProgress");
    let line = json!({"method": "turn/completed", "params": {"threadId": THREAD, "turn": {
        "id": "t1",
        "status": "failed",
        "error": {"message": "401", "codexErrorInfo": {"httpConnectionFailed": {"httpStatusCode": 401}}},
    }}});

    let ended = events(translator.incoming(wire::parse(&line.to_string()).unwrap()));

    let errors: Vec<_> = ended
        .iter()
        .filter_map(|event| match event {
            Event::Assistant(answer) => answer.error.clone(),
            _ => None,
        })
        .collect();
    assert_eq!(errors, [AssistantError::AuthenticationFailed]);
}
