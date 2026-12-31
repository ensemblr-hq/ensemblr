//! Turn items to events.

use ensemblr_harness::{
    BRANCH_POINT, CompactionPhase, ContentBlock, Delta, Event, Message, StreamEvent, SystemMessage,
    build,
};
use serde_json::{Map, Value, json};

use super::{Open, Translator, events, string, tools};

impl Translator {
    /// An item that started or changed: streamed answers open their stream,
    /// tool calls are announced and backgrounded ones are reported, and
    /// subagents are tracked.
    pub(super) fn item_changed(&mut self, params: &Value, out: &mut Vec<Event>) {
        let Some(item) = params.get("item") else {
            return;
        };
        let id = string(item, "itemId");
        match string(item, "kind") {
            "agentMessage" if self.started.insert(id.to_owned()) => {
                self.open_stream(id, ContentBlock::text(""), out);
            }
            "reasoning" if self.started.insert(id.to_owned()) => {
                let block = ContentBlock::Thinking {
                    thinking: String::new(),
                    extra: Map::new(),
                };
                self.open_stream(id, block, out);
            }
            "toolCall" => {
                self.call(item, None, out);
                self.background(item, out);
            }
            "compaction" if self.started.insert(id.to_owned()) => {
                out.push(Event::Compaction(CompactionPhase::Started));
            }
            "subagent" => self.subagent(item, out),
            _ => {}
        }
    }

    /// An item that finished. A repeat of one already translated says nothing.
    pub(super) fn item_completed(&mut self, params: &Value, out: &mut Vec<Event>) {
        let Some(item) = params.get("item") else {
            return;
        };
        let id = string(item, "itemId").to_owned();
        if !self.completed.insert(id.clone()) {
            return;
        }
        match string(item, "kind") {
            "userMessage" => self.replayed(item, out),
            "agentMessage" => {
                let text = string(item, "text");
                if !text.is_empty() {
                    self.final_text = Some(text.to_owned());
                    let message = self.message(&id, None, ContentBlock::text(text));
                    self.held = Some(message);
                }
            }
            "reasoning" => self.thought(item, None, out),
            "toolCall" => self.call_completed(item, None, out),
            "compaction" => {
                if !matches!(string(item, "outcome"), "failed" | "cancelled" | "noop") {
                    self.used = item.get("tokensAfter").and_then(Value::as_u64);
                }
                compacted(item, &self.session, out);
            }
            "subagent" => self.subagent(item, out),
            "subagentResult" => self.subagent_result(item, out),
            "backgroundTerminalCompletion" => self.background_completion(item, out),
            "hookRun" | "skillRead" | "reminderChild" | "toolCallArguments" => {}
            _ => out.push(Event::Unknown(item.clone())),
        }
    }

    /// A piece of an answer or a thought still being written.
    pub(super) fn delta(&mut self, params: &Value, out: &mut Vec<Event>) {
        let field = string(params, "field");
        let text = string(params, "delta").to_owned();
        let delta = if field == "text" {
            Delta::Text {
                text,
                extra: Map::new(),
            }
        } else if field.starts_with("summary") {
            Delta::Thinking {
                thinking: text,
                extra: Map::new(),
            }
        } else {
            return;
        };
        out.push(self.partial(StreamEvent::ContentBlockDelta {
            index: 0,
            delta,
            extra: Map::new(),
        }));
    }

    /// The events of an item of a subagent's transcript, under its `Agent`
    /// call `parent`.
    pub(super) fn child(&mut self, item: &Value, parent: &str, out: &mut Vec<Event>) {
        let id = string(item, "itemId").to_owned();
        if !self.completed.insert(id.clone()) {
            return;
        }
        match string(item, "kind") {
            "agentMessage" => {
                let text = string(item, "text");
                if !text.is_empty() {
                    self.work.say(parent, text);
                    out.push(Event::Assistant(self.message(
                        &id,
                        Some(parent),
                        ContentBlock::text(text),
                    )));
                }
            }
            "reasoning" => self.thought(item, Some(parent), out),
            "toolCall" => self.call_completed(item, Some(parent), out),
            _ => {}
        }
    }

    /// A partial event of this session's stream.
    fn partial(&self, event: StreamEvent) -> Event {
        build::partial(&self.session, event)
    }

    /// Opens a streamed message of `id` with the empty `block`.
    fn open_stream(&mut self, id: &str, block: ContentBlock, out: &mut Vec<Event>) {
        let message = Message {
            id: id.to_owned(),
            model: self.model.clone(),
            content: Vec::new(),
            stop_reason: None,
            extra: Map::new(),
        };
        out.push(self.partial(StreamEvent::MessageStart {
            message,
            extra: Map::new(),
        }));
        out.push(self.partial(StreamEvent::ContentBlockStart {
            index: 0,
            content_block: block,
            extra: Map::new(),
        }));
    }

    /// Replays the sent message `item` echoes, naming where a branch at it
    /// forks. A message Muse wrote itself has no sent twin and is skipped.
    fn replayed(&mut self, item: &Value, out: &mut Vec<Event>) {
        let command = string(item, "commandId");
        let Some(at) = self.sent.iter().position(|sent| sent.command == command) else {
            return;
        };
        let sent = self.sent.remove(at);
        out.push(self.kept_replay(&sent.text));
    }

