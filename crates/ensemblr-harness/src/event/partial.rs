//! The streaming events behind a partial message, as the Messages API
//! sends them. Each known kind keeps the fields this crate doesn't read in
//! `extra`, such as a `message_delta`'s token usage.

use serde::Deserialize;
use serde_json::{Map, Value};

use super::content::{ContentBlock, Message};

/// One streaming event of an assistant message being written.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum StreamEvent {
    /// A message starts.
    MessageStart {
        /// The message so far, without content.
        message: Message,
        /// Everything else in the event.
        #[serde(flatten)]
        extra: Map<String, Value>,
    },
    /// A content block starts.
    ContentBlockStart {
        /// The block's position in the message.
        index: usize,
        /// The block so far.
        content_block: ContentBlock,
        /// Everything else in the event.
        #[serde(flatten)]
        extra: Map<String, Value>,
    },
    /// More of a content block.
    ContentBlockDelta {
        /// The block's position in the message.
        index: usize,
        /// What it adds.
        delta: Delta,
        /// Everything else in the event.
        #[serde(flatten)]
        extra: Map<String, Value>,
    },
    /// A content block is complete.
    ContentBlockStop {
        /// The block's position in the message.
        index: usize,
        /// Everything else in the event.
        #[serde(flatten)]
        extra: Map<String, Value>,
    },
    /// The message as a whole changes, usually because the model stopped.
    MessageDelta {
        /// What changed.
        delta: MessageDelta,
        /// Everything else in the event, such as the token usage.
        #[serde(flatten)]
        extra: Map<String, Value>,
    },
    /// The message is complete.
    MessageStop {
        /// Everything else in the event.
        #[serde(flatten)]
        extra: Map<String, Value>,
    },
    /// An event this crate doesn't know, kept as it arrived.
    #[serde(untagged)]
    Other(Value),
}

/// What a [`StreamEvent::MessageDelta`] changes.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct MessageDelta {
    /// Why the model stopped, once it has.
    #[serde(default)]
    pub stop_reason: Option<String>,
    /// Everything else in the delta.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// What a [`StreamEvent::ContentBlockDelta`] adds to its block.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(tag = "type")]
pub enum Delta {
    /// More text.
    #[serde(rename = "text_delta")]
    Text {
        /// The text.
        text: String,
        /// Everything else in the delta.
        #[serde(flatten)]
        extra: Map<String, Value>,
    },
    /// More of a tool call's arguments, as a piece of a JSON string.
    #[serde(rename = "input_json_delta")]
    InputJson {
        /// The piece.
        partial_json: String,
        /// Everything else in the delta.
        #[serde(flatten)]
        extra: Map<String, Value>,
    },
    /// More reasoning.
    #[serde(rename = "thinking_delta")]
    Thinking {
        /// The reasoning.
        thinking: String,
        /// Everything else in the delta.
        #[serde(flatten)]
        extra: Map<String, Value>,
    },
    /// The signature that seals a thinking block.
    #[serde(rename = "signature_delta")]
    Signature {
        /// The signature.
        signature: String,
        /// Everything else in the delta.
        #[serde(flatten)]
        extra: Map<String, Value>,
    },
    /// A delta this crate doesn't know, kept as it arrived.
    #[serde(untagged)]
    Other(Value),
}
