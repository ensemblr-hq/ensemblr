//! A prompt's attachments where they sit in its words: each token the
//! composer drew as a chip is drawn as one in the sent bubble too, in its
//! place in the selectable text, rather than flattened to its name.
//!
//! [`markdown`] writes the words as `markdown::verbatim` does, each token
//! as a link to `ensemblr-chip:<n>`, and [`Chips`], a Markdown plugin,
//! draws each such link as an inline chip: its kind's icon and its name on
//! a pill, which opens its file on a click; the app may wrap it, to add a
//! right click menu ([`WrapChip`]). Selecting across it copies the token's
//! own text. A token inside a pasted block, which is code, stays
//! its text there, and one Show more hides shows under the bubble instead.

use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, InteractiveElement as _, IntoElement as _, ParentElement as _, Pixels,
    SharedString, StatefulInteractiveElement as _, Styled as _, Window, div, px,
};
use gpui_component::spinner::Spinner;
use gpui_component::text::{
    InlineElement, InlineRenderContext, MarkdownNode, MarkdownParseContext, MarkdownPlugin,
    markdown_ast,
};
use gpui_component::{ActiveTheme as _, Sizable as _, h_flex};

use crate::focus::Reach as _;
use crate::markdown::verbatim;
use crate::probe::Probe as _;
use crate::state::Fill;
use crate::timeline::draw::PRESSED_OPACITY;
use crate::timeline::model::Attachment;
use crate::tooltip::{Tip, Tipped as _};
use crate::type_ramp::TypeRamp as _;

/// Where a token's link goes: the scheme, then the token's index.
const SCHEME: &str = "ensemblr-chip:";

/// The plugin's node name.
const NAME: &str = "prompt-chip";

/// The private use characters, which `verbatim` leaves as they are. One the
/// words don't hold stands around a token's index while they go through it.
const PRIVATE_USE: std::ops::RangeInclusive<char> = '\u{E000}'..='\u{F8FF}';

/// The private use planes, searched when the words hold all of
/// [`PRIVATE_USE`].
const SPARE_PRIVATE_USE: [std::ops::RangeInclusive<char>; 2] =
    ['\u{F0000}'..='\u{FFFFD}', '\u{100000}'..='\u{10FFFD}'];

/// The widest a chip's name gets before it is cut.
const NAME_WIDTH: f32 = 220.;

/// A compact chip's horizontal padding in px, 6 so a comma or period after it
/// doesn't read as detached.
const COMPACT_PAD: f32 = 6.;

/// What a compact chip is shorter than the line it sits on, so chips on
/// consecutive wrapped lines don't touch: it is about as tall as a code span.
const COMPACT_TRIM: f32 = 6.;

/// A prompt's words as Markdown, with its tokens that show as chips.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Marked {
    /// The Markdown, as `markdown::verbatim` writes it, each token that
    /// shows a link [`Chips`] draws.
    pub markdown: String,
    /// The tokens drawn as chips, by index.
    pub inline: Vec<usize>,
}

/// `shown`, a prompt's words `full` or the cut of them, as Markdown that
/// reads as typed, each of `tokens` (bytes of `full`) that shows the same
/// in `shown`, outside a pasted block, a chip. Words that hold every private
/// use character get no chips.
#[must_use]
pub fn markdown(full: &str, shown: &str, tokens: &[Range<usize>]) -> Marked {
    let Some(mark) = std::iter::once(PRIVATE_USE)
        .chain(SPARE_PRIVATE_USE)
        .flatten()
        .find(|&c| !shown.contains(c))
    else {
        return Marked {
            markdown: verbatim(shown),
            inline: Vec::new(),
        };
    };
    let mut marked = String::with_capacity(shown.len());
    let mut at = 0;
    for (n, range) in tokens.iter().enumerate() {
        let text = shown.get(range.clone()).filter(|text| {
            range.start >= at
                && !text.is_empty()
                && !text.contains('\n')
                && full.get(range.clone()) == Some(*text)
        });
        if text.is_some() {
            marked.push_str(shown.get(at..range.start).unwrap_or_default());
            marked.push(mark);
            marked.push_str(&n.to_string());
            marked.push(mark);
            at = range.end;
        }
    }
    marked.push_str(shown.get(at..).unwrap_or_default());
    // shortcut: a token glued to a web address can end up in its link;
    // it then reads as the address's text. Mark links first if it matters.
    swap_marks(&verbatim(&marked), mark, shown, tokens)
}

