//! The streaming events behind a partial message, as the Messages API
//! sends them. Each known kind keeps the fields this crate doesn't read in
//! `extra`, such as a `message_delta`'s token usage.

use serde::{Deserialize, Deserializer};
use serde_json::{Map, Value};

use super::content::{ContentBlock, Message};
use super::known_or_raw;

/// One streaming event of an assistant message being written.
#[derive(Debug, Clone, PartialEq)]
pub enum StreamEvent {
    /// A message starts.
    MessageStart {
        /// The message so far, without content.
        message: Message,
        /// Everything else in the event.
        extra: Map<String, Value>,
    },
    /// A content block starts.
    ContentBlockStart {
        /// The block's position in the message.
        index: usize,
        /// The block so far.
        content_block: ContentBlock,
        /// Everything else in the event.
        extra: Map<String, Value>,
    },
    /// More of a content block.
    ContentBlockDelta {
        /// The block's position in the message.
        index: usize,
        /// What it adds.
        delta: Delta,
        /// Everything else in the event.
        extra: Map<String, Value>,
    },
    /// A content block is complete.
    ContentBlockStop {
        /// The block's position in the message.
        index: usize,
        /// Everything else in the event.
        extra: Map<String, Value>,
    },
    /// The message as a whole changes, usually because the model stopped.
    MessageDelta {
        /// What changed.
        delta: MessageDelta,
        /// Everything else in the event, such as the token usage.
        extra: Map<String, Value>,
    },
    /// The message is complete.
    MessageStop {
        /// Everything else in the event.
        extra: Map<String, Value>,
    },
    /// An event this crate doesn't know, kept as it arrived.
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
#[derive(Debug, Clone, PartialEq)]
pub enum Delta {
    /// More text.
    Text {
        /// The text.
        text: String,
        /// Everything else in the delta.
        extra: Map<String, Value>,
    },
    /// More of a tool call's arguments, as a piece of a JSON string.
    InputJson {
        /// The piece.
        partial_json: String,
        /// Everything else in the delta.
        extra: Map<String, Value>,
    },
    /// More reasoning.
    Thinking {
        /// The reasoning.
        thinking: String,
        /// Everything else in the delta.
        extra: Map<String, Value>,
    },
    /// The signature that seals a thinking block.
    Signature {
        /// The signature.
        signature: String,
        /// Everything else in the delta.
        extra: Map<String, Value>,
    },
    /// A delta this crate doesn't know, kept as it arrived.
    Other(Value),
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum KnownStreamEvent {
    MessageStart {
        message: Message,
        #[serde(flatten)]
        extra: Map<String, Value>,
    },
    ContentBlockStart {
        index: usize,
        content_block: ContentBlock,
        #[serde(flatten)]
        extra: Map<String, Value>,
    },
    ContentBlockDelta {
        index: usize,
        delta: Delta,
        #[serde(flatten)]
        extra: Map<String, Value>,
    },
    ContentBlockStop {
        index: usize,
        #[serde(flatten)]
        extra: Map<String, Value>,
    },
    MessageDelta {
        delta: MessageDelta,
        #[serde(flatten)]
        extra: Map<String, Value>,
    },
    MessageStop {
        #[serde(flatten)]
        extra: Map<String, Value>,
    },
}

impl From<KnownStreamEvent> for StreamEvent {
    fn from(event: KnownStreamEvent) -> Self {
        match event {
            KnownStreamEvent::MessageStart { message, extra } => {
                Self::MessageStart { message, extra }
            }
            KnownStreamEvent::ContentBlockStart {
                index,
                content_block,
                extra,
            } => Self::ContentBlockStart {
                index,
                content_block,
                extra,
            },
            KnownStreamEvent::ContentBlockDelta {
                index,
                delta,
                extra,
            } => Self::ContentBlockDelta {
                index,
                delta,
                extra,
            },
            KnownStreamEvent::ContentBlockStop { index, extra } => {
                Self::ContentBlockStop { index, extra }
            }
            KnownStreamEvent::MessageDelta { delta, extra } => Self::MessageDelta { delta, extra },
            KnownStreamEvent::MessageStop { extra } => Self::MessageStop { extra },
        }
    }
}

impl<'de> Deserialize<'de> for StreamEvent {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = Value::deserialize(deserializer)?;
        Ok(known_or_raw::<KnownStreamEvent, _>(
            value,
            Self::from,
            Self::Other,
        ))
    }
}

#[derive(Deserialize)]
#[serde(tag = "type")]
enum KnownDelta {
    #[serde(rename = "text_delta")]
    Text {
        text: String,
        #[serde(flatten)]
        extra: Map<String, Value>,
    },
    #[serde(rename = "input_json_delta")]
    InputJson {
        partial_json: String,
        #[serde(flatten)]
        extra: Map<String, Value>,
    },
    #[serde(rename = "thinking_delta")]
    Thinking {
        thinking: String,
        #[serde(flatten)]
        extra: Map<String, Value>,
    },
    #[serde(rename = "signature_delta")]
    Signature {
        signature: String,
        #[serde(flatten)]
        extra: Map<String, Value>,
    },
}

impl From<KnownDelta> for Delta {
    fn from(delta: KnownDelta) -> Self {
        match delta {
            KnownDelta::Text { text, extra } => Self::Text { text, extra },
            KnownDelta::InputJson {
                partial_json,
                extra,
            } => Self::InputJson {
                partial_json,
                extra,
            },
            KnownDelta::Thinking { thinking, extra } => Self::Thinking { thinking, extra },
            KnownDelta::Signature { signature, extra } => Self::Signature { signature, extra },
        }
    }
}

impl<'de> Deserialize<'de> for Delta {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = Value::deserialize(deserializer)?;
        Ok(known_or_raw::<KnownDelta, _>(
            value,
            Self::from,
            Self::Other,
        ))
    }
}
