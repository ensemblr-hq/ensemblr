//! How an agent's Markdown is drawn wherever it shows: the Task's history,
//! the answer still streaming in, the Quick panel and a Question's preview,
//! and the user's own messages as typed ([`verbatim`]), their links live
//! ([`links`]). A code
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
//! in its own box, with a scrollbar. A table never grows past the column it
//! sits in (ADR 0135). `docs/gpui.md` has the details.

pub mod links;
mod rich;
mod table;
mod verbatim;

use std::sync::LazyLock;

use gpui_component::text::{MarkdownExtensions, TextView, TextViewPlugin, TextViewStyle};

pub use self::rich::{
    Answers, LOAD_IMAGE, Media, NOT_SHOWN, NoMedia, Opened, Resolver, Resolving, Shown, UNDRAWN,
    forget_answers, is_web, name_of,
};
use self::table::Surface;
pub use self::verbatim::{fenced, verbatim};

/// The style every `TextView` of Claude's text starts from: headings on
/// the type ramp, h1 and h2 at its title, the rest at its heading, and code
/// blocks with room for their header.
fn style() -> TextViewStyle {
    TextViewStyle::default()
        .heading_font_size(|level, _| gpui::px(heading_size(false, level)))
        .code_block(verbatim::block_style())
}

/// [`style`] for text under a title of its own: every heading at the
/// ramp's heading step, so the page's title stays a clear step above.
fn titled_style() -> TextViewStyle {
    TextViewStyle::default()
        .heading_font_size(|_, _| gpui::px(heading_size(true, 1)))
        .code_block(verbatim::block_style())
}

/// The gap between two blocks of a long document in a pane: a heading
/// takes this much above it and well under half below (gpui-base's own
/// 0.3 rem plus its leading), so each section reads as one piece.
/// Half this made the two gaps equal and the sections one run of text.
pub const PANE_GAP: f32 = 1.;

/// The style of a long Markdown document in a pane of a screen that has
/// its own header, such as an Automation's prompt or a Project's
/// instructions: headings stay near the body's size, so the header stays
/// the biggest text on the screen, and [`PANE_GAP`] between blocks.
#[must_use]
pub fn pane_style() -> TextViewStyle {
    TextViewStyle::default()
        .paragraph_gap(gpui::rems(PANE_GAP))
        .heading_font_size(|level, base| match level {
            1 | 2 => base + gpui::px(1.),
            _ => base,
        })
}

/// A Markdown heading's size at `level`: under a page's own title every
/// level takes the heading step; on its own h1 and h2 take the title's.
const fn heading_size(titled: bool, level: u8) -> f32 {
    match (titled, level) {
        (false, 1 | 2) => crate::type_ramp::TITLE.size,
        _ => crate::type_ramp::HEADING.size,
    }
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
        styled(view).markdown_extensions(rich::defaults())
    }
}

/// [`Answer`] for text that sits under a title of its own, such as a
/// Linear issue's description: its headings stay below that title.
#[derive(Debug)]
pub struct Titled;

impl TextViewPlugin for Titled {
    fn setup(self, view: TextView) -> TextView {
        view.style(titled_style())
            .code_block_actions(verbatim::header)
            .markdown_extensions(rich::defaults())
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