/// `markdown` with each token's mark a link to it, or in a code block its
/// text again. `mark` surrounds each index, `shown` are the words and
/// `tokens` their token ranges. `verbatim` escapes every backtick in a paragraph, so a line of
/// backticks alone opens or closes one of its fences. Returns the result.
fn swap_marks(markdown: &str, mark: char, shown: &str, tokens: &[Range<usize>]) -> Marked {
    let mut out = String::with_capacity(markdown.len());
    let mut inline = Vec::new();
    let mut fence: Option<usize> = None;
    for (number, line) in markdown.split('\n').enumerate() {
        if number > 0 {
            out.push('\n');
        }
        let ticks = line.len();
        if ticks >= 3 && line.bytes().all(|byte| byte == b'`') {
            fence = match fence {
                None => Some(ticks),
                Some(open) if open == ticks => None,
                open => open,
            };
        }
        let mut rest = line;
        while let Some((before, after)) = rest.split_once(mark) {
            out.push_str(before);
            let token = after.split_once(mark).and_then(|(number, tail)| {
                let n: usize = number.parse().ok()?;
                let text = shown.get(tokens.get(n)?.clone())?;
                Some((n, text, tail))
            });
            let Some((n, text, tail)) = token else {
                out.push(mark);
                rest = after;
                continue;
            };
            if fence.is_none() {
                out.push('[');
                out.push_str(&escaped(text));
                out.push_str("](");
                out.push_str(SCHEME);
                out.push_str(&n.to_string());
                out.push(')');
                inline.push(n);
            } else {
                out.push_str(text);
            }
            rest = tail;
        }
        out.push_str(rest);
    }
    Marked {
        markdown: out,
        inline,
    }
}

/// `text` with every punctuation mark escaped, as a link's text.
fn escaped(text: &str) -> String {
    text.chars()
        .flat_map(|c| {
            c.is_ascii_punctuation()
                .then_some('\\')
                .into_iter()
                .chain([c])
        })
        .collect()
}

/// Opens a chip's file.
pub type OpenChip = Arc<dyn Fn(&Path, &mut Window, &mut App) + Send + Sync>;

/// Wraps an inline chip with what the app adds to its file, a right click
/// menu say, as `WrapFile` does for a file on a row of its own: given the
/// chip's key, its file, the first line it names, if any, and the chip.
pub type WrapChip =
    Arc<dyn Fn(&str, &Path, Option<u32>, AnyElement, &mut App) -> AnyElement + Send + Sync>;

/// A token's file, as its chip shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chip {
    /// The file.
    pub path: PathBuf,
    /// Its kind's glyph.
    pub icon: crate::file_icon::Glyph,
}

impl From<&Attachment> for Chip {
    fn from(file: &Attachment) -> Self {
        Self {
            path: file.path.clone(),
            icon: file.icon,
        }
    }
}

/// The Markdown plugin that draws a prompt's tokens as chips: give it to
/// the prompt's text view with [`markdown`]'s Markdown.
pub struct Chips {
    /// The line's key, for the chips' ids.
    key: SharedString,
    /// Each token's file, by index.
    files: Vec<Chip>,
    /// What a click on a chip does; without it a chip only shows.
    open: Option<OpenChip>,
    /// What the app adds to each chip.
    wrap: Option<WrapChip>,
    reading: Option<PathBuf>,
}

impl Chips {
    /// The chips of the line keyed `key`, each token's file by index in
    /// `files`, which a click opens with `open`, when it is given.
    #[must_use]
    pub fn new(key: SharedString, files: Vec<Chip>, open: Option<OpenChip>) -> Self {
        Self {
            key,
            files,
            open,
            wrap: None,
            reading: None,
        }
    }

    /// The chips, each wrapped by `wrap` as it is drawn.
    #[must_use]
    pub fn wrapped(self, wrap: WrapChip) -> Self {
        Self {
            wrap: Some(wrap),
            ..self
        }
    }

