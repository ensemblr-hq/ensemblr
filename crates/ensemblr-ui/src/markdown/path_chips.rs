//! The files an answer cites in inline code, drawn as chips: a Markdown
//! plugin for the answers of a timeline whose host has confirmed which of
//! their code spans are files.
//!
//! [`PathChips`] claims an inline code span only when the host confirmed
//! its text, so a span that isn't a file, or isn't confirmed yet, stays
//! code. A chip shows the file's icon and name, with `:line` when the span
//! wrote one, and the full path in its tooltip. Selecting across it and
//! Copy give back the span's text as written, and Copy as Markdown its
//! backticks (gpui-base's custom-inline source).

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use gpui::{App, SharedString, Window};
use gpui_component::text::markdown_ast::Node;
use gpui_component::text::{
    InlineElement, InlineRenderContext, MarkdownNode, MarkdownParseContext, MarkdownPlugin,
};

use super::paths::candidate;
use crate::file_icon::file_at;
use crate::timeline::chips::{ChipDoes, ChipLook, Press, WrapChip, chip_element};
use crate::timeline::words;

/// The plugin's node name.
const NAME: &str = "path-chip";

/// What a click on a path chip does: the file, and the first line its span
/// wrote, if any.
pub type OpenPath = Arc<dyn Fn(&Path, Option<u32>, &mut Window, &mut App) + Send + Sync>;

/// The files of one answer's code spans, by the span's trimmed text: where
/// each one is on disk.
pub type Confirmed = Arc<HashMap<String, PathBuf>>;

/// What a claimed span remembers for drawing.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Cited {
    /// The file's absolute path.
    path: PathBuf,
    /// The first line the span wrote after its path.
    line: Option<u32>,
}

/// The Markdown plugin that draws an answer's confirmed paths as chips.
#[derive(Clone)]
pub struct PathChips {
    key: SharedString,
    confirmed: Confirmed,
    generation: u64,
    open: OpenPath,
    wrap: Option<WrapChip>,
}

impl PathChips {
    /// The chips of the answer keyed `key`: each span of `confirmed` is a
    /// chip that calls `open` when pressed. `generation` changes when
    /// `confirmed` does, so the answer is parsed again then.
    #[must_use]
    pub fn new(key: SharedString, confirmed: Confirmed, generation: u64, open: OpenPath) -> Self {
        Self {
            key,
            confirmed,
            generation,
            open,
            wrap: None,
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

    /// These chips for the cell at `row` and `column` of a table: the same
    /// files, keyed apart, since every cell's source starts at 0.
    pub(super) fn in_cell(&self, row: usize, column: usize) -> Self {
        Self {
            key: SharedString::from(format!("{}-cell-{row}-{column}", self.key)),
            ..self.clone()
        }
    }

    /// The part of an answer's parser revision these chips decide.
    pub(super) fn revision(&self) -> u64 {
        self.generation << 40
    }
}

impl std::fmt::Debug for PathChips {
    /// Writes the plugin's key and its parts for a debug print.
    ///
    /// `f` is the formatter. Returns its result.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PathChips")
            .field("key", &self.key)
            .field("confirmed", &self.confirmed.len())
            .field("generation", &self.generation)
            .finish_non_exhaustive()
    }
}

/// What a chip says: the file's name, then `:line` when one was written.
fn label(cited: &Cited) -> String {
    let name = cited.path.file_name().map_or_else(
        || cited.path.to_string_lossy(),
        |name| name.to_string_lossy(),
    );
    match cited.line {
        Some(line) => format!("{name}:{line}"),
        None => name.into_owned(),
    }
}

impl MarkdownPlugin for PathChips {
    /// The plugin's node name.
    ///
    /// Returns [`NAME`].
    fn name(&self) -> &str {
        NAME
    }

    /// Claims an inline code span the host confirmed as a file.
    ///
    /// `node` is the Markdown node and the second input the parse context,
    /// unused. Returns the path-chip node, or `None` for any other node or an
    /// unconfirmed span.
    fn parse(&self, node: &Node, _: &MarkdownParseContext<'_>) -> Option<MarkdownNode> {
        let Node::InlineCode(code) = node else {
            return None;
        };
        let written = code.value.trim();
        let path = self.confirmed.get(written)?.clone();
        let line = candidate(written).and_then(|(_, line)| line);
        let cited = Cited { path, line };
        Some(MarkdownNode::new(NAME, cited).text(written.to_owned()))
    }

    /// Draws a path-chip node as a compact inline chip.
    ///
    /// `node` is the path-chip node, `context` the text it sits in, `window`
    /// and `cx` shape its text. Returns the chip, or `None` when `node` holds
    /// no cited file.
    fn render_inline(
        &self,
        node: &MarkdownNode,
        context: &InlineRenderContext,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<InlineElement> {
        let cited = node.data::<Cited>()?;
        let at = node.source_range().map_or(0, |range| range.start);
        let key = format!("{}-{at}", self.key);
        let text = label(cited);
        let look = ChipLook {
            id: "path-chip",
            key: &key,
            path: &cited.path,
            line: cited.line,
            icon: file_at(&cited.path).into(),
            busy: false,
            text: &text,
            aria: Some(words::open_file_in_tab(&cited.path.to_string_lossy())),
            probe: Some("answer-path-chip"),
            compact: true,
        };
        let open = self.open.clone();
        let (path, line) = (cited.path.clone(), cited.line);
        let press: Press = Arc::new(move |window, cx| open(&path, line, window, cx));
        let does = ChipDoes {
            press: Some(press),
            wrap: self.wrap.as_ref(),
        };
        Some(chip_element(&look, does, context, window, cx))
    }
}

#[cfg(test)]
mod tests;
