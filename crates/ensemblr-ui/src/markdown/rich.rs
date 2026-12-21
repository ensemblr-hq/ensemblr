//! What an answer shows beyond text (ADR 0132): pictures, videos, link
//! cards and charts, drawn by the shared renderer so both apps get them.
//! [`Shown`] says which are on, from the timeline's preset; a
//! [`Resolver`] the app supplies says what each picture shows as. The
//! renderer never touches the network or the file system to decide: it
//! draws only files the resolver handed back, and every other picture in
//! the Markdown, inline or in raw HTML, shows as words ([`guard`]).

mod chart;
mod media;
mod parse;
mod picture;
mod plot;
mod store;

use std::sync::{Arc, LazyLock};

use gpui::{App, IntoElement as _, SharedString, Window};
use gpui_component::text::markdown_ast::Node;
use gpui_component::text::{
    MarkdownExtensions, MarkdownNode, MarkdownParseContext, MarkdownPlugin, TextView,
    TextViewPlugin,
};

pub use self::chart::UNDRAWN;
pub(crate) use self::media::openable;
pub use self::media::{Media, NOT_SHOWN, NoMedia, Opened, Resolver, Resolving, is_web, name_of};
pub use self::picture::LOAD_IMAGE;
pub use self::store::forget_answers;
use super::path_chips::PathChips;
use super::table::{self, Surface};

/// Which of an answer's rich pieces show. Each app's timeline preset sets
/// them (`docs/timeline.md`'s table of rich answers).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each piece is a switch of its own in the preset table"
)]
pub struct Shown {
    /// Pictures, from Markdown image syntax.
    pub images: bool,
    /// Videos, by their file's extension, as a poster or a tile.
    pub video: bool,
    /// A link alone on its line to a known host, as a card.
    pub link_cards: bool,
    /// A fenced `chart` block, as its chart.
    pub charts: bool,
}

impl Shown {
    /// Pictures, videos and charts, without link cards: what an answer
    /// shows where no preset says otherwise.
    pub const DEFAULT: Self = Self {
        images: true,
        video: true,
        link_cards: false,
        charts: true,
    };

    /// The parser revision of this set: a view parses its text again when
    /// what is on changes.
    fn revision(self) -> u64 {
        let bit = |on: bool, at: u32| if on { 1 << at } else { 0 };
        0x0132_0000
            | bit(self.images, 0)
            | bit(self.video, 1)
            | bit(self.link_cards, 2)
            | bit(self.charts, 3)
    }
}

impl Default for Shown {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// An answer in the shared renderer with the rich pieces `shown` turns on,
/// its pictures resolved by `media`: the timeline's answers.
#[derive(Clone)]
pub struct Answers {
    surface: Surface,
    shown: Shown,
    media: Option<Arc<dyn Resolver>>,
    paths: Option<PathChips>,
}

impl std::fmt::Debug for Answers {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Answers")
            .field("shown", &self.shown)
            .field("media", &self.media)
            .field("paths", &self.paths)
            .finish_non_exhaustive()
    }
}

impl Answers {
    /// An answer in a box of its own, as [`super::Answer`] draws it.
    #[must_use]
    pub const fn answer(shown: Shown) -> Self {
        Self {
            surface: Surface::Box,
            shown,
            media: None,
            paths: None,
        }
    }

    /// The same, its pictures resolved by `media`; without one each shows
    /// its placeholder ([`NoMedia`]).
    #[must_use]
    pub fn media(mut self, media: Option<Arc<dyn Resolver>>) -> Self {
        self.media = media;
        self
    }

    /// The same, its confirmed paths drawn as chips. Without it an
    /// answer's inline code stays code, which is all Concierge's does.
    #[must_use]
    pub fn paths(mut self, paths: PathChips) -> Self {
        self.paths = Some(paths);
        self
    }

    /// The Markdown extensions this answer draws with.
    pub(super) fn extensions(&self) -> MarkdownExtensions {
        let resolver = self.media.clone().unwrap_or_else(|| Arc::new(NoMedia));
        let base = table::extensions(self.surface, self.paths.clone());
        let (base, revision) = match &self.paths {
            Some(paths) => (base.plugin(paths.clone()), paths.revision()),
            None => (base, 0),
        };
        extensions(base, self.shown, revision, resolver)
    }
}

impl TextViewPlugin for Answers {
    fn setup(self, view: TextView) -> TextView {
        let extensions = self.extensions();
        super::styled(view, crate::type_ramp::READING).markdown_extensions(extensions)
    }
}

/// The extensions of [`super::Answer`]: every default piece, every
/// picture a placeholder.
pub(super) fn defaults() -> MarkdownExtensions {
    static BOX: LazyLock<MarkdownExtensions> =
        LazyLock::new(|| Answers::answer(Shown::DEFAULT).extensions());
    BOX.clone()
}

/// `base` with the parsers and renderers of the pieces `shown` turns on,
/// pictures asked of `resolver`. A view parses its text again when
/// `revision`, what the plugins in `base` decided, or `shown` changes.
fn extensions(
    base: MarkdownExtensions,
    shown: Shown,
    revision: u64,
    resolver: Arc<dyn Resolver>,
) -> MarkdownExtensions {
    let extensions = guard(base.parser_revision(shown.revision() | revision))
        .block_parser(move |node, cx| parse::media(node, cx, shown))
        .block_parser(move |node, cx| parse::chart(node, cx).filter(|_| shown.charts))
        .block_renderer(parse::CHART, chart::render);
    extensions.block_renderer(parse::MEDIA, move |node: &MarkdownNode, window, cx| {
        picture::render(node, &resolver, window, cx)
    })
}

/// `base` with every picture of the Markdown's own, the ones the parsers
/// above don't take, as words: one inside a line of text as its alt text,
/// and raw HTML that would load one as the text it is. So nothing in an
/// answer loads a picture the resolver didn't hand back.
pub(super) fn guard(base: MarkdownExtensions) -> MarkdownExtensions {
    base.plugin(InlinePicture)
        .block_parser(parse::raw)
        .block_renderer(
            parse::RAW,
            |node: &MarkdownNode, _: &mut Window, _: &mut App| {
                SharedString::from(node.as_text().to_owned())
            },
        )
}

/// A Markdown view with no rich pieces: the code block a chart that
/// doesn't parse falls back to, and a chart's data.
#[derive(Debug, Clone, Copy)]
pub(super) struct Plain;

impl TextViewPlugin for Plain {
    fn setup(self, view: TextView) -> TextView {
        static PLAIN: LazyLock<MarkdownExtensions> = LazyLock::new(|| guard(super::tables()));
        super::styled(view, crate::type_ramp::READING).markdown_extensions(PLAIN.clone())
    }
}

/// A picture inside a line of text: its alt text.
struct InlinePicture;

impl MarkdownPlugin for InlinePicture {
    fn name(&self) -> &str {
        parse::INLINE
    }

    fn parse(&self, node: &Node, _: &MarkdownParseContext<'_>) -> Option<MarkdownNode> {
        parse::inline(node)
    }

    fn render(&self, node: &MarkdownNode, _: &mut Window, _: &mut App) -> impl gpui::IntoElement {
        SharedString::from(node.as_text().to_owned()).into_any_element()
    }
}

#[cfg(test)]
pub(crate) mod tests;