    /// The chips, with the one for `path` showing that what its click asked
    /// for is still being read; `None` for none.
    #[must_use]
    pub fn reading(self, path: Option<PathBuf>) -> Self {
        Self {
            reading: path,
            ..self
        }
    }
}

impl std::fmt::Debug for Chips {
    /// Writes the plugin's key and its chip count for a debug print.
    ///
    /// `f` is the formatter. Returns its result.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Chips")
            .field("key", &self.key)
            .field("files", &self.files)
            .field("open", &self.open.is_some())
            .field("wrap", &self.wrap.is_some())
            .field("reading", &self.reading)
            .finish()
    }
}

impl MarkdownPlugin for Chips {
    /// The plugin's node name.
    ///
    /// Returns [`NAME`].
    fn name(&self) -> &str {
        NAME
    }

    /// Claims a link to `ensemblr-chip:<n>` as a chip node.
    ///
    /// `node` is the Markdown node and the second input the parse context,
    /// unused. Returns the chip node holding `n` and the link's text, or
    /// `None` for any other node.
    fn parse(
        &self,
        node: &markdown_ast::Node,
        _: &MarkdownParseContext<'_>,
    ) -> Option<MarkdownNode> {
        let markdown_ast::Node::Link(link) = node else {
            return None;
        };
        let n: usize = link.url.strip_prefix(SCHEME)?.parse().ok()?;
        let text = node.to_string();
        Some(MarkdownNode::new(NAME, n).text(text.clone()).markdown(text))
    }

    /// Draws the chip node as an inline chip.
    ///
    /// `node` is the chip node, `context` the text it sits in, `window` and
    /// `cx` shape its text. Returns the chip, or `None` when `node` holds no
    /// known file.
    fn render_inline(
        &self,
        node: &MarkdownNode,
        context: &InlineRenderContext,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<InlineElement> {
        let n = *node.data::<usize>()?;
        let chip = self.files.get(n)?;
        let key = format!("{}-{n}", self.key);
        let look = ChipLook {
            id: "prompt-chip",
            key: &key,
            path: &chip.path,
            line: None,
            icon: chip.icon,
            busy: self.reading.as_ref() == Some(&chip.path),
            text: node.as_text(),
            aria: None,
            probe: Some("prompt-word-chip"),
            compact: false,
        };
        let press = self.open.clone().map(|open| {
            let path = chip.path.clone();
            let press: Press = Arc::new(move |window, cx| open(&path, window, cx));
            press
        });
        let does = ChipDoes {
            press,
            wrap: self.wrap.as_ref(),
        };
        Some(chip_element(&look, does, context, window, cx))
    }
}

/// What a click on a chip does.
pub(crate) type Press = Arc<dyn Fn(&mut Window, &mut App) + Send + Sync>;

/// What one inline chip does besides showing.
pub(crate) struct ChipDoes<'a> {
    /// What a click does; without it the chip only shows.
    pub press: Option<Press>,
    /// What the app adds to it.
    pub wrap: Option<&'a WrapChip>,
}

/// What one inline chip shows and how it is found.
pub(crate) struct ChipLook<'a> {
    /// The element id's prefix, which says what kind of chip it is.
    pub id: &'static str,
    /// Tells this chip from its neighbours: its id's tail and the name of
    /// its selector.
    pub key: &'a str,
    /// The file its tooltip names in full.
    pub path: &'a Path,
    /// The first line of the file it names, if any.
    pub line: Option<u32>,
    /// Its kind's glyph.
    pub icon: crate::file_icon::Glyph,
    /// What its click asked for is still being read: a spinner takes the
    /// glyph's place.
    pub busy: bool,
    /// What it says on the pill, cut at [`NAME_WIDTH`].
    pub text: &'a str,
    /// Its accessible name, when it isn't just its text.
    pub aria: Option<String>,
    /// The name a snapshot scene finds it by.
    pub probe: Option<&'static str>,
    /// As tall as a code span rather than the whole line: an answer's chip.
    pub compact: bool,
}

/// The spinner a chip shows in its icon's place while it is busy, `size` wide,
/// drawn with `cx`'s theme.
pub fn loading_mark(size: Pixels, cx: &App) -> AnyElement {
    div()
        .flex_none()
        .debug_selector(|| "chip-loading".to_owned())
        .child(
            Spinner::new()
                .with_size(size)
                .color(cx.theme().muted_foreground),
        )
        .into_any_element()
}

