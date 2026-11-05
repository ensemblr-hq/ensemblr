//! How an agent's Markdown is drawn wherever it shows: the Task's history,
//! the answer still streaming in, the Quick panel and a Question's preview,
//! and the user's own messages fenced as typed ([`verbatim`]). A code
//! block in Claude's text gets a header, its language and "Copy code"
//! (`verbatim::header`).
//!
//! Tables are the reason this exists. gpui-base lays a table out by itself,
//! and neither of its layouts fits Claude's tables: the default one sizes
//! columns by how many characters they hold, breaking short names mid-word
//! and clipping the last column, and the scrolling one won't let a column
//! narrower than half its widest cell, up to 480 px, and draws no scrollbar.
//! So `table` takes Markdown tables over and draws them itself (ADR 0061):
//! no column is narrower than its longest word while wrapping the others
//! between words still fits, and a table that doesn't fit scrolls sideways
//! in its own box, with a scrollbar. In the Task's history ([`History`])
//! a table too wide for the reading column first grows into the room beside
//! it. `docs/gpui.md` has the details.

mod rich;
mod table;
mod verbatim;

use std::sync::LazyLock;

use gpui::IntoElement;
use gpui_component::text::{MarkdownExtensions, TextView, TextViewPlugin, TextViewStyle};

pub use self::rich::{
    Answers, LOAD_IMAGE, Media, NOT_SHOWN, NoMedia, Opened, Resolver, Resolving, Shown, UNDRAWN,
    forget_answers, is_web, name_of,
};
use self::table::Surface;
pub use self::verbatim::verbatim;

/// The style every `TextView` of Claude's text starts from: headings on
/// the type ramp, h1 and h2 at its title, the rest at its heading, and code
/// blocks with room for their header.
fn style() -> TextViewStyle {
    TextViewStyle::default()
        .heading_font_size(|level, _| {
            gpui::px(match level {
                1 | 2 => crate::type_ramp::TITLE.size,
                _ => crate::type_ramp::HEADING.size,
            })
        })
        .code_block(verbatim::block_style())
}

/// `view` in [`style`], its code blocks' headers by `verbatim::header`.
fn styled(view: TextView) -> TextView {
    view.style(style()).code_block_actions(verbatim::header)
}

/// An agent's answer, whichever Harness wrote it: [`style`], with its
/// tables drawn by [`tables`], its code blocks' headers by
/// `verbatim::header`, and the rich pieces on by default ([`Shown`]), every
/// picture a placeholder. [`Answers`] resolves pictures and picks the
/// pieces.
#[derive(Debug)]
pub struct Answer;

impl TextViewPlugin for Answer {
    fn setup(self, view: TextView) -> TextView {
        styled(view).markdown_extensions(rich::defaults(Surface::Box))
    }
}

/// An answer in the Task's history: as [`Answer`], but a table that
/// needs more width than its column grows into the room beside it, out to
/// the edges [`history_edges`] marks, before it wraps.
#[derive(Debug)]
pub struct History;

impl TextViewPlugin for History {
    fn setup(self, view: TextView) -> TextView {
        styled(view).markdown_extensions(rich::defaults(Surface::History))
    }
}

/// Marks the edges [`History`]'s tables may grow out to in this window: lay
/// it over the history, inside its gutter, before the history's rows, so
/// they read this frame's edges.
#[must_use]
pub fn history_edges() -> impl IntoElement {
    table::edges()
}

/// The Markdown extensions that draw tables in a box of their own.
pub(crate) fn tables() -> MarkdownExtensions {
    // Built once: a `TextView` parses its text again whenever it is given
    // extensions it hasn't seen, and each new set counts as unseen.
    static TABLES: LazyLock<MarkdownExtensions> = LazyLock::new(|| table::extensions(Surface::Box));
    TABLES.clone()
}

/// The Markdown extensions that draw tables on the surface around them, as
/// a pane that is its own box does.
#[must_use]
pub fn pane_tables() -> MarkdownExtensions {
    static TABLES: LazyLock<MarkdownExtensions> =
        LazyLock::new(|| table::extensions(Surface::Pane));
    TABLES.clone()
}

#[cfg(test)]
mod tests;