    /// Replays kept `text` with the current previous model turn as its branch point.
    pub(super) fn kept_replay(&self, text: &str) -> Event {
        let mut event = build::replay(&self.session, text);
        if let (Event::User(user), Some(turn)) = (&mut event, &self.previous_turn) {
            user.extra.insert(BRANCH_POINT.to_owned(), json!(turn));
        }
        event
    }

    /// A finished thought, if it says anything.
    fn thought(&mut self, item: &Value, parent: Option<&str>, out: &mut Vec<Event>) {
        let mut parts: Vec<&str> = item
            .get("summary")
            .and_then(Value::as_array)
            .map(|parts| parts.iter().filter_map(Value::as_str).collect())
            .unwrap_or_default();
        parts.push(string(item, "text"));
        parts.retain(|part| !part.is_empty());
        if parts.is_empty() {
            return;
        }
        let block = ContentBlock::Thinking {
            thinking: parts.join("\n\n"),
            extra: Map::new(),
        };
        out.push(Event::Assistant(self.message(
            string(item, "itemId"),
            parent,
            block,
        )));
    }

    /// Announces the tool call `item` once.
    fn call(&mut self, item: &Value, parent: Option<&str>, out: &mut Vec<Event>) {
        let id = string(item, "itemId").to_owned();
        if !self.started.insert(id.clone()) {
            return;
        }
        let tool = string(item, "tool");
        let args = arguments(item);
        let (name, input) = tools::canonical(tool, &args, &self.working_directory);
        self.work.remember(item, &id);
        let block = ContentBlock::ToolUse {
            id: id.clone(),
            name,
            input,
            extra: Map::new(),
        };
        out.push(Event::Assistant(self.message(&id, parent, block)));
        self.open.push(Open {
            call: id,
            parent: parent.map(str::to_owned),
        });
    }

    /// The result of the finished call `item`; a backgrounded one ends its task.
    fn call_completed(&mut self, item: &Value, parent: Option<&str>, out: &mut Vec<Event>) {
        self.call(item, parent, out);
        let id = string(item, "itemId");
        if self.work.is_backgrounded(id) {
            self.background_ended(item, out);
            return;
        }
        self.open.retain(|open| open.call != id);
        let (content, is_error) = outcome(item);
        let spawned = self.work.spawned(item);
        out.push(events::tool_result(
            &self.session,
            parent,
            id,
            content,
            is_error,
            spawned.is_some() && !is_error,
        ));
        if let Some(subagent) = spawned {
            self.subagent_started(&subagent, out);
        }
    }
}

/// A finished compaction: the boundary, or why there is none.
fn compacted(item: &Value, session: &str, out: &mut Vec<Event>) {
    let text = item
        .get("failureReason")
        .and_then(Value::as_str)
        .map(str::to_owned);
    out.push(match string(item, "outcome") {
        "failed" => Event::Compaction(CompactionPhase::Failed { text }),
        "cancelled" | "noop" => Event::Compaction(CompactionPhase::Cancelled),
        _ => {
            let mut extra = Map::new();
            extra.insert("session_id".to_owned(), json!(session));
            let mut metadata = Map::new();
            for (key, field) in [
                ("tokensBefore", "pre_tokens"),
                ("tokensAfter", "post_tokens"),
            ] {
                if let Some(tokens) = item.get(key) {
                    metadata.insert(field.to_owned(), tokens.clone());
                }
            }
            extra.insert("compact_metadata".to_owned(), Value::Object(metadata));
            Event::System(SystemMessage {
                subtype: "compact_boundary".to_owned(),
                extra,
            })
        }
    });
}

/// The arguments of a tool call item, which Muse sends as a JSON string.
pub(super) fn arguments(item: &Value) -> Value {
    match item.get("args") {
        Some(Value::String(args)) => serde_json::from_str(args).unwrap_or(Value::Null),
        Some(args) => args.clone(),
        None => Value::Null,
    }
}

/// What a finished call says and whether it failed. A shell's output is read
/// out of its JSON envelope.
fn outcome(item: &Value) -> (Value, bool) {
    let visible = string(item, "visibleOutput");
    let envelope: Option<Value> = (string(item, "tool") == "bash")
        .then(|| serde_json::from_str(visible).ok())
        .flatten();
    let failed_exit = envelope
        .as_ref()
        .and_then(|envelope| envelope.get("exit_code"))
        .and_then(Value::as_i64)
        .is_some_and(|code| code != 0);
    let output = envelope
        .as_ref()
        .and_then(|envelope| envelope.get("output"))
        .and_then(Value::as_str)
        .unwrap_or(visible);
    let failed = string(item, "status") != "completed";
    let content = match item.get("failureReason").and_then(Value::as_str) {
        Some(reason) if failed && output.is_empty() => reason.to_owned(),
        Some(reason) if failed => format!("{output}\n{reason}"),
        _ => output.to_owned(),
    };
    (content.into(), failed || failed_exit)
}
