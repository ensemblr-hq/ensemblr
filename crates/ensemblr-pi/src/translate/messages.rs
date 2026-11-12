//! The assistant's messages: what is written, streamed and finished.

use ensemblr_harness::{ContentBlock, Delta, Event, Message, StreamEvent};
use serde_json::{Map, Value, json};

use super::{Open, Output, Translator, Turn, build, text, tools};

impl Translator {
    pub(super) fn message_started(&mut self, record: &Value, out: &mut Vec<Output>) {
        let message = record.get("message").unwrap_or(&Value::Null);
        if text(message.get("role")) != "assistant" || matches!(self.turn, Turn::Idle) {
            return;
        }
        self.messages += 1;
        self.writing = format!("pi-{}-{}", self.session, self.messages);
        let start = StreamEvent::MessageStart {
            message: Message {
                id: self.writing.clone(),
                model: self.model.clone(),
                content: Vec::new(),
                stop_reason: None,
                extra: Map::new(),
            },
            extra: Map::new(),
        };
        out.push(Output::Event(build::partial(&self.session, start)));
    }

    /// More of the answer being written. Only text streams: the daemon
    /// shows nothing else while it's written.
    pub(super) fn message_update(&self, record: &Value, out: &mut Vec<Output>) {
        let update = record.get("assistantMessageEvent").unwrap_or(&Value::Null);
        let index = update
            .get("contentIndex")
            .and_then(Value::as_u64)
            .and_then(|index| usize::try_from(index).ok())
            .unwrap_or(0);
        let event = match text(update.get("type")) {
            "text_start" => StreamEvent::ContentBlockStart {
                index,
                content_block: ContentBlock::text(""),
                extra: Map::new(),
            },
            "text_delta" => {
                let delta = text(update.get("delta"));
                if delta.is_empty() {
                    return;
                }
                StreamEvent::ContentBlockDelta {
                    index,
                    delta: Delta::Text {
                        text: delta.to_owned(),
                        extra: Map::new(),
                    },
                    extra: Map::new(),
                }
            }
            _ => return,
        };
        out.push(Output::Event(build::partial(&self.session, event)));
    }

    pub(super) fn message_ended(&mut self, record: &Value, out: &mut Vec<Output>) {
        let message = record.get("message").unwrap_or(&Value::Null);
        self.run.time(message);
        match text(message.get("role")) {
            "user" => self.replay(out),
            "assistant" => self.answered(message, out),
            // Tool results come with `tool_execution_end`; system,
            // custom, bash and summary messages aren't the conversation's.
            _ => {}
        }
    }

    /// A complete assistant message: its text, thinking and tool calls.
    pub(super) fn answered(&mut self, message: &Value, out: &mut Vec<Output>) {
        let provider = text(message.get("provider"));
        let model = text(message.get("model"));
        if !provider.is_empty() && !model.is_empty() {
            self.model = format!("{provider}/{model}");
        }
        let mut content = Vec::new();
        let mut said = Vec::new();
        let mut calls = Vec::new();
        for block in message
            .get("content")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            match text(block.get("type")) {
                "text" => {
                    let written = text(block.get("text"));
                    if !written.trim().is_empty() {
                        said.push(written.to_owned());
                        content.push(ContentBlock::text(written));
                    }
                }
                "thinking" => {
                    let thought = text(block.get("thinking"));
                    let redacted = block.get("redacted").and_then(Value::as_bool) == Some(true);
                    if !redacted && !thought.trim().is_empty() {
                        content.push(ContentBlock::Thinking {
                            thinking: thought.to_owned(),
                            extra: Map::new(),
                        });
                    }
                }
                "toolCall" => {
                    let call = text(block.get("id")).to_owned();
                    let input = block.get("arguments").cloned().unwrap_or(json!({}));
                    let (tool, input) =
                        tools::translate(text(block.get("name")), &input, &self.paths);
                    calls.push(call.clone());
                    content.push(ContentBlock::ToolUse {
                        id: call,
                        name: tool,
                        input,
                        extra: Map::new(),
                    });
                }
                _ => {}
            }
        }
        if !said.is_empty() {
            self.run.text = Some(said.join("\n\n"));
        }
        if text(message.get("stopReason")) == "error" {
            let error = text(message.get("errorMessage"));
            self.run.error = Some(if error.is_empty() {
                "The model's request failed.".to_owned()
            } else {
                error.to_owned()
            });
            self.signed_out(error, out);
        } else {
            // A retry that went through clears the failure before it.
            self.run.error = None;
        }
        if content.is_empty() {
            return;
        }
        for call in calls {
            if !self.is_open(&call) {
                self.open.push(Open { call });
            }
        }
        let usage = message.get("usage").and_then(build::usage);
        let mut answer =
            build::assistant(&self.session, &self.writing, &self.model, content, usage);
        if let Some(window) = self.windows.get(&self.model) {
            answer.set_context_window(*window);
        }
        out.push(Output::Event(Event::Assistant(answer)));
    }

    /// The message that says a provider rejected Pi's credentials, when
    /// `error` says so.
    pub(super) fn signed_out(&self, error: &str, out: &mut Vec<Output>) {
        if !rejected_credentials(error) {
            return;
        }
        let provider = self
            .model
            .split_once('/')
            .map_or("its provider", |(provider, _)| provider);
        out.push(Output::Event(build::not_signed_in(
            &self.session,
            &self.model,
            &format!("Pi couldn't sign in to {provider}: {error}"),
        )));
    }
}

/// Whether an error says the provider rejected Pi's credentials, or Pi
/// has none for it.
fn rejected_credentials(error: &str) -> bool {
    let error = error.to_lowercase();
    ["401", "unauthorized", "api key", "api_key"]
        .iter()
        .any(|sign| error.contains(sign))
}
