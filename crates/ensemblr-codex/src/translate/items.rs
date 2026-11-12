//! Codex's thread items as the messages and tool calls Claude Code sends.
//!
//! | Codex item | Claude Code's |
//! | --- | --- |
//! | `agentMessage` | streamed text, then an assistant text block |
//! | `reasoning` | an assistant thinking block |
//! | `commandExecution` | `Bash` with the script the login shell runs |
//! | `fileChange` | per file: `Write` (add), `Edit` (update), `Bash` `rm` (delete) |
//! | `mcpToolCall` | `mcp__<server>__<tool>` |
//! | `webSearch` | `WebSearch` |
//! | `imageView` | `Read` of the picture, its result noting an image |
//! | `subAgentActivity` | `Agent`, whose thread's items name it as their parent |
//! | `contextCompaction` | the `compact_boundary` system message |

use ensemblr_harness::{ContentBlock, Event, Message, StreamEvent, SystemMessage, mcp_tool_prefix};
use serde_json::{Map, Value, json};

use super::{Open, Output, Translator, build, shell, text};

impl Translator {
    pub(super) fn item_started(&mut self, params: &Value, out: &mut Vec<Output>) {
        let Some(parent) = self.parent_of(params) else {
            return;
        };
        let item = params.get("item").unwrap_or(&Value::Null);
        let id = text(item.get("id"));
        match text(item.get("type")) {
            "agentMessage" if parent.is_none() => {
                let message = Message {
                    id: id.to_owned(),
                    model: self.model.clone(),
                    content: Vec::new(),
                    stop_reason: None,
                    extra: Map::new(),
                };
                for event in [
                    StreamEvent::MessageStart {
                        message,
                        extra: Map::new(),
                    },
                    StreamEvent::ContentBlockStart {
                        index: 0,
                        content_block: ContentBlock::text(""),
                        extra: Map::new(),
                    },
                ] {
                    out.push(Output::Event(build::partial(&self.thread, event)));
                }
            }
            "commandExecution" => {
                let input = json!({"command": shell::script(text(item.get("command")))});
                self.call(id, parent.as_deref(), "Bash", input, out);
            }
            "fileChange" => self.file_change_started(id, item, parent.as_deref(), out),
            "mcpToolCall" => {
                let server = text(item.get("server"));
                let tool = format!("{}{}", mcp_tool_prefix(server), text(item.get("tool")));
                let input = item.get("arguments").cloned().unwrap_or(json!({}));
                self.call(id, parent.as_deref(), &tool, input, out);
            }
            "webSearch" => {
                let input = json!({"query": text(item.get("query"))});
                self.call(id, parent.as_deref(), "WebSearch", input, out);
            }
            "subAgentActivity" => self.subagent_activity(id, item, parent.as_deref(), out),
            "imageView" => self.call(id, parent.as_deref(), "Read", viewed(item), out),
            _ => {}
        }
    }

    pub(super) fn item_completed(&mut self, params: &Value, out: &mut Vec<Output>) {
        let Some(parent) = self.parent_of(params) else {
            return;
        };
        let item = params.get("item").unwrap_or(&Value::Null);
        let id = text(item.get("id"));
        match text(item.get("type")) {
            "agentMessage" => {
                self.answered(params, id, text(item.get("text")), parent, item, out);
            }
            "reasoning" => self.thought(id, item, parent.as_deref(), out),
            "fileChange" => {
                let status = text(item.get("status"));
                let failed = status != "completed";
                let content = if failed {
                    format!("The change wasn't applied ({status}).")
                } else {
                    "Applied.".to_owned()
                };
                for (call, ..) in self.file_calls.remove(id).unwrap_or_default() {
                    self.finish(&call, content.clone().into(), failed, out);
                }
            }
            // Started here too when Codex sent no start for it.
            "imageView" => {
                self.call(id, parent.as_deref(), "Read", viewed(item), out);
                let note = ensemblr_harness::image_note(&media_type(text(item.get("path"))));
                self.finish(id, note.into(), false, out);
            }
            "contextCompaction" if parent.is_none() => {
                out.push(Output::Event(Event::System(SystemMessage {
                    subtype: "compact_boundary".to_owned(),
                    extra: Map::new(),
                })));
            }
            kind => {
                if let Some((content, failed)) = outcome(kind, item) {
                    self.finish(id, content, failed, out);
                }
            }
        }
    }

