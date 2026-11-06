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

/// One block of a message. Each known kind keeps the fields this crate
/// doesn't read in `extra`, such as a thinking block's signature.
#[derive(Debug, Clone, PartialEq)]
pub enum ContentBlock {
    /// Text.
    Text {
        /// The text.
        text: String,
        /// Everything else in the block.
        extra: Map<String, Value>,
    },
    /// Claude's reasoning before it answers.
    Thinking {
        /// The reasoning, as far as the API shows it.
        thinking: String,
        /// Everything else in the block.
        extra: Map<String, Value>,
    },
    /// A tool call.
    ToolUse {
        /// The call's id, which its result refers back to.
        id: String,
        /// The tool's name.
        name: String,
        /// The arguments, whose shape depends on the tool.
        input: Value,
        /// Everything else in the block.
        extra: Map<String, Value>,
    },
    /// What a tool call returned.
    ToolResult {
        /// The id of the call this answers.
        tool_use_id: String,
        /// What the tool returned: a string or a list of blocks.
        content: Value,
        /// Whether the call failed or was refused.
        is_error: bool,
        /// Everything else in the block.
        extra: Map<String, Value>,
    },
    /// A block this crate doesn't know, kept as it arrived.
    Other(Value),
}

impl ContentBlock {
    /// A text block with nothing else in it.
    #[must_use]
    pub fn text(text: impl Into<String>) -> Self {
        Self::Text {
            text: text.into(),
            extra: Map::new(),
        }
    }

    /// Whether this is the result of a call Claude Code refused before it
    /// ran, under a permission rule: one of the deny rules a Task's Access
    /// level sets, or a permission nobody granted. A call refused in answer
    /// to a permission request reads as whatever the answer said, so only
    /// whoever answered knows that one.
    ///
    /// Claude Code 2.1.296 words these "Permission to use Bash with command
    /// rm has been denied." and "Claude requested permissions to use Bash,
    /// but you haven't granted it yet."
    #[must_use]
    pub fn is_refusal(&self) -> bool {
        self.refused_tool().is_some()
    }

    /// The tool a refusal names, when this is one as [`Self::is_refusal`]
    /// says, so a caller that knows the call's tool can check it's the
    /// same. Only a name shaped like Claude Code's own tools (`Bash`) or an
    /// MCP server's (`mcp__server__tool`) counts, so a tool's own error
    /// such as "Permission to use this API has been denied" isn't one.
    #[must_use]
    pub fn refused_tool(&self) -> Option<&str> {
        let Self::ToolResult {
            content,
            is_error: true,
            ..
        } = self
        else {
            return None;
        };
        let text = match content {
            Value::String(text) => text.as_str(),
            Value::Array(blocks) => blocks
                .iter()
                .find_map(|block| block.get("text").and_then(Value::as_str))
                .unwrap_or_default(),
            _ => "",
        };
        refused_tool(text.trim_start())
    }
}

/// What a tool result's text says in place of an image the tool returned,
/// such as the picture Claude Code's `Read` returns as an `image` block,
/// so a reader of the text knows one came back. The timelines read a
/// result that says it as an image read.
#[must_use]
pub fn image_note(media_type: &str) -> String {
    format!("{IMAGE_NOTE}{media_type}]")
}

/// How [`image_note`] starts.
pub const IMAGE_NOTE: &str = "[an image, ";

/// The media type of the first image block in a tool result's `content`
/// and its data, base64 as the Messages API writes it: Claude Code's
/// `{"type": "image", "source": {"type": "base64", "media_type", "data"}}`.
#[must_use]
pub fn result_image(content: &Value) -> Option<(&str, &str)> {
    content.as_array()?.iter().find_map(|block| {
        let source = block
            .get("source")
            .filter(|_| block.get("type").and_then(Value::as_str) == Some("image"))?;
        if source.get("type").and_then(Value::as_str) != Some("base64") {
            return None;
        }
        let media_type = source.get("media_type").and_then(Value::as_str)?;
        let data = source.get("data").and_then(Value::as_str)?;
        Some((media_type, data))
    })
}

/// The tool Claude Code names in `text` if `text` is one of its refusals.
fn refused_tool(text: &str) -> Option<&str> {
    if let Some(rest) = text.strip_prefix("Permission to use ") {
        let (tool, after) = tool_name(rest)?;
        let denied = after.starts_with(" has been denied")
            || (after.starts_with(" with ") && after.contains(" has been denied"));
        return denied.then_some(tool);
    }
    let rest = text.strip_prefix("Claude requested permissions to use ")?;
    let (tool, after) = tool_name(rest)?;
    after
        .starts_with(", but you haven't granted it yet")
        .then_some(tool)
}

/// The tool name `text` starts with, and what follows it.
fn tool_name(text: &str) -> Option<(&str, &str)> {
    let end = text
        .find(|c: char| c.is_whitespace() || c == ',')
        .unwrap_or(text.len());
    let (tool, after) = text.split_at(end);
    let shaped = tool.starts_with("mcp__") || tool.starts_with(|c: char| c.is_ascii_uppercase());
    let named = tool
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.'));
    (shaped && named).then_some((tool, after))
}

/// The blocks this crate knows, as they're written.
#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum KnownBlock {
    Text {
        text: String,
        #[serde(flatten)]
        extra: Map<String, Value>,
    },
    Thinking {
        #[serde(default)]
        thinking: String,
        #[serde(flatten)]
        extra: Map<String, Value>,
    },
    ToolUse {
        id: String,
        name: String,
        #[serde(default)]
        input: Value,
        #[serde(flatten)]
        extra: Map<String, Value>,
    },
    ToolResult {
        tool_use_id: String,
        #[serde(default)]
        content: Value,
        #[serde(default, deserialize_with = "null_as_default")]
        is_error: bool,
        #[serde(flatten)]
        extra: Map<String, Value>,
    },
}

impl From<KnownBlock> for ContentBlock {
    fn from(block: KnownBlock) -> Self {
        match block {
            KnownBlock::Text { text, extra } => Self::Text { text, extra },
            KnownBlock::Thinking { thinking, extra } => Self::Thinking { thinking, extra },
            KnownBlock::ToolUse {
                id,
                name,
                input,
                extra,
            } => Self::ToolUse {
                id,
                name,
                input,
                extra,
            },
            KnownBlock::ToolResult {
                tool_use_id,
                content,
                is_error,
                extra,
            } => Self::ToolResult {
                tool_use_id,
                content,
                is_error,
                extra,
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
        TextOrBlocks::Text(text) => vec![ContentBlock::text(text)],
        TextOrBlocks::Blocks(blocks) => blocks,
    })
}
