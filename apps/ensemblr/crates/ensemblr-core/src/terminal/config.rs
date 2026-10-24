//! `config.json`'s terminal settings: `app.appearance.terminalScrollbackMb`,
//! `terminalFont` and `terminalFontSize`, and `app.experimental.tuiHarnesses`
//! (Ensemblr 0.2's settings guide). Read from the parsed file as a whole,
//! so `crate::config` keeps passing those objects through untouched; phase
//! 15 folds them into its typed settings. A value out of range or of the
//! wrong type falls back to its default.

use std::ops::RangeInclusive;

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// The scrollback a terminal keeps, in megabytes, when nothing says.
pub const DEFAULT_SCROLLBACK_MB: u16 = 10;
/// The scrollback sizes the setting takes.
pub const SCROLLBACK_MB: RangeInclusive<u16> = 1..=200;
/// The font terminals draw in when nothing says: the bundled Nerd Font.
pub const DEFAULT_FONT: &str = "JetBrainsMono Nerd Font Mono";
/// The font size when nothing says.
pub const DEFAULT_FONT_SIZE: u8 = 12;
/// The font sizes the setting takes.
pub const FONT_SIZES: RangeInclusive<u8> = 8..=24;

/// The font terminals draw in.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct TerminalFont {
    /// Its family.
    pub family: String,
    /// Its size, in points.
    pub size: u8,
}

impl Default for TerminalFont {
    fn default() -> Self {
        Self {
            family: DEFAULT_FONT.to_owned(),
            size: DEFAULT_FONT_SIZE,
        }
    }
}

/// What `config.json` says about terminals.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TerminalConfig {
    /// How much scrollback each terminal keeps, in megabytes of cells: the
    /// daemon turns it into lines at the terminal's width.
    pub scrollback_mb: u16,
    /// The font.
    pub font: TerminalFont,
    /// Terminal agents are offered: off unless the user turned them on.
    pub tui_harnesses: bool,
}

impl Default for TerminalConfig {
    fn default() -> Self {
        Self {
            scrollback_mb: DEFAULT_SCROLLBACK_MB,
            font: TerminalFont::default(),
            tui_harnesses: false,
        }
    }
}

impl TerminalConfig {
    /// The settings in `raw`, the whole parsed `config.json`, each one that
    /// is missing or invalid at its default.
    #[must_use]
    pub fn from_raw(raw: &Value) -> Self {
        // Phase 9 step 0: Builder B reads the four keys; until then every
        // one is at its default, so parsing never fails for them.
        let _ = raw;
        Self::default()
    }

    /// The scrollback in bytes.
    #[must_use]
    pub fn scrollback_bytes(&self) -> usize {
        usize::from(self.scrollback_mb) * 1_000_000
    }
}