    /// A reasoning item, as a thinking block when it shows anything.
    fn thought(&self, id: &str, item: &Value, parent: Option<&str>, out: &mut Vec<Output>) {
        let thinking = reasoning(item);
        if thinking.is_empty() {
            return;
        }
        let block = ContentBlock::Thinking {
            thinking,
            extra: Map::new(),
        };
        let message = build::assistant(&self.thread, id, &self.model, parent, vec![block], None);
        out.push(Output::Event(Event::Assistant(message)));
    }

    /// More of the answer being written.
    pub(super) fn delta(&self, params: &Value, out: &mut Vec<Output>) {
        let delta = text(params.get("delta"));
        if delta.is_empty() {
            return;
        }
        let event = StreamEvent::ContentBlockDelta {
            index: 0,
            delta: ensemblr_harness::Delta::Text {
                text: delta.to_owned(),
                extra: Map::new(),
            },
            extra: Map::new(),
        };
        out.push(Output::Event(build::partial(&self.thread, event)));
    }

    /// A complete answer. The thread's own is held for the token count
    /// that follows it; a Subagent's goes on at once.
    fn answered(
        &mut self,
        params: &Value,
        id: &str,
        said: &str,
        parent: Option<String>,
        item: &Value,
        out: &mut Vec<Output>,
    ) {
        let content = vec![ContentBlock::text(said)];
        match parent {
            None => {
                if text(item.get("phase")) != "commentary" {
                    self.final_text = Some(said.to_owned());
                }
                let mut message =
                    build::assistant(&self.thread, id, &self.model, None, content, self.used);
                if let Some(window) = self.window {
                    message.set_context_window(window);
                }
                self.held = Some(message);
            }
            Some(parent) => {
                if let Some(thread) = params.get("threadId").and_then(Value::as_str) {
                    self.child_text.insert(thread.to_owned(), said.to_owned());
                }
                let message =
                    build::assistant(&self.thread, id, &self.model, Some(&parent), content, None);
                out.push(Output::Event(Event::Assistant(message)));
            }
        }
    }

    fn file_change_started(
        &mut self,
        id: &str,
        item: &Value,
        parent: Option<&str>,
        out: &mut Vec<Output>,
    ) {
        let changes = item
            .get("changes")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        let many = changes.len() > 1;
        let calls: Vec<(String, String, Value)> = changes
            .iter()
            .enumerate()
            .map(|(index, change)| {
                let call = if many {
                    format!("{id}:{index}")
                } else {
                    id.to_owned()
                };
                let (tool, input) = file_call(change);
                (call, tool, input)
            })
            .collect();
        if calls.is_empty() {
            return;
        }
        for (call, tool, input) in &calls {
            self.open.push(Open {
                call: call.clone(),
                parent: parent.map(str::to_owned),
                tool: tool.clone(),
                input: input.clone(),
            });
        }
        self.file_calls.insert(id.to_owned(), calls.clone());
        out.push(Output::Event(build::tool_use(
            &self.thread,
            &self.model,
            parent,
            calls,
        )));
    }

    fn subagent_activity(
        &mut self,
        id: &str,
        item: &Value,
        parent: Option<&str>,
        out: &mut Vec<Output>,
    ) {
        let thread = text(item.get("agentThreadId"));
        if thread.is_empty() {
            return;
        }
        match text(item.get("kind")) {
            "started" if !self.children.contains_key(thread) => {
                let path = text(item.get("agentPath"));
                let name = path.rsplit('/').next().unwrap_or(path);
                let input = json!({"description": name, "prompt": "", "subagent_type": "codex"});
                self.call(id, parent, "Agent", input, out);
                self.children.insert(thread.to_owned(), id.to_owned());
            }
            kind @ ("completed" | "interrupted") => {
                let Some(call) = self.children.get(thread).cloned() else {
                    return;
                };
                let said = self.child_text.remove(thread).unwrap_or_default();
                let interrupted = kind == "interrupted";
                let content = if interrupted {
                    "The Subagent was interrupted.".to_owned()
                } else {
                    said
                };
                self.finish(&call, content.into(), interrupted, out);
            }
            _ => {}
        }
    }

    /// Starts the call `call` of `tool`, unless it started already: a
    /// request for approval can come before its item.
    pub(super) fn call(
        &mut self,
        call: &str,
        parent: Option<&str>,
        tool: &str,
        input: Value,
        out: &mut Vec<Output>,
    ) {
        if self.open.iter().any(|open| open.call == call) {
            return;
        }
        self.open.push(Open {
            call: call.to_owned(),
            parent: parent.map(str::to_owned),
            tool: tool.to_owned(),
            input: input.clone(),
        });
        out.push(Output::Event(build::tool_use(
            &self.thread,
            &self.model,
            parent,
            vec![(call.to_owned(), tool.to_owned(), input)],
        )));
    }

