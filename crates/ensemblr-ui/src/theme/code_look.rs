//! What Ensemblr's Appearance set for code and Markdown that a Markdown
//! plugin has to read without an `App`: the surface code draws on, whether
//! code sets ligatures, and how dense the timeline's Markdown is (phase 15,
//! `codeTheme`, `codeLigatures`, `markdownStyle`). Concierge never sets
//! it, so its defaults are Concierge's look.
//!
//! shortcut: process-wide, because `TextViewPlugin::setup` gets no `App`
//! and there is one app a process; move it into a `Global` if the plugins
//! ever get one.

use std::sync::{PoisonError, RwLock};

use gpui::{FontFeatures, Hsla};

/// How much room the timeline's Markdown takes (`markdownStyle`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Density {
    /// Today's look.
    #[default]
    Default,
    /// Smaller text and less room between blocks.
    Compact,
    /// More room between blocks.
    Prose,
}

/// What code and Markdown draw with now.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CodeLook {
    /// The background and base ink highlighted code draws on; `None` keeps
    /// the text style's (`muted` and the text's own).
    pub surface: Option<(Hsla, Hsla)>,
    /// Code sets its font's ligatures.
    pub ligatures: bool,
    /// The timeline Markdown's density.
    pub density: Density,
    /// Bumped whenever something that changes a row's height changed (the
    /// density, the code font), so a list measures its rows again.
    pub revision: u64,
}

impl CodeLook {
    /// Concierge's look, and Ensemblr's before its Appearance applies.
    pub const DEFAULT: Self = Self {
        surface: None,
        ligatures: true,
        density: Density::Default,
        revision: 0,
    };
}

impl Default for CodeLook {
    fn default() -> Self {
        Self::DEFAULT
    }
}

static LOOK: RwLock<CodeLook> = RwLock::new(CodeLook::DEFAULT);

/// What code and Markdown draw with now.
#[must_use]
pub fn code_look() -> CodeLook {
    *LOOK.read().unwrap_or_else(PoisonError::into_inner)
}

/// The font features code sets: `calt` and `liga` off when ligatures are,
/// else `None`, the font's own.
#[must_use]
pub fn code_features() -> Option<FontFeatures> {
    (!code_look().ligatures).then(|| {
        FontFeatures(std::sync::Arc::new(vec![
            ("calt".into(), 0),
            ("liga".into(), 0),
        ]))
    })
}

/// Changes the look with `change`; true if it changed.
pub(crate) fn update(change: impl FnOnce(&mut CodeLook)) -> bool {
    let mut look = LOOK.write().unwrap_or_else(PoisonError::into_inner);
    let before = *look;
    change(&mut look);
    *look != before
}

/// Back to [`CodeLook::DEFAULT`], for a new app in the same process (the
/// snapshot runner's scenes).
pub(crate) fn reset() {
    *LOOK.write().unwrap_or_else(PoisonError::into_inner) = CodeLook::DEFAULT;
}
