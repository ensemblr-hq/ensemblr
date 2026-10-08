//! The tools Claude gets, their schemas, and the calls it makes.
//!
//! Every coordinate is in the pixels of the latest screenshot; the backend
//! scales it to the screen.

use std::fmt;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::backend::BackendError;
use crate::keys;

/// The longest text one `type_text` call may type, in characters.
pub const MAX_TEXT: usize = 10_000;

/// A mouse button.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Button {
    /// The primary button.
    #[default]
    Left,
    /// The secondary button.
    Right,
    /// The wheel.
    Middle,
}

impl fmt::Display for Button {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Left => "left",
            Self::Right => "right",
            Self::Middle => "middle",
        })
    }
}

/// One tool call, its arguments checked.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "tool", rename_all = "snake_case")]
pub enum ToolCall {
    /// Captures the screen.
    Screenshot,
    /// Moves the pointer.
    PointerMove {
        /// Pixels from the screenshot's left edge.
        x: u32,
        /// Pixels from the screenshot's top edge.
        y: u32,
    },
    /// Moves the pointer and clicks.
    Click {
        /// Pixels from the screenshot's left edge.
        x: u32,
        /// Pixels from the screenshot's top edge.
        y: u32,
        /// Which button.
        button: Button,
        /// Whether to click twice.
        double: bool,
    },
    /// Types text into whatever has focus.
    TypeText {
        /// The text.
        text: String,
    },
    /// Presses a key chord, such as `ctrl+c`.
    Key {
        /// The chord, as [`keys::parse_chord`] reads it.
        chord: String,
    },
}

impl ToolCall {
    /// The tool's name.
    #[must_use]
    pub const fn name(&self) -> &'static str {
        match self {
            Self::Screenshot => "screenshot",
            Self::PointerMove { .. } => "pointer_move",
            Self::Click { .. } => "click",
            Self::TypeText { .. } => "type_text",
            Self::Key { .. } => "key",
        }
    }

    /// The call to the tool `name` with `arguments`, a JSON object.
    ///
    /// # Errors
    ///
    /// [`CallError::UnknownTool`] for a name that isn't one of
    /// [`definitions`], and [`CallError::InvalidArguments`] for arguments
    /// that don't fit its schema.
    pub fn parse(name: &str, arguments: Value) -> Result<Self, CallError> {
        let arguments = match arguments {
            Value::Null => Value::Object(serde_json::Map::new()),
            other => other,
        };
        let invalid = |error: serde_json::Error| {
            CallError::InvalidArguments(format!("The arguments of {name} don't fit: {error}"))
        };
        match name {
            "screenshot" => {
                serde_json::from_value::<NoArguments>(arguments).map_err(invalid)?;
                Ok(Self::Screenshot)
            }
            "pointer_move" => {
                let Point { x, y } = serde_json::from_value(arguments).map_err(invalid)?;
                Ok(Self::PointerMove { x, y })
            }
            "click" => {
                let ClickArguments {
                    x,
                    y,
                    button,
                    double,
                } = serde_json::from_value(arguments).map_err(invalid)?;
                Ok(Self::Click {
                    x,
                    y,
                    button,
                    double,
                })
            }
            "type_text" => {
                let TextArguments { text } = serde_json::from_value(arguments).map_err(invalid)?;
                let call = Self::TypeText { text };
                call.validate()?;
                Ok(call)
            }
            "key" => {
                let KeyArguments { chord } = serde_json::from_value(arguments).map_err(invalid)?;
                let call = Self::Key { chord };
                call.validate()?;
                Ok(call)
            }
            other => Err(CallError::UnknownTool(other.to_owned())),
        }
    }

    /// Checks what the schema can't say: the text's length and characters,
    /// and that a chord names keys. The daemon checks every call it gets,
    /// whoever built it.
    ///
    /// # Errors
    ///
    /// [`CallError::InvalidArguments`] saying what is wrong.
    pub fn validate(&self) -> Result<(), CallError> {
        match self {
            Self::TypeText { text } => {
                if text.chars().count() > MAX_TEXT {
                    return Err(CallError::InvalidArguments(format!(
                        "type_text types at most {MAX_TEXT} characters at a time."
                    )));
                }
                if let Some(character) = text.chars().find(|c| keys::for_char(*c).is_none()) {
                    return Err(CallError::InvalidArguments(format!(
                        "type_text can't type the control character U+{:04X}.",
                        u32::from(character)
                    )));
                }
                Ok(())
            }
            Self::Key { chord } => keys::parse_chord(chord)
                .map(drop)
                .map_err(|error| CallError::InvalidArguments(error.to_string())),
            Self::Screenshot | Self::PointerMove { .. } | Self::Click { .. } => Ok(()),
        }
    }
}

