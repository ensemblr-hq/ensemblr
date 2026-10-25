//! Syntax colours for the code surface (plan §3.2): gpui-component's
//! tree-sitter highlighter, run on the background executor over one
//! side's whole text, sliced into each line's runs and kept by content,
//! language and theme, so a diff opened again, or the other side of the
//! same text, parses nothing. The first frame draws in the text colour;
//! the colours swap in on the next, with no reflow. Old and new parse
//! apart, so a removed line has its own syntax. Above the display cap
//! nothing is highlighted.

use std::ops::Range;
use std::sync::Arc;

use ensemblr_core::review::ContentHash;
use gpui::{App, Global, HighlightStyle, SharedString};
use gpui_component::ActiveTheme as _;
use gpui_component::Rope;
use gpui_component::highlighter::{HighlightTheme, SyntaxHighlighter};

use super::text_cache::Lru;
use crate::model::review::language::TEXT;
use crate::model::review::text::Lines;

/// How many highlighted texts the app keeps (plan §3.1).
const KEPT: usize = 32;

/// One line's colours: byte ranges within the line.
pub(crate) type Runs = Vec<(Range<usize>, HighlightStyle)>;

/// A text's colours, a line at a time.
#[derive(Debug, Default)]
pub(crate) struct Highlighted {
    lines: Vec<Runs>,
}

impl Highlighted {
    /// Line `line`'s runs; none past the end.
    pub(crate) fn line(&self, line: u32) -> &[(Range<usize>, HighlightStyle)] {
        usize::try_from(line)
            .ok()
            .and_then(|line| self.lines.get(line))
            .map_or(&[], Vec::as_slice)
    }
}

/// What a highlighted text is kept by.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) struct Key {
    hash: ContentHash,
    language: &'static str,
    theme: SharedString,
}

impl Key {
    /// `hash`'s text as `language`, in the theme `cx` has now.
    pub(crate) fn of(hash: ContentHash, language: &'static str, cx: &App) -> Self {
        Self {
            hash,
            language,
            theme: cx.theme().highlight_theme.name.clone().into(),
        }
    }

    /// Whether there is anything to highlight.
    pub(crate) fn worth_it(&self) -> bool {
        self.language != TEXT
    }
}

/// The highlighted texts the app keeps.
#[derive(Debug)]
pub(crate) struct HighlightCache(Lru<Key, Arc<Highlighted>>);

impl Default for HighlightCache {
    fn default() -> Self {
        Self(Lru::new(KEPT))
    }
}

impl Global for HighlightCache {}

impl HighlightCache {
    /// `key`'s colours, if they are kept.
    pub(crate) fn get(key: &Key, cx: &mut App) -> Option<Arc<Highlighted>> {
        cx.default_global::<Self>().0.get(key)
    }

    /// Keeps `highlighted` as `key`'s.
    pub(crate) fn put(key: Key, highlighted: Arc<Highlighted>, cx: &mut App) {
        cx.default_global::<Self>().0.put(key, highlighted, 1);
    }
}

/// The theme to highlight in, for a background thread.
pub(crate) fn theme(cx: &App) -> Arc<HighlightTheme> {
    cx.theme().highlight_theme.clone()
}

/// `lines` as `language` in `theme`: slow, so off the UI thread but in
/// snapshots.
pub(crate) fn highlight(lines: &Lines, language: &str, theme: &HighlightTheme) -> Highlighted {
    let text = lines.text();
    let mut highlighter = SyntaxHighlighter::new(language);
    highlighter.update(None, &Rope::from_str(text), None);
    let styles = highlighter.styles(&(0..text.len()), theme);
    let mut out = Vec::with_capacity(usize::try_from(lines.len()).unwrap_or(0));
    let mut styles = styles.into_iter().peekable();
    for line in 0..lines.len() {
        let span = lines.span(line);
        let mut runs = Runs::new();
        while let Some((range, style)) = styles.peek() {
            if range.start >= span.end {
                break;
            }
            let (start, end) = (range.start.max(span.start), range.end.min(span.end));
            if start < end && style.color.is_some() {
                runs.push((start - span.start..end - span.start, *style));
            }
            if range.end > span.end {
                break;
            }
            styles.next();
        }
        out.push(runs);
    }
    Highlighted { lines: out }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use gpui_component::highlighter::HighlightTheme;

    use super::highlight;
    use crate::model::review::text::Lines;

    #[test]
    fn colours_are_sliced_into_each_lines_own_runs() {
        let lines = Lines::new(Arc::from("fn main() {\n    let x = 1;\n}\n"));
        let highlighted = highlight(&lines, "rust", &HighlightTheme::default_light());
        // `fn` and `let` are keywords on their own lines.
        let first = highlighted.line(0);
        assert!(first.iter().any(|(range, _)| range.start == 0), "{first:?}");
        let second = highlighted.line(1);
        assert!(
            second
                .iter()
                .all(|(range, _)| range.end <= "    let x = 1;".len())
        );
        assert_eq!(highlighted.line(9).len(), 0, "no runs past the end");
    }
}
