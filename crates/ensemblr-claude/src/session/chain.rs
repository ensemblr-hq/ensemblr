//! Where a branch at a prompt forks (phase 6, D7): the `uuid` of the last
//! top-level message before the prompt's replay, which
//! `--resume-session-at` keeps up to and including.

use ensemblr_harness::{BRANCH_POINT, Event};
use serde_json::{Map, Value};

/// The last chain entry Claude Code wrote at the top level.
#[derive(Debug, Default)]
pub(super) struct Chain {
    last: Option<String>,
}

impl Chain {
    /// Stamps a replay with the entry before it, then remembers `event`'s
    /// own if it is a top-level message. A Subagent's messages aren't in
    /// the conversation a fork keeps; a result or a stream event isn't a
    /// chain entry. A result is stamped with the last entry too: a branch
    /// at the next prompt forks there if this process is gone by then, as
    /// after a restart, when the next process has seen no entry yet.
    pub(super) fn note(&mut self, event: &mut Event) {
        let extra = match event {
            Event::Result(result) => {
                if let Some(point) = &self.last {
                    result
                        .extra
                        .insert(BRANCH_POINT.to_owned(), Value::String(point.clone()));
                }
                return;
            }
            Event::Assistant(message) if message.parent_tool_use_id.is_none() => &mut message.extra,
            Event::User(message) if message.parent_tool_use_id.is_none() => {
                if message.is_replay()
                    && let Some(point) = &self.last
                {
                    message
                        .extra
                        .insert(BRANCH_POINT.to_owned(), Value::String(point.clone()));
                }
                &mut message.extra
            }
            _ => return,
        };
        if let Some(uuid) = uuid(extra) {
            self.last = Some(uuid);
        }
    }
}

fn uuid(extra: &Map<String, Value>) -> Option<String> {
    extra.get("uuid").and_then(Value::as_str).map(str::to_owned)
}

#[cfg(test)]
mod tests {
    use ensemblr_harness::Event;
    use serde_json::{Value, json};

    use super::Chain;

    fn event(value: &Value) -> Event {
        let mut object = value.as_object().unwrap().clone();
        let kind = object.remove("type").unwrap();
        let value = Value::Object(object);
        match kind.as_str().unwrap() {
            "assistant" => Event::Assistant(serde_json::from_value(value).unwrap()),
            "user" => Event::User(serde_json::from_value(value).unwrap()),
            "result" => Event::Result(serde_json::from_value(value).unwrap()),
            _ => Event::Unknown(value),
        }
    }

    fn assistant(uuid: &str, parent: Option<&str>) -> Event {
        event(&json!({
            "type": "assistant",
            "message": {"id": "m", "model": "haiku", "content": [{"type": "text", "text": "hi"}]},
            "parent_tool_use_id": parent,
            "uuid": uuid,
        }))
    }

    fn replay(uuid: &str) -> Event {
        event(&json!({
            "type": "user",
            "message": {"role": "user", "content": [{"type": "text", "text": "next"}]},
            "parent_tool_use_id": null,
            "isReplay": true,
            "uuid": uuid,
        }))
    }

    fn point(event: &Event) -> Option<&str> {
        match event {
            Event::User(message) => message.branch_point(),
            Event::Result(result) => result.branch_point(),
            _ => None,
        }
    }

    #[test]
    fn a_replay_forks_after_the_last_top_level_message_before_it() {
        let mut chain = Chain::default();
        let mut first = replay("prompt-1");
        chain.note(&mut first);
        chain.note(&mut assistant("answer-1", None));
        chain.note(&mut assistant("subagent", Some("toolu_1")));
        let mut second = replay("prompt-2");
        chain.note(&mut second);
        let mut merged = replay("prompt-3");
        chain.note(&mut merged);

        assert_eq!(point(&first), None);
        assert_eq!(point(&second), Some("answer-1"));
        assert_eq!(point(&merged), Some("prompt-2"));
    }

    #[test]
    fn a_result_names_the_last_top_level_message_for_the_next_prompt() {
        let result = || event(&json!({"type": "result", "subtype": "success", "session_id": "s"}));
        let mut chain = Chain::default();
        let mut before = result();
        chain.note(&mut before);
        chain.note(&mut replay("prompt-1"));
        chain.note(&mut assistant("answer-1", None));
        chain.note(&mut assistant("subagent", Some("toolu_1")));
        let mut ended = result();
        chain.note(&mut ended);

        assert_eq!(point(&before), None);
        assert_eq!(point(&ended), Some("answer-1"));
    }
}
