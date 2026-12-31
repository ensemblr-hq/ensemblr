//! The event shapes the items, turns and tasks are written as.

use ensemblr_harness::{
    AssistantError, AssistantMessage, ContentBlock, Event, FailureKind, HarnessFailure, Init,
    Message, UserContent, UserMessage, build,
};
use serde_json::{Map, Value, json};

use super::Translator;

/// The key of a `tool_use_result` status that says the work goes on.
const ASYNC_LAUNCHED: &str = "async_launched";

/// The start of a turn on `model`.
pub(super) fn init(session: &str, model: &str) -> Event {
    Event::Init(Init {
        session_id: session.to_owned(),
        cwd: String::new(),
        model: model.to_owned(),
        permission_mode: String::new(),
        claude_code_version: String::new(),
        tools: Vec::new(),
        mcp_servers: Vec::new(),
        slash_commands: Vec::new(),
        extra: Map::new(),
    })
}

/// The result of the call `call`; `launched` marks work that goes on.
pub(super) fn tool_result(
    session: &str,
    parent: Option<&str>,
    call: &str,
    content: Value,
    is_error: bool,
    launched: bool,
) -> Event {
    Event::User(UserMessage {
        message: UserContent {
            content: vec![ContentBlock::ToolResult {
                tool_use_id: call.to_owned(),
                content,
                is_error,
                extra: Map::new(),
            }],
            extra: Map::new(),
        },
        parent_tool_use_id: parent.map(str::to_owned),
        session_id: session.to_owned(),
        tool_use_result: launched.then(|| json!({"status": ASYNC_LAUNCHED})),
        extra: Map::new(),
    })
}

impl Translator {
    /// An answer holding `block`, carrying the current usage and window.
    pub(super) fn message(
        &self,
        id: &str,
        parent: Option<&str>,
        block: ContentBlock,
    ) -> AssistantMessage {
        let mut extra = Map::new();
        if let (None, Some(used)) = (parent, self.used) {
            extra.insert("usage".to_owned(), json!({"input_tokens": used}));
        }
        let mut message = AssistantMessage {
            message: Message {
                id: id.to_owned(),
                model: self.model.clone(),
                content: vec![block],
                stop_reason: None,
                extra,
            },
            parent_tool_use_id: parent.map(str::to_owned),
            session_id: self.session.clone(),
            error: None,
            extra: Map::new(),
        };
        if let (None, Some(window)) = (parent, self.window) {
            message.set_context_window(window);
        }
        message
    }

    /// Hands on the held answer.
    pub(super) fn flush(&mut self, out: &mut Vec<Event>) {
        if let Some(held) = self.held.take() {
            out.push(Event::Assistant(held));
        }
    }

    /// Writes down why a turn fails, then the answer the daemons already
    /// read for that reason.
    pub(super) fn fail(&self, failure: HarnessFailure, out: &mut Vec<Event>) {
        let legacy = match failure.kind {
            FailureKind::NotSignedIn => Some(build::not_signed_in(
                &self.session,
                &self.model,
                "Muse Code isn't signed in. Run `muse login`.",
            )),
            kind => legacy_error(kind).map(|error| {
                let mut answer = self.message("", None, ContentBlock::text(""));
                answer.message.content.clear();
                answer.error = Some(error);
                Event::Assistant(answer)
            }),
        };
        out.push(Event::Failure(failure));
        out.extend(legacy);
    }

    /// The turn's result, with its token counts and window.
    pub(super) fn result(
        &mut self,
        completed: bool,
        error: Option<String>,
        duration_ms: u64,
    ) -> Event {
        let mut event = build::result(
            &self.session,
            build::Ending {
                completed,
                error,
                text: self.final_text.take(),
                duration_ms,
                model: &self.model,
                window: self.window,
            },
        );
        if let Event::Result(result) = &mut event {
            let tokens = self.tokens;
            result.extra.insert(
                "usage".to_owned(),
                json!({
                    "input_tokens": tokens.input,
                    "output_tokens": tokens.output,
                    "cache_read_input_tokens": tokens.cache_read,
                    "cache_creation_input_tokens": tokens.cache_write,
                }),
            );
        }
        event
    }

    /// Records a `session/tokenUsage` count and puts it on the held answer.
    pub(super) fn token_usage(&mut self, params: &Value) {
        let count = |key: &str| {
            params
                .pointer(&format!("/usage/{key}"))
                .and_then(Value::as_u64)
                .unwrap_or(0)
        };
        self.tokens.input += count("inputTokens");
        self.tokens.output += count("outputTokens");
        self.tokens.cache_read += count("cacheReadTokens");
        self.tokens.cache_write += count("cacheWriteTokens");
        if let Some(used) = params
            .get("promptTokens")
            .and_then(Value::as_u64)
            .filter(|used| *used > 0)
        {
            self.used = Some(used);
            if let Some(held) = self.held.as_mut() {
                held.message
                    .extra
                    .insert("usage".to_owned(), json!({"input_tokens": used}));
            }
        }
    }

    /// Records the context window of a `session/contextUsage`.
    pub(super) fn context_usage(&mut self, params: &Value) {
        if let Some(window) = params
            .get("windowTokens")
            .and_then(Value::as_u64)
            .filter(|window| *window > 0)
        {
            self.window = Some(window);
            if let Some(held) = self.held.as_mut() {
                held.set_context_window(window);
            }
        }
    }
}

/// The answer error that says what `kind` says, for readers of the older shape.
const fn legacy_error(kind: FailureKind) -> Option<AssistantError> {
    match kind {
        FailureKind::RateLimit => Some(AssistantError::RateLimit),
        FailureKind::Billing => Some(AssistantError::BillingError),
        FailureKind::ProviderUnavailable => Some(AssistantError::Overloaded),
        FailureKind::Disconnected => Some(AssistantError::Disconnected),
        _ => None,
    }
}
