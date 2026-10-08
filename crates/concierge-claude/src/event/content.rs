//! Messages and the content blocks they're made of.

use serde::{Deserialize, Deserializer};
use serde_json::{Map, Value};

use super::{known_or_raw, null_as_default};

/// A message shaped like a Messages API message.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Message {
    /// The API's id for the message.
    #[serde(default)]
    pub id: String,
    /// The model that wrote it.
    #[serde(default)]
    pub model: String,
    /// What it says. A streamed assistant message usually carries one block.
    #[serde(default)]
    pub content: Vec<ContentBlock>,
    /// Why the model stopped, once it has.
    #[serde(default)]
    pub stop_reason: Option<String>,
    /// Everything else in the message.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// The body of a user message. Claude Code sends its content either as a
/// string or as blocks; a string arrives here as one text block.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct UserContent {
    /// What it says.
    #[serde(deserialize_with = "text_or_blocks")]
    pub content: Vec<ContentBlock>,
    /// Everything else in the message.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// One block of a message.
#[derive(Debug, Clone, PartialEq)]
pub enum ContentBlock {
    /// Text.
    Text {
        /// The text.
        text: String,
    },
    /// Claude's reasoning before it answers.
    Thinking {
        /// The reasoning, as far as the API shows it.
        thinking: String,
    },
    /// A tool call.
    ToolUse {
        /// The call's id, which its result refers back to.
        id: String,
        /// The tool's name.
        name: String,
        /// The arguments, whose shape depends on the tool.
        input: Value,
    },
    /// What a tool call returned.
    ToolResult {
        /// The id of the call this answers.
        tool_use_id: String,
        /// What the tool returned: a string or a list of blocks.
        content: Value,
        /// Whether the call failed or was refused.
        is_error: bool,
    },
    /// A block this crate doesn't know, kept as it arrived.
    Other(Value),
}

/// The blocks this crate knows, as they're written.
#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum KnownBlock {
    Text {
        text: String,
    },
    Thinking {
        #[serde(default)]
        thinking: String,
    },
    ToolUse {
        id: String,
        name: String,
        #[serde(default)]
        input: Value,
    },
    ToolResult {
        tool_use_id: String,
        #[serde(default)]
        content: Value,
        #[serde(default, deserialize_with = "null_as_default")]
        is_error: bool,
    },
}

impl From<KnownBlock> for ContentBlock {
    fn from(block: KnownBlock) -> Self {
        match block {
            KnownBlock::Text { text } => Self::Text { text },
            KnownBlock::Thinking { thinking } => Self::Thinking { thinking },
            KnownBlock::ToolUse { id, name, input } => Self::ToolUse { id, name, input },
            KnownBlock::ToolResult {
                tool_use_id,
                content,
                is_error,
            } => Self::ToolResult {
                tool_use_id,
                content,
                is_error,
            },
        }
    }
}

impl<'de> Deserialize<'de> for ContentBlock {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = Value::deserialize(deserializer)?;
        Ok(known_or_raw::<KnownBlock, _>(
            value,
            Self::from,
            Self::Other,
        ))
    }
}

fn text_or_blocks<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Vec<ContentBlock>, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum TextOrBlocks {
        Text(String),
        Blocks(Vec<ContentBlock>),
    }

    Ok(match TextOrBlocks::deserialize(deserializer)? {
        TextOrBlocks::Text(text) => vec![ContentBlock::Text { text }],
        TextOrBlocks::Blocks(blocks) => blocks,
    })
}
