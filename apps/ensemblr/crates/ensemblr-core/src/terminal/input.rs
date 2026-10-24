//! What a client sends a terminal. Every type is closed, so the daemon's
//! deserializer refuses anything else at the trust boundary; the daemon
//! turns them into bytes itself ([`super::encode`]), against the modes the
//! grid has when they arrive.

use std::fmt;

use serde::{Deserialize, Serialize};

/// The largest paste or text a terminal takes, in bytes. A larger one is
/// refused whole, never cut (Ensemblr 0.2 cut at 64 KiB without a word).
pub const MAX_PASTE: usize = 4 * 1024 * 1024;

/// A key that isn't plain text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Key {
    /// A character with a modifier: `Ctrl+C`, `Alt+B`.
    Char(char),
    /// Return.
    Enter,
    /// Tab; with Shift, back-tab.
    Tab,
    /// Backspace.
    Backspace,
    /// Escape.
    Escape,
    /// Up.
    Up,
    /// Down.
    Down,
    /// Left.
    Left,
    /// Right.
    Right,
    /// Home.
    Home,
    /// End.
    End,
    /// Page Up.
    PageUp,
    /// Page Down.
    PageDown,
    /// Insert.
    Insert,
    /// Delete.
    Delete,
    /// F1 to F12.
    F(u8),
}

/// The modifiers held with a key or the mouse. The platform's command key
/// never reaches a terminal: the app keeps it for its own chords.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Mods {
    /// Control.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub ctrl: bool,
    /// Alt, or Option as Meta.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub alt: bool,
    /// Shift.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub shift: bool,
}

/// A mouse button, the wheel's two directions among them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MouseButton {
    /// The primary button.
    Left,
    /// The middle button.
    Middle,
    /// The secondary button.
    Right,
    /// A wheel notch up.
    WheelUp,
    /// A wheel notch down.
    WheelDown,
}

/// What the mouse did.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MouseKind {
    /// A button went down.
    Press,
    /// A button came up.
    Release,
    /// It moved.
    Move,
}

/// A mouse event for a program that asked for them ([`super::Modes::mouse`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct MouseInput {
    /// What happened.
    pub kind: MouseKind,
    /// The button, if one is involved.
    pub button: Option<MouseButton>,
    /// The cell's line on screen.
    pub line: u16,
    /// Its column.
    pub col: u16,
    /// The modifiers held.
    #[serde(default)]
    pub mods: Mods,
}

/// Input for a terminal that takes it: a Shell or a Terminal agent.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Input {
    /// Text as typed, an input method's included.
    Text(String),
    /// A key that isn't plain text.
    Key {
        /// The key.
        key: Key,
        /// The modifiers held.
        #[serde(default)]
        mods: Mods,
    },
    /// Pasted text: the daemon brackets it when the program asked.
    Paste(String),
    /// A mouse event.
    Mouse(MouseInput),
    /// The terminal gained or lost focus.
    Focus(bool),
}

/// Scrolling the screen through the history.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ScrollOp {
    /// By lines; positive goes back.
    Lines(i32),
    /// By screens; positive goes back.
    Pages(i32),
    /// To the oldest line.
    Top,
    /// To the bottom, where output arrives.
    Bottom,
}

/// Which half of a cell a point is in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Side {
    /// The left half.
    Left,
    /// The right half.
    Right,
}

/// How a selection grows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SelectKind {
    /// Cell by cell: a drag.
    Simple,
    /// A rectangle.
    Block,
    /// Word by word: a double click.
    Semantic,
    /// Line by line: a triple click.
    Lines,
}

/// A change to the selection, which lives in the daemon's grid so it moves
/// with the output and copies from the history (ADR 0114).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SelectOp {
    /// Start one at a cell on screen.
    Start {
        /// The line on screen.
        line: u16,
        /// The column.
        col: u16,
        /// The half of the cell.
        side: Side,
        /// How it grows.
        kind: SelectKind,
    },
    /// Move its end to a cell on screen.
    Update {
        /// The line on screen.
        line: u16,
        /// The column.
        col: u16,
        /// The half of the cell.
        side: Side,
    },
    /// Drop it.
    Clear,
    /// Select the whole history and screen.
    All,
}

/// A password typed into a script's prompt field (Ensemblr 0.2 ADR 0078).
/// It goes to the PTY once and nowhere else: never stored, never logged.
/// `Debug` hides it, and it has no `Display`.
#[derive(Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Secret(String);

impl Secret {
    /// `value`, kept secret.
    #[must_use]
    pub const fn new(value: String) -> Self {
        Self(value)
    }

    /// The value, for the one write to the PTY.
    #[must_use]
    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for Secret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Secret(..)")
    }
}

#[cfg(test)]
mod tests {
    use super::{Input, Key, Mods, Secret};

    #[test]
    fn a_secret_never_shows_in_debug() {
        let secret = Secret::new("hunter2".into());

        assert_eq!(format!("{secret:?}"), "Secret(..)");
        assert_eq!(secret.expose(), "hunter2");
    }

    #[test]
    fn a_key_with_no_modifiers_is_written_without_them() {
        let enter = Input::Key {
            key: Key::Enter,
            mods: Mods::default(),
        };

        assert_eq!(
            serde_json::to_string(&enter).unwrap(),
            r#"{"key":{"key":"enter","mods":{}}}"#
        );
        assert!(serde_json::from_str::<Input>(r#"{"key":{"key":"launch_missiles"}}"#).is_err());
    }
}