/// Why a tool call couldn't even start.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum CallError {
    /// No tool has that name.
    #[error("There's no tool called {0:?}.")]
    UnknownTool(String),
    /// The arguments don't fit the tool's schema.
    #[error("{0}")]
    InvalidArguments(String),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct NoArguments {}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Point {
    x: u32,
    y: u32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ClickArguments {
    x: u32,
    y: u32,
    #[serde(default)]
    button: Button,
    #[serde(default)]
    double: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TextArguments {
    text: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct KeyArguments {
    chord: String,
}

/// What a tool call produced.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ToolOutput {
    /// A sentence saying what happened.
    Text {
        /// The sentence.
        text: String,
    },
    /// A screenshot.
    Image {
        /// The PNG, in standard base64.
        data: String,
        /// Its width in pixels.
        width: u32,
        /// Its height in pixels.
        height: u32,
    },
}

/// Why a tool call failed, in words for the user and for Claude.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[error("{message}")]
pub struct ToolFailure {
    /// What went wrong.
    pub message: String,
}

impl ToolFailure {
    /// A failure that says `message`.
    #[must_use]
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
        }
    }
}

impl From<BackendError> for ToolFailure {
    fn from(error: BackendError) -> Self {
        Self::new(error.to_string())
    }
}

/// A coordinate's schema.
fn coordinate(axis: &str, edge: &str) -> Value {
    json!({
        "type": "integer",
        "minimum": 0,
        "description": format!("{axis} in screenshot pixels, from the {edge} edge."),
    })
}

