//! How Claude's Markdown is drawn wherever it shows: the Task's history,
//! the answer still streaming in, the Quick panel and a Question's preview,
//! and the user's own messages fenced as typed ([`verbatim`]).
//!
//! Tables are the reason this exists. gpui-base lays a table out by itself,
//! and neither of its layouts fits Claude's tables: the default one sizes
//! columns by how many characters they hold, breaking short names mid-word
//! and clipping the last column, and the scrolling one won't let a column
//! narrower than half its widest cell, up to 480 px, and draws no scrollbar.
//! So `table` takes Markdown tables over and draws them itself (ADR 0061):
//! no column is narrower than its longest word while wrapping the others
//! between words still fits, and a table that doesn't fit scrolls sideways
//! in its own box, with a scrollbar. `docs/gpui.md` has the details.

mod table;
mod verbatim;

use std::sync::LazyLock;

use gpui_component::text::{MarkdownExtensions, TextView, TextViewPlugin, TextViewStyle};

use self::table::Surface;
pub use self::verbatim::verbatim;

/// The style every `TextView` of Claude's text starts from: headings on
/// the type ramp, h1 and h2 at its title, the rest at its heading.
fn style() -> TextViewStyle {
    TextViewStyle::default().heading_font_size(|level, _| {
        gpui::px(match level {
            1 | 2 => crate::type_ramp::TITLE.size,
            _ => crate::type_ramp::HEADING.size,
        })
    })
}

/// Claude's text: [`style`], with its tables drawn by [`tables`].
#[derive(Debug)]
pub struct Claude;

impl TextViewPlugin for Claude {
    fn setup(self, view: TextView) -> TextView {
        view.style(style()).markdown_extensions(tables())
    }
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
