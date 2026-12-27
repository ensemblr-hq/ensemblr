//! Tool calls: from the call to its result, and the calls a turn leaves
//! open.

use std::mem;

use serde_json::Value;

use super::{Output, Translator, build, text, tools};

impl Translator {
    /// Whether the call `call` started and hasn't finished.
    pub(super) fn is_open(&self, call: &str) -> bool {
        self.open.iter().any(|open| open == call)
    }

    /// Starts the call `call` of Pi's tool `name`, unless it started
    /// already with its assistant message.
    pub(super) fn call(&mut self, call: &str, name: &str, input: &Value, out: &mut Vec<Output>) {
        if call.is_empty() || self.is_open(call) {
            return;
        }
        let (tool, input) = tools::translate(name, input, &self.paths);
        self.open.push(call.to_owned());
        out.push(Output::Event(build::tool_use(
            &self.session,
            &self.model,
            call,
            &tool,
            input,
        )));
    }

    pub(super) fn tool_ended(&mut self, record: &Value, out: &mut Vec<Output>) {
        let call = text(record.get("toolCallId"));
        // A dialog still open for it was dismissed when the tool ended.
        self.withdraw(Some(call), out);
        let failed = record.get("isError").and_then(Value::as_bool) == Some(true);
        let content = result_text(record.pointer("/result/content"));
        self.finish(call, content.into(), failed, out);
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
        if self.is_open(call) {
            self.open.retain(|open| open != call);
            out.push(Output::Event(build::tool_result(
                &self.session,
                call,
                content,
                failed,
            )));
        }
    }

    /// Fails every call still open, with `why`.
    pub(super) fn close_open(&mut self, why: &str, out: &mut Vec<Output>) {
        for open in mem::take(&mut self.open) {
            out.push(Output::Event(build::tool_result(
                &self.session,
                &open,
                why.into(),
                true,
            )));
        }
    }
}

/// A tool result's text blocks, joined; an image is only noted.
fn result_text(content: Option<&Value>) -> String {
    let parts: Vec<String> = content
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|block| match text(block.get("type")) {
            "text" => Some(text(block.get("text")).to_owned()),
            "image" => Some(ensemblr_harness::image_note(text(block.get("mimeType")))),
            _ => None,
        })
        .collect();
    parts.join("\n")
}