/// The glyph at the head of `look`'s pill, or the spinner while it is busy,
/// drawn with `cx`'s theme.
fn chip_mark(look: &ChipLook<'_>, cx: &App) -> AnyElement {
    let size = px(crate::icon_size::INLINE);
    if look.busy {
        return loading_mark(size, cx);
    }
    look.icon.render(size, cx.theme().muted_foreground)
}

/// An inline chip on the text's own line: the pill, its file's icon and
/// `look.text`, the tooltip with the file's full path, and, when
/// `does.press` is given, a pointer, a hover and a press the keyboard
/// reaches too. Its baseline is the text box's, as gpui-base places an
/// inline object's.
///
/// `look` says what it shows, `does` what a click does and what the app wraps
/// it in, `context` is the text it sits in, and `window` and `cx` shape its
/// text and read the theme.
/// Its text is on the prompt's own size, the reading step. A press shows the
/// hover fill and the strong edge under the pointer and the ring on the
/// keyboard; a compact one, an answer's, also takes link ink on its label
/// under the pointer and dims while pressed, as a tool line's path does.
/// Returns the inline element, one code span tall when `look.compact`.
pub(crate) fn chip_element(
    look: &ChipLook<'_>,
    ChipDoes { press, wrap }: ChipDoes<'_>,
    context: &InlineRenderContext,
    window: &mut Window,
    cx: &mut App,
) -> InlineElement {
    let line = context.line_height();
    let height = if look.compact {
        line - px(COMPACT_TRIM)
    } else {
        line
    };
    let font = context.font_size();
    let style = context.text_style();
    let shaped = window.text_system().shape_line(
        look.text.to_owned().into(),
        font,
        &[style.to_run(look.text.len())],
        None,
    );
    let baseline = (line - shaped.ascent - shaped.descent) / 2. + shaped.ascent;
    let selector = format!("inline-chip-{}", look.key);
    let group = SharedString::from(format!("{}-{}", look.id, look.key));
    let muted = cx.theme().muted;
    let hover = Fill::Hover.on(muted, cx);
    let edge = crate::theme::control_edge(cx);
    let ink = cx.theme().link;
    let label = div()
        .min_w_0()
        .truncate()
        .child(SharedString::from(look.text.to_owned()));
    let label = if press.is_some() && look.compact {
        label.group_hover(group.clone(), move |style| style.text_color(ink))
    } else {
        label
    };
    let pill = h_flex()
        .h(height)
        .max_w_full()
        .gap_1()
        .rounded_full()
        .border_1()
        .border_color(if look.compact {
            edge
        } else {
            cx.theme().border
        })
        .bg(muted)
        .text_reading()
        .text_color(cx.theme().foreground)
        .child(chip_mark(look, cx))
        .child(label);
    let pill = if look.compact {
        pill.px(px(COMPACT_PAD))
    } else {
        pill.px_2()
    };
    let pill = if press.is_some() {
        pill.group_hover(group.clone(), move |style| {
            style.bg(hover).border_color(edge)
        })
    } else {
        pill
    };
    let element = h_flex()
        .relative()
        .id(group.clone())
        .group(group)
        .debug_selector(move || selector)
        .h(line)
        .max_w(px(NAME_WIDTH))
        .rounded_full()
        .tip(Tip::code(look.path.display().to_string()))
        .child(pill);
    let element = match look.aria.clone() {
        Some(aria) => element.aria_label(aria),
        None => element,
    };
    let element = match look.probe {
        Some(name) => element.probe(name),
        None => element,
    };
    let element = match press {
        Some(press) => element
            .cursor_pointer()
            .when(look.compact, |chip| {
                chip.active(|style| style.opacity(PRESSED_OPACITY))
            })
            .on_click(move |_, window, cx| press(window, cx))
            .reachable()
            .into_any_element(),
        None => element.into_any_element(),
    };
    let element = match wrap {
        Some(wrap) => wrap(look.key, look.path, look.line, element, cx),
        None => element,
    };
    InlineElement::new(element).with_baseline(baseline)
}

#[cfg(test)]
mod tests;
