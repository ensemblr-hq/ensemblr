//! The [`Event`]s every Harness's translator builds the same way: the
//! replay of what the user sent, a piece of an answer being written, and
//! the end of a turn.

use serde_json::{Map, Value, json};

use crate::event::{
    AssistantError, AssistantMessage, ContentBlock, Event, Message, PartialMessage, ResultSubtype,
    StreamEvent, TurnResult, UNTAKEN, UserContent, UserMessage,
};

/// The replay that says a Harness took `text`, as `--replay-user-messages`
/// makes Claude Code say it.
#[must_use]
pub fn replay(session: &str, text: &str) -> Event {
    replay_marked(session, text, &["isReplay"])
}

/// The replay that ends the wait for `text` when the Harness refused it or
/// never put it in its conversation: the daemon treats the message as
/// taken, but not as proof the Harness keeps a session to resume
/// ([`UserMessage::was_kept`]).
#[must_use]
pub fn untaken_replay(session: &str, text: &str) -> Event {
    replay_marked(session, text, &["isReplay", UNTAKEN])
}

/// A replay of `text` with each of `marks` set to `true`.
fn replay_marked(session: &str, text: &str, marks: &[&str]) -> Event {
    let extra: Map<String, Value> = marks
        .iter()
        .map(|mark| ((*mark).to_owned(), Value::Bool(true)))
        .collect();
    Event::User(UserMessage {
        message: UserContent {
            content: vec![ContentBlock::text(text)],
            extra: Map::new(),
        },
        parent_tool_use_id: None,
        session_id: session.to_owned(),
        tool_use_result: None,
        extra,
    })
}

/// A piece of the answer still being written.
#[must_use]
pub fn partial(session: &str, event: StreamEvent) -> Event {
    Event::Partial(PartialMessage {
        event,
        parent_tool_use_id: None,
        session_id: session.to_owned(),
        extra: Map::new(),
    })
}

/// The message that says the user isn't signed in, the way Claude Code
/// says it: the daemon offers to sign in on it.
#[must_use]
pub fn not_signed_in(session: &str, model: &str, text: &str) -> Event {
    Event::Assistant(AssistantMessage {
        message: Message {
            id: String::new(),
            model: model.to_owned(),
            content: vec![ContentBlock::text(text)],
            stop_reason: None,
            extra: Map::new(),
        },
        parent_tool_use_id: None,
        session_id: session.to_owned(),
        error: Some(AssistantError::AuthenticationFailed),
        extra: Map::new(),
    })
}

/// How a turn ended.
#[derive(Debug, Clone)]
pub struct Ending<'a> {
    /// Whether it finished, as opposed to failing or being interrupted.
    pub completed: bool,
    /// What went wrong, for a turn that failed.
    pub error: Option<String>,
    /// Its final answer.
    pub text: Option<String>,
    /// How long it took.
    pub duration_ms: u64,
    /// The model it ran on.
    pub model: &'a str,
    /// That model's context window, once the Harness said it.
    pub window: Option<u64>,
}

/// The end of a turn.
#[must_use]
pub fn result(session: &str, ending: Ending<'_>) -> Event {
    let mut extra = Map::new();
    if let Some(window) = ending.window {
        extra.insert(
            "modelUsage".to_owned(),
            json!({ending.model: {"contextWindow": window}}),
        );
    }
    Event::Result(TurnResult {
        subtype: if ending.completed {
            ResultSubtype::Success
        } else {
            ResultSubtype::ErrorDuringExecution
        },
        is_error: !ending.completed,
        result: ending.text,
        session_id: session.to_owned(),
        num_turns: 1,
        duration_ms: ending.duration_ms,
        total_cost_usd: 0.0,
        stop_reason: None,
        errors: ending.error.into_iter().collect(),
        local_command: None,
        extra,
    })
}

#[cfg(test)]
mod tests {
    use super::{replay, untaken_replay};
    use crate::event::Event;

    #[test]
    fn an_untaken_replay_is_a_replay_that_proves_no_session() {
        let (Event::User(kept), Event::User(untaken)) =
            (replay("s", "hello"), untaken_replay("s", "hello"))
        else {
            panic!("replays are user messages");
        };

        assert!(kept.is_replay() && kept.was_kept());
        assert!(untaken.is_replay() && !untaken.was_kept());
        assert_eq!(kept.message, untaken.message);
    }
}
