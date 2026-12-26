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
pub mod path_chips;
pub mod paths;
mod rich;
mod table;
mod target;
mod verbatim;

use std::sync::{Arc, LazyLock};

use gpui::{Refineable as _, StyleRefinement, Styled as _};
use gpui_component::text::{MarkdownExtensions, TextView, TextViewPlugin, TextViewStyle};

pub(crate) use self::rich::openable;
pub use self::rich::{
    Answers, LOAD_IMAGE, Media, NOT_SHOWN, NoMedia, Opened, Resolver, Resolving, Shown, UNDRAWN,
    forget_answers, is_web, name_of,
};
use self::table::Surface;
pub use self::target::{LinkTarget, link_target, open_address, opens_link};
pub use self::verbatim::verbatim;
use crate::theme::{Density, code_features, code_look};
use crate::type_ramp::{BODY, READING, SECTION, Step};
pub use ensemblr_base::fenced;

/// The gap between two paragraphs, in rem: gpui-base 0.7's default, which
/// 0.9 cut to 0.75.
pub const PARAGRAPH_GAP: f32 = 1.;

/// The gap between two paragraphs at [`Density::Compact`], in rem: the
/// timeline's tiles' own.
const COMPACT_GAP: f32 = 0.5;

/// The gap between two paragraphs at [`Density::Prose`], in rem.
const PROSE_GAP: f32 = 1.5;

/// A code block's box as gpui-base 0.7 drew it: `p_3` on every side, no
/// border, and the line height of the text around it, `line`'s. gpui-base
/// 0.9 pads it 16 by 14 px, borders it and sets its lines 1.6 times the
/// code's size; a refinement can't inherit, so the caller names its step.
/// Code that sets no ligatures ([`code_features`]) says so here too.
#[must_use]
pub fn code_box(line: Step) -> StyleRefinement {
    let block = StyleRefinement::default()
        .p_3()
        .border_0()
        .line_height(gpui::px(line.line));
    match code_features() {
        Some(features) => block.font_features(features),
        None => block,
    }
}

/// An inline code span's box as gpui-base 0.7 drew it: 2 px each side,
/// which 0.9 made 4. Set it with `TextView::inline_code_style`; the top and
/// bottom stay gpui-base's own.
#[must_use]
pub fn inline_code() -> StyleRefinement {
    let span = StyleRefinement::default().px(gpui::px(2.));
    match code_features() {
        Some(features) => span.font_features(features),
        None => span,
    }
}

/// `code_box(line)` with `style` over it.
#[must_use]
pub fn code_box_with(line: Step, style: &StyleRefinement) -> StyleRefinement {
    let mut block = code_box(line);
    block.refine(style);
    block
}

/// What every Markdown style starts from in place of
/// `TextViewStyle::default()`: [`PARAGRAPH_GAP`] between blocks and
/// [`code_box`] for `line`, so text looks as it did on gpui-base 0.7. It
/// takes only the ligatures of Appearance, never the density or the code
/// surface.
#[must_use]
pub fn text_style(line: Step) -> TextViewStyle {
    TextViewStyle::default()
        .paragraph_gap(gpui::rems(PARAGRAPH_GAP))
        .code_block(code_box(line))
}

/// The style every `TextView` of Claude's text starts from, in text set at
/// `line`: headings on the type ramp, h1 and h2 at its title, the rest at
/// its heading, and code blocks with room for their header, on the code
/// theme's surface where Appearance set one. The density ([`Density`]) of
/// the timeline's Markdown changes the gap between blocks, the size of the
/// text and of h1 and h2, and the code box's padding.
#[must_use]
pub fn answer_style(line: Step) -> TextViewStyle {
    let look = code_look();
    let density = look.density;
    let compact = density == Density::Compact;
    let line = if compact { BODY } else { line };
    let gap = match density {
        Density::Default => PARAGRAPH_GAP,
        Density::Compact => COMPACT_GAP,
        Density::Prose => PROSE_GAP,
    };
    let mut block = code_box(line);
    if compact {
        // The header's top reserve stays: `block_style` sets it after.
        block = block.p_2();
    }
    block.refine(&verbatim::block_style());
    block.refine(&surface_style());
    text_style(line)
        .paragraph_gap(gpui::rems(gap))
        .heading_font_size(move |level, _| {
            gpui::px(match level {
                1 | 2 if compact => SECTION.size,
                level => heading_size(false, level),
            })
        })
        .code_block(block)
}