    /// The result of the open call `call`. A call that isn't open was
    /// never handed on, so its result isn't either.
    pub(super) fn finish(
        &mut self,
        call: &str,
        content: Value,
        failed: bool,
        out: &mut Vec<Output>,
    ) {
        let Some(index) = self.open.iter().position(|open| open.call == call) else {
            return;
        };
        let open = self.open.remove(index);
        out.push(Output::Event(build::tool_results(
            &self.thread,
            open.parent.as_deref(),
            vec![build::tool_result(call, content, failed)],
        )));
    }
}

/// A viewed picture as the `Read` it stands for.
fn viewed(item: &Value) -> Value {
    json!({"file_path": text(item.get("path"))})
}

/// The media type of the picture at `path`, by its extension.
fn media_type(path: &str) -> String {
    let extension = path
        .rsplit_once('.')
        .map_or("", |(_, extension)| extension)
        .to_ascii_lowercase();
    match extension.as_str() {
        "jpg" | "jpeg" => "image/jpeg".to_owned(),
        "svg" => "image/svg+xml".to_owned(),
        "" => "image".to_owned(),
        other => format!("image/{other}"),
    }
}

/// What a finished tool item of `kind` returned, and whether it failed;
/// `None` for an item that is no tool call.
fn outcome(kind: &str, item: &Value) -> Option<(Value, bool)> {
    let status = text(item.get("status"));
    match kind {
        "commandExecution" => {
            let output = text(item.get("aggregatedOutput")).to_owned();
            let exit = item.get("exitCode").and_then(Value::as_i64);
            let failed = status != "completed" || exit.is_some_and(|code| code != 0);
            let content = match (status, exit) {
                ("declined", _) => "The user didn't allow this command.".to_owned(),
                (_, Some(code)) if code != 0 && output.trim().is_empty() => {
                    format!("Exited with code {code}.")
                }
                _ => output,
            };
            Some((content.into(), failed))
        }
        "mcpToolCall" => {
            let error = item.pointer("/error/message").and_then(Value::as_str);
            let content = error.map_or_else(
                || {
                    item.pointer("/result/content")
                        .cloned()
                        .unwrap_or(Value::Array(Vec::new()))
                },
                Value::from,
            );
            Some((content, error.is_some() || status == "failed"))
        }
        "webSearch" => {
            let query = text(item.get("query"));
            let content = item
                .get("results")
                .filter(|results| !results.is_null())
                .map_or_else(
                    || format!("Searched the web for “{query}”.").into(),
                    |results| results.to_string().into(),
                );
            Some((content, false))
        }
        _ => None,
    }
}

/// The tool and arguments a file change stands for. A delete is a `Bash`
/// `rm`, so approval sorts it as the permanent delete it is.
fn file_call(change: &Value) -> (String, Value) {
    let path = text(change.get("path"));
    let diff = text(change.get("diff"));
    match text(change.pointer("/kind/type")) {
        "add" => (
            "Write".to_owned(),
            json!({"file_path": path, "content": diff}),
        ),
        "delete" => (
            "Bash".to_owned(),
            json!({
                "command": format!("rm -- {}", shell::quote(path)),
                "description": "Codex deletes this file with a patch.",
            }),
        ),
        _ => {
            let moved = change
                .pointer("/kind/move_path")
                .and_then(Value::as_str)
                .filter(|moved| !moved.is_empty());
            let mut input = json!({"file_path": moved.unwrap_or(path), "diff": diff});
            if let (Some(_), Some(input)) = (moved, input.as_object_mut()) {
                input.insert("moved_from".to_owned(), path.into());
            }
            ("Edit".to_owned(), input)
        }
    }
}

/// What a reasoning item shows: its summary, or its text when it has none.
fn reasoning(item: &Value) -> String {
    let parts = |field: &str| -> Vec<String> {
        item.get(field)
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|part| {
                part.as_str()
                    .or_else(|| part.get("text").and_then(Value::as_str))
                    .map(str::to_owned)
            })
            .filter(|part| !part.trim().is_empty())
            .collect()
    };
    let summary = parts("summary");
    if summary.is_empty() {
        parts("content").join("\n\n")
    } else {
        summary.join("\n\n")
    }
}
