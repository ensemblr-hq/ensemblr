//! A prompt's attachments where they sit in its words: each token the
//! composer drew as a chip is drawn as one in the sent bubble too, in its
//! place in the selectable text, rather than flattened to its name.
//!
//! [`markdown`] writes the words as `markdown::verbatim` does, each token
//! as a link to `ensemblr-chip:<n>`, and [`Chips`], a Markdown plugin,
//! draws each such link as an inline chip: its kind's icon and its name on
//! a pill, which opens its file on a click. Selecting across it copies the
//! token's own text. A token inside a pasted block, which is code, stays
//! its text there, and one Show more hides shows under the bubble instead.

use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use gpui::{
    App, InteractiveElement as _, IntoElement as _, ParentElement as _, SharedString,
    StatefulInteractiveElement as _, Styled as _, Window, div, px,
};
use gpui_component::text::{
    InlineElement, InlineRenderContext, MarkdownNode, MarkdownParseContext, MarkdownPlugin,
    markdown_ast,
};
use gpui_component::{ActiveTheme as _, Icon, Sizable as _, h_flex};

use crate::focus::Reach as _;
use crate::markdown::verbatim;
use crate::state::Fill;
use crate::timeline::model::Attachment;
use crate::tooltip::{Tip, Tipped as _};
use crate::type_ramp::TypeRamp as _;

/// Where a token's link goes: the scheme, then the token's index.
const SCHEME: &str = "ensemblr-chip:";

/// The plugin's node name.
const NAME: &str = "prompt-chip";

/// What stands for a token while the words go through `verbatim`: private
/// use characters, which it leaves as they are.
const OPEN: char = '\u{E000}';
/// See [`OPEN`].
const CLOSE: char = '\u{E001}';

/// The widest a chip's name gets before it is cut.
const NAME_WIDTH: f32 = 220.;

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
/// in `shown`, outside a pasted block, a chip.
#[must_use]
pub fn markdown(full: &str, shown: &str, tokens: &[Range<usize>]) -> Marked {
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
            marked.push(OPEN);
            marked.push_str(&n.to_string());
            marked.push(CLOSE);
            at = range.end;
        }
    }
    marked.push_str(shown.get(at..).unwrap_or_default());
    // shortcut: a token glued to a web address can end up in its link;
    // it then reads as the address's text. Mark links first if it matters.
    swap_marks(&verbatim(&marked), shown, tokens)
}

/// `markdown` with each token's mark a link to it, or in a code block its
/// text again.
fn swap_marks(markdown: &str, shown: &str, tokens: &[Range<usize>]) -> Marked {
    let mut out = String::with_capacity(markdown.len());
    let mut inline = Vec::new();
    let mut fence: Option<usize> = None;
    for (number, line) in markdown.split('\n').enumerate() {
        if number > 0 {
            out.push('\n');
        }
        // `verbatim` escapes every backtick in a paragraph, so a line of
        // backticks alone opens or closes one of its fences.
        let ticks = line.len();
        if ticks >= 3 && line.bytes().all(|byte| byte == b'`') {
            fence = match fence {
                None => Some(ticks),
                Some(open) if open == ticks => None,
                open => open,
            };
        }
        let mut rest = line;
        while let Some(start) = rest.find(OPEN) {
            out.push_str(&rest[..start]);
            let after = &rest[start + OPEN.len_utf8()..];
            let Some(end) = after.find(CLOSE) else {
                out.push_str(&rest[start..]);
                rest = "";
                break;
            };
            let n: Option<usize> = after[..end].parse().ok();
            let text = n
                .and_then(|n| tokens.get(n))
                .and_then(|range| shown.get(range.clone()))
                .unwrap_or_default();
            match n {
                Some(n) if fence.is_none() => {
                    out.push('[');
                    out.push_str(&escaped(text));
                    out.push_str("](");
                    out.push_str(SCHEME);
                    out.push_str(&n.to_string());
                    out.push(')');
                    inline.push(n);
                }
                _ => out.push_str(text),
            }
            rest = &after[end + CLOSE.len_utf8()..];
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
    let mut out = String::with_capacity(text.len() * 2);
    for c in text.chars() {
        if c.is_ascii_punctuation() {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

/// Opens a chip's file.
pub type OpenChip = Arc<dyn Fn(&Path, &mut Window, &mut App) + Send + Sync>;

/// A token's file, as its chip shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chip {
    /// The file.
    pub path: PathBuf,
    /// Its kind's glyph.
    pub icon: gpui::assets::IconName,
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
}

impl Chips {
    /// The chips of the line keyed `key`, each token's file by index.
    #[must_use]
    pub fn new(key: SharedString, files: Vec<Chip>, open: Option<OpenChip>) -> Self {
        Self { key, files, open }
    }
}

impl std::fmt::Debug for Chips {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Chips")
            .field("key", &self.key)
            .field("files", &self.files)
            .field("open", &self.open.is_some())
            .finish()
    }
}

impl MarkdownPlugin for Chips {
    fn name(&self) -> &str {
        NAME
    }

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

    fn render_inline(
        &self,
        node: &MarkdownNode,
        context: &InlineRenderContext,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<InlineElement> {
        let n = *node.data::<usize>()?;
        let chip = self.files.get(n)?;
        let height = context.line_height();
        let font = context.font_size();
        // Its name on the line's baseline: the text box's own, as gpui-base
        // places an inline object's.
        let style = context.text_style();
        let shaped = window.text_system().shape_line(
            node.as_text().to_owned().into(),
            font,
            &[style.to_run(node.as_text().len())],
            None,
        );
        let baseline = (height - shaped.ascent - shaped.descent) / 2. + shaped.ascent;
        let key = format!("{}-{n}", self.key);
        let selector = format!("inline-chip-{key}");
        let muted = cx.theme().muted;
        let hover = Fill::Quiet.on(muted, cx);
        let path = chip.path.clone();
        let element = h_flex()
            .id(SharedString::from(format!("prompt-chip-{key}")))
            .debug_selector(move || selector)
            .h(height)
            .max_w(px(NAME_WIDTH))
            .px_2()
            .gap_1()
            .rounded_full()
            .border_1()
            .border_color(cx.theme().border)
            .bg(muted)
            // The prompt's own size: its words are on the reading step.
            .text_reading()
            .text_color(cx.theme().foreground)
            .tip(Tip::code(chip.path.display().to_string()))
            .child(
                Icon::new(chip.icon)
                    .small()
                    .flex_none()
                    .text_color(cx.theme().muted_foreground),
            )
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .child(SharedString::from(node.as_text().to_owned())),
            );
        let element = match self.open.clone() {
            Some(open) => element
                .cursor_pointer()
                .hover(move |style| style.bg(hover))
                .on_click(move |_, window, cx| open(&path, window, cx))
                .reachable()
                .into_any_element(),
            None => element.into_any_element(),
        };
        Some(InlineElement::new(element).with_baseline(baseline))
    }
}

#[cfg(test)]
mod tests;