/// The code theme's background and base ink for a code box, nothing of
/// either while Appearance set none. The box takes back gpui-base's 1 px
/// edge in the theme's border colour: a light cut such as GitHub Light's
/// white would vanish on the light panel without it.
fn surface_style() -> StyleRefinement {
    match code_look().surface {
        Some((background, ink)) => StyleRefinement::default()
            .bg(background)
            .text_color(ink)
            .border_1(),
        None => StyleRefinement::default(),
    }
}

/// [`style`] for text under a title of its own: every heading at the
/// ramp's heading step, so the page's title stays a clear step above. Its
/// code boxes take the code theme's surface, never the density.
fn titled_style() -> TextViewStyle {
    let mut block = code_box_with(READING, &verbatim::block_style());
    block.refine(&surface_style());
    text_style(READING)
        .heading_font_size(|_, _| gpui::px(heading_size(true, 1)))
        .code_block(block)
}

/// The gap between two blocks of a long document in a pane: a heading
/// takes this much above it and well under half below (gpui-base's own
/// 0.3 rem plus its leading), so each section reads as one piece.
/// Half this made the two gaps equal and the sections one run of text.
pub const PANE_GAP: f32 = 1.;

/// The style of a long Markdown document in a pane of a screen that has
/// its own header, such as an Automation's prompt or a Project's
/// instructions, set at `line`: headings stay near the body's size, so the
/// header stays the biggest text on the screen, and [`PANE_GAP`] between
/// blocks.
#[must_use]
pub fn pane_style(line: Step) -> TextViewStyle {
    text_style(line)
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

/// `view` in [`style`] for text set at `line`, its code blocks' headers by
/// `verbatim::header`.
fn styled(view: TextView, line: Step) -> TextView {
    // Compact sets the text itself in the body step, as its code boxes are.
    let view = if code_look().density == Density::Compact {
        view.text_size(gpui::px(BODY.size))
            .line_height(gpui::px(BODY.line))
    } else {
        view
    };
    view.style(answer_style(line))
        .inline_code_style(inline_code())
        .code_block_actions(verbatim::header)
}

/// An agent's answer, whichever Harness wrote it, in reading text:
/// [`style`], with its tables drawn by [`tables`], its code blocks' headers
/// by `verbatim::header`, and the rich pieces on by default ([`Shown`]),
/// every picture a placeholder. [`Answers`] resolves pictures and picks the
/// pieces.
#[derive(Debug)]
pub struct Answer;

impl TextViewPlugin for Answer {
    fn setup(self, view: TextView) -> TextView {
        styled(view, READING).markdown_extensions(rich::defaults())
    }
}

/// [`Answer`] in body text, such as a command's output or Claude's
/// thinking: its code blocks keep that text's line height.
#[derive(Debug)]
pub struct BodyAnswer;

impl TextViewPlugin for BodyAnswer {
    fn setup(self, view: TextView) -> TextView {
        styled(view, BODY).markdown_extensions(rich::defaults())
    }
}

/// [`Answer`] for text that sits under a title of its own, such as a
/// Linear issue's description: its headings stay below that title. Its
/// links open through [`open_address`]; an app's own `on_link_click` after
/// the plugin replaces it. The resolver it holds says what its pictures show
/// as; without one each is a placeholder.
#[derive(Debug)]
pub struct Titled(pub Option<Arc<dyn Resolver>>);

impl TextViewPlugin for Titled {
    /// Returns `view` in the titled style, its pictures through the resolver.
    fn setup(self, view: TextView) -> TextView {
        view.style(titled_style())
            .inline_code_style(inline_code())
            .code_block_actions(verbatim::header)
            .markdown_extensions(Answers::answer(Shown::DEFAULT).media(self.0).extensions())
            .on_link_click(open_address)
    }
}

/// The Markdown extensions that draw tables in a box of their own.
///
/// Built once: a `TextView` parses its text again whenever it is given
/// extensions it hasn't seen, and each new set counts as unseen.
pub(crate) fn tables() -> MarkdownExtensions {
    static TABLES: LazyLock<MarkdownExtensions> =
        LazyLock::new(|| table::extensions(Surface::Box, None));
    TABLES.clone()
}

/// The Markdown extensions that draw tables on the surface around them, as
/// a pane that is its own box does.
///
/// Guarded as an answer is: a picture in the pane loads only through a
/// resolver, and a pane has none. Built once, like [`tables`].
#[must_use]
pub fn pane_tables() -> MarkdownExtensions {
    static TABLES: LazyLock<MarkdownExtensions> =
        LazyLock::new(|| rich::guard(table::extensions(Surface::Pane, None)));
    TABLES.clone()
}

#[cfg(test)]
mod tests;
