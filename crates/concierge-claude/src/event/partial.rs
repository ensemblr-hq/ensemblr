//! The streaming events behind a partial message, as the Messages API
//! sends them.

use serde::{Deserialize, Deserializer};
use serde_json::Value;

use super::content::{ContentBlock, Message};
use super::known_or_raw;

/// One streaming event of an assistant message being written.
#[derive(Debug, Clone, PartialEq)]
pub enum StreamEvent {
    /// A message starts.
    MessageStart {
        /// The message so far, without content.
        message: Message,
    },
    /// A content block starts.
    ContentBlockStart {
        /// The block's position in the message.
        index: usize,
        /// The block so far.
        content_block: ContentBlock,
    },
    /// More of a content block.
    ContentBlockDelta {
        /// The block's position in the message.
        index: usize,
        /// What it adds.
        delta: Delta,
    },
    /// A content block is complete.
    ContentBlockStop {
        /// The block's position in the message.
        index: usize,
    },
    /// The message as a whole changes, usually because the model stopped.
    MessageDelta {
        /// What changed.
        delta: MessageDelta,
    },
    /// The message is complete.
    MessageStop,
    /// An event this crate doesn't know, kept as it arrived.
    Other(Value),
}

/// What a [`StreamEvent::MessageDelta`] changes.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct MessageDelta {
    /// Why the model stopped, once it has.
    #[serde(default)]
    pub stop_reason: Option<String>,
}

/// What a [`StreamEvent::ContentBlockDelta`] adds to its block.
#[derive(Debug, Clone, PartialEq)]
pub enum Delta {
    /// More text.
    Text(String),
    /// More of a tool call's arguments, as a piece of a JSON string.
    InputJson(String),
    /// More reasoning.
    Thinking(String),
    /// The signature that seals a thinking block.
    Signature(String),
    /// A delta this crate doesn't know, kept as it arrived.
    Other(Value),
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum KnownStreamEvent {
    MessageStart {
        message: Message,
    },
    ContentBlockStart {
        index: usize,
        content_block: ContentBlock,
    },
    ContentBlockDelta {
        index: usize,
        delta: Delta,
    },
    ContentBlockStop {
        index: usize,
    },
    MessageDelta {
        delta: MessageDelta,
    },
    MessageStop,
}

impl From<KnownStreamEvent> for StreamEvent {
    fn from(event: KnownStreamEvent) -> Self {
        match event {
            KnownStreamEvent::MessageStart { message } => Self::MessageStart { message },
            KnownStreamEvent::ContentBlockStart {
                index,
                content_block,
            } => Self::ContentBlockStart {
                index,
                content_block,
            },
            KnownStreamEvent::ContentBlockDelta { index, delta } => {
                Self::ContentBlockDelta { index, delta }
            }
            KnownStreamEvent::ContentBlockStop { index } => Self::ContentBlockStop { index },
            KnownStreamEvent::MessageDelta { delta } => Self::MessageDelta { delta },
            KnownStreamEvent::MessageStop => Self::MessageStop,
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
    Text { text: String },
    #[serde(rename = "input_json_delta")]
    InputJson { partial_json: String },
    #[serde(rename = "thinking_delta")]
    Thinking { thinking: String },
    #[serde(rename = "signature_delta")]
    Signature { signature: String },
}

impl From<KnownDelta> for Delta {
    fn from(delta: KnownDelta) -> Self {
        match delta {
            KnownDelta::Text { text } => Self::Text(text),
            KnownDelta::InputJson { partial_json } => Self::InputJson(partial_json),
            KnownDelta::Thinking { thinking } => Self::Thinking(thinking),
            KnownDelta::Signature { signature } => Self::Signature(signature),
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