/// Every tool, as `tools/list` describes it.
#[must_use]
pub fn definitions() -> Vec<Value> {
    vec![
        json!({
            "name": "screenshot",
            "description": "Take a screenshot of the user's screen. Every coordinate the other \
                tools take is in the pixels of the latest screenshot, so take one first.",
            "inputSchema": {"type": "object", "properties": {}, "additionalProperties": false},
        }),
        json!({
            "name": "pointer_move",
            "description": "Move the pointer to a point on the screen.",
            "inputSchema": {
                "type": "object",
                "properties": {"x": coordinate("x", "left"), "y": coordinate("y", "top")},
                "required": ["x", "y"],
                "additionalProperties": false,
            },
        }),
        json!({
            "name": "click",
            "description": "Move the pointer to a point on the screen and click there.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "x": coordinate("x", "left"),
                    "y": coordinate("y", "top"),
                    "button": {
                        "type": "string",
                        "enum": ["left", "right", "middle"],
                        "default": "left",
                        "description": "The mouse button.",
                    },
                    "double": {
                        "type": "boolean",
                        "default": false,
                        "description": "Whether to double-click.",
                    },
                },
                "required": ["x", "y"],
                "additionalProperties": false,
            },
        }),
        json!({
            "name": "type_text",
            "description": format!(
                "Type text into whatever has the keyboard focus, at most {MAX_TEXT} characters."
            ),
            "inputSchema": {
                "type": "object",
                "properties": {"text": {"type": "string", "description": "The text to type."}},
                "required": ["text"],
                "additionalProperties": false,
            },
        }),
        json!({
            "name": "key",
            "description": "Press a key or a key chord, such as Return, ctrl+c or alt+Tab. Join \
                keys with +; write plus for the + key.",
            "inputSchema": {
                "type": "object",
                "properties": {"chord": {"type": "string", "description": "The key chord."}},
                "required": ["chord"],
                "additionalProperties": false,
            },
        }),
    ]
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::{Button, CallError, ToolCall, definitions};

    #[test]
    fn every_definition_names_a_tool_that_parses() {
        let examples = [
            ("screenshot", json!({})),
            ("pointer_move", json!({"x": 1, "y": 2})),
            ("click", json!({"x": 1, "y": 2})),
            ("type_text", json!({"text": "hi"})),
            ("key", json!({"chord": "ctrl+c"})),
        ];
        let definitions = definitions();
        let names: Vec<&str> = definitions
            .iter()
            .map(|definition| definition["name"].as_str().unwrap())
            .collect();
        assert_eq!(names.len(), examples.len());
        for (name, arguments) in examples {
            assert!(names.contains(&name), "{name}");
            assert_eq!(ToolCall::parse(name, arguments).unwrap().name(), name);
        }
    }

    #[test]
    fn a_click_is_a_single_left_click_unless_it_says_otherwise() {
        assert_eq!(
            ToolCall::parse("click", json!({"x": 3, "y": 4})).unwrap(),
            ToolCall::Click {
                x: 3,
                y: 4,
                button: Button::Left,
                double: false
            }
        );
        assert_eq!(
            ToolCall::parse(
                "click",
                json!({"x": 3, "y": 4, "button": "right", "double": true})
            )
            .unwrap(),
            ToolCall::Click {
                x: 3,
                y: 4,
                button: Button::Right,
                double: true
            }
        );
    }

    #[test]
    fn arguments_that_dont_fit_the_schema_are_refused() {
        let cases = [
            ("pointer_move", json!({"x": -1, "y": 2})),
            ("pointer_move", json!({"x": 1})),
            ("click", json!({"x": 1, "y": 2, "button": "fourth"})),
            ("screenshot", json!({"region": "all"})),
            ("type_text", json!({"text": "bell\u{7}"})),
            ("type_text", json!({"text": "x".repeat(10_001)})),
            ("key", json!({"chord": "hyper+x"})),
            ("key", Value::String("ctrl+c".to_owned())),
        ];
        for (name, arguments) in cases {
            let error = ToolCall::parse(name, arguments.clone()).unwrap_err();
            assert!(
                matches!(error, CallError::InvalidArguments(_)),
                "{name} {arguments}: {error:?}"
            );
        }
    }

    #[test]
    fn an_unknown_tool_is_named_in_its_error() {
        let error = ToolCall::parse("scroll", json!({})).unwrap_err();

        assert_eq!(error, CallError::UnknownTool("scroll".to_owned()));
    }

    #[test]
    fn a_call_crosses_the_wire_tagged_with_its_tool() {
        let call = ToolCall::Key {
            chord: "ctrl+c".to_owned(),
        };

        let json = serde_json::to_value(&call).unwrap();

        assert_eq!(json, json!({"tool": "key", "chord": "ctrl+c"}));
        assert_eq!(serde_json::from_value::<ToolCall>(json).unwrap(), call);
    }

    #[test]
    fn a_call_built_without_parse_is_still_checked() {
        let long = ToolCall::TypeText {
            text: "x".repeat(super::MAX_TEXT + 1),
        };
        let control = ToolCall::TypeText {
            text: "a\u{7}".to_owned(),
        };
        let chord = ToolCall::Key {
            chord: "hyper+x".to_owned(),
        };
        for call in [long, control, chord] {
            assert!(
                matches!(call.validate(), Err(CallError::InvalidArguments(_))),
                "{call:?}"
            );
        }
        assert_eq!(ToolCall::Screenshot.validate(), Ok(()));
        assert_eq!(
            ToolCall::Key {
                chord: "ctrl+c".to_owned()
            }
            .validate(),
            Ok(())
        );
    }
}
